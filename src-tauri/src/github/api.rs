//! What is asked of GitHub itself: who the token belongs to, the list of repositories, a new repository and signing in
//! through the browser. The versions go another way, see `repo.rs`.

use super::repo::is_project;
use super::Problem;
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(30);
const PAGE: usize = 100;
/// More repositories than this are not listed.
const MAX_PAGES: usize = 10;
/// Reading and writing repositories, private ones as well.
const SCOPE: &str = "repo";

/// Public number of the OAuth application, not a secret. Without it there is no sign-in through the browser.
pub const CLIENT_ID: Option<&str> = option_env!("PLC_GITHUB_CLIENT_ID");

pub struct Api {
    client: Client,
    /// `https://api.github.com`, or a server of the tests.
    api: String,
    site: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: u64,
    pub login: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub full_name: String,
    pub private: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub pushed_at: Option<String>,
    #[serde(default)]
    pub archived: bool,
}

/// What a repository has on the first level of its main branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Holds {
    Project,
    /// Files, but no project beside them.
    Other,
    Empty,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub expires_in: u64,
    pub interval: u64,
}

pub enum Waiting {
    Token(String),
    Pending,
    /// Asked too often.
    Slower,
}

impl From<reqwest::Error> for Problem {
    fn from(e: reqwest::Error) -> Self {
        if e.is_connect() || e.is_timeout() {
            return Self::Offline;
        }
        // Without the address: it says nothing to the user.
        Self::Other(e.without_url().to_string())
    }
}

impl Api {
    pub fn new(api: &str, site: &str) -> Result<Self, Problem> {
        // The updater does the same; the second one is refused, which is fine.
        // Not the newer provider: it would add a second library for the same connections.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = Client::builder()
            .user_agent("plc-ladder-sim")
            .timeout(TIMEOUT)
            .https_only(!cfg!(test))
            .build()?;
        Ok(Self {
            client,
            api: api.into(),
            site: site.into(),
        })
    }

    fn request(&self, method: Method, path: &str, token: &str) -> RequestBuilder {
        self.client
            .request(method, format!("{}{path}", self.api))
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
    }

    async fn answer(response: Response) -> Result<Response, Problem> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let limited = response
            .headers()
            .get("x-ratelimit-remaining")
            .is_some_and(|n| n == "0");
        let body: Value = response.json().await.unwrap_or_default();
        let message = super::project::text(&body, "message").to_string();
        let taken = body.to_string().contains("name already exists");
        Err(match status {
            StatusCode::UNAUTHORIZED => Problem::SignedOut,
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS if limited => Problem::Limit,
            StatusCode::FORBIDDEN => Problem::Forbidden,
            StatusCode::NOT_FOUND => Problem::NotFound,
            StatusCode::UNPROCESSABLE_ENTITY if taken => Problem::NameTaken,
            _ => Problem::Other(format!("{status} {message}")),
        })
    }

    pub async fn account(&self, token: &str) -> Result<Account, Problem> {
        let response = self.request(Method::GET, "/user", token).send().await?;
        Ok(Self::answer(response).await?.json().await?)
    }

    pub async fn repositories(&self, token: &str) -> Result<Vec<Repository>, Problem> {
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let path = format!("/user/repos?per_page={PAGE}&sort=pushed&page={page}");
            let response = self.request(Method::GET, &path, token).send().await?;
            let some: Vec<Repository> = Self::answer(response).await?.json().await?;
            let last = some.len() < PAGE;
            all.extend(some);
            if last {
                break;
            }
        }
        all.retain(|r| !r.archived);
        Ok(all)
    }

    /// Which of these repositories have a project. One question for all; what GitHub does not tell is left out.
    /// The names have to be checked by `full_name`: they stand in the text of the question.
    pub async fn contents(
        &self,
        token: &str,
        names: &[String],
    ) -> Result<BTreeMap<String, Holds>, Problem> {
        let one = |(i, name): (usize, &String)| {
            let (owner, name) = name.split_once('/').unwrap_or_default();
            format!(
                r#"r{i}: repository(owner: "{owner}", name: "{name}") {{ isEmpty object(expression: "HEAD:") {{ ... on Tree {{ entries {{ name }} }} }} }}"#
            )
        };
        let asked: Vec<String> = names.iter().enumerate().map(one).collect();
        let query = json!({"query": format!("query {{ {} }}", asked.join(" "))});
        let request = self.request(Method::POST, "/graphql", token).json(&query);
        let answer: Value = Self::answer(request.send().await?).await?.json().await?;
        let holds = |i: usize| {
            let repo = answer.pointer(&format!("/data/r{i}"))?;
            if repo.get("isEmpty")?.as_bool()? {
                return Some(Holds::Empty);
            }
            let entries = repo.pointer("/object/entries")?.as_array()?;
            let project = |e: &Value| is_project(super::project::text(e, "name"));
            Some(match entries.iter().any(project) {
                true => Holds::Project,
                false => Holds::Other,
            })
        };
        let all = names.iter().enumerate();
        Ok(all
            .filter_map(|(i, name)| Some((name.clone(), holds(i)?)))
            .collect())
    }

    pub async fn create(
        &self,
        token: &str,
        name: &str,
        text: &str,
        private: bool,
    ) -> Result<Repository, Problem> {
        // Empty, so that the first version of the project is the first one there.
        let wanted =
            json!({"name": name, "description": text, "private": private, "auto_init": false});
        let request = self
            .request(Method::POST, "/user/repos", token)
            .json(&wanted);
        Ok(Self::answer(request.send().await?).await?.json().await?)
    }

    async fn sign_in(&self, path: &str, body: Value) -> Result<Value, Problem> {
        let request = self.client.post(format!("{}{path}", self.site));
        let response = request
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await?;
        Ok(Self::answer(response).await?.json().await?)
    }

    /// The code that the user types on the page of GitHub.
    pub async fn device(&self, client: &str) -> Result<DeviceCode, Problem> {
        let body = json!({"client_id": client, "scope": SCOPE});
        let answer = self.sign_in("/login/device/code", body).await?;
        serde_json::from_value(answer.clone())
            .map_err(|_| Problem::Other(super::project::text(&answer, "error").to_string()))
    }

    pub async fn device_token(&self, client: &str, code: &str) -> Result<Waiting, Problem> {
        let body = json!({
            "client_id": client,
            "device_code": code,
            "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
        });
        let answer = self.sign_in("/login/oauth/access_token", body).await?;
        if let Some(token) = answer.get("access_token").and_then(Value::as_str) {
            return Ok(Waiting::Token(token.to_string()));
        }
        match super::project::text(&answer, "error") {
            "authorization_pending" => Ok(Waiting::Pending),
            "slow_down" => Ok(Waiting::Slower),
            "expired_token" => Err(Problem::Expired),
            "access_denied" => Err(Problem::Denied),
            other => Err(Problem::Other(other.to_string())),
        }
    }
}
