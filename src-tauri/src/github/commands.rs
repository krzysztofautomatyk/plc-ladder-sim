//! What the window asks for. Everything that changes a repository or the account goes into the audit trail; a token
//! never does.

use super::api::{Account, Holds, Repository};
use super::arrive::Arrival;
use super::compare::{Branch, Compared, Point};
use super::project::{Change, Side};
use super::repo::{Spot, Version};
use super::sign_in::Device;
use super::{account, GitHub, Loaded, Problem, Pulled, Status, PATIENCE};
use crate::commands::{AppState, CommandResult};
use crate::desktop::{self, LastSaved};
use crate::files;
use crate::tia::service::TiaService;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime};

/// Pages of GitHub that the window can open.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Page {
    Project {
        project: String,
    },
    Version {
        project: String,
        version: String,
    },
    /// Where a token is made, with what it has to allow.
    NewToken,
    /// Where the code of the sign-in is typed.
    Device,
}

const NEW_TOKEN: &str =
    "https://github.com/settings/tokens/new?scopes=repo&description=PLC%20Ladder%20Simulator%20Pro";
const DEVICE: &str = "https://github.com/login/device";

fn answer<T: Serialize>(result: Result<T, Problem>) -> CommandResult<T> {
    match result {
        Ok(data) => CommandResult::ok(data),
        Err(e) => CommandResult::err(e.to_string()),
    }
}

fn github<R: Runtime>(app: &AppHandle<R>) -> Result<Arc<GitHub>, Problem> {
    crate::policy::allow(|p| p.github).map_err(Problem::Other)?;
    let state = app.try_state::<Arc<GitHub>>();
    state
        .map(|s| Arc::clone(&s))
        .ok_or_else(|| Problem::Other("GitHub is not available".into()))
}

/// Git waits for the network and the disk, so it works on a thread of its own.
async fn apart<R: Runtime, T: Send + 'static>(
    app: &AppHandle<R>,
    work: impl FnOnce(&GitHub, &TiaService) -> Result<T, Problem> + Send + 'static,
) -> Result<T, Problem> {
    let github = github(app)?;
    let tia = Arc::clone(&app.state::<AppState>().tia);
    let work = tokio::task::spawn_blocking(move || work(&github, &tia));
    match tokio::time::timeout(PATIENCE, work).await {
        Ok(Ok(result)) => result,
        Ok(Err(e)) => Err(Problem::Other(e.to_string())),
        Err(_) => Err(Problem::Offline),
    }
}

fn record<R: Runtime, T>(
    app: &AppHandle<R>,
    result: &Result<T, Problem>,
    action: &str,
    detail: String,
) {
    if result.is_ok() {
        let state = app.state::<AppState>();
        let hash = state.memory.program_hash();
        state.audit.record("operator", action, detail, hash);
    }
}

#[tauri::command]
pub async fn github_status<R: Runtime>(
    app: AppHandle<R>,
    json: Option<String>,
) -> CommandResult<Status> {
    answer(apart(&app, move |g, tia| g.status(json.as_deref(), tia)).await)
}

fn signed_in<R: Runtime>(
    app: &AppHandle<R>,
    result: Result<Account, Problem>,
) -> CommandResult<Account> {
    let who = result.as_ref().map(|a| a.login.clone()).unwrap_or_default();
    record(app, &result, "GITHUB_SIGN_IN", format!("account={who}"));
    answer(result)
}

#[tauri::command]
pub async fn github_sign_in<R: Runtime>(
    app: AppHandle<R>,
    token: String,
) -> CommandResult<Account> {
    let result = match github(&app) {
        Ok(github) => github.sign_in(&token).await,
        Err(e) => Err(e),
    };
    signed_in(&app, result)
}

/// Signs in with the account of GitHub CLI on this computer.
#[tauri::command]
pub async fn github_sign_in_tool<R: Runtime>(app: AppHandle<R>) -> CommandResult<Account> {
    let result = async {
        let token = apart(&app, |_, _| account::from_tool()).await?;
        github(&app)?.sign_in(&token).await
    };
    let result = result.await;
    signed_in(&app, result)
}

#[tauri::command]
pub async fn github_device<R: Runtime>(app: AppHandle<R>) -> CommandResult<Device> {
    answer(async { github(&app)?.device().await }.await)
}

#[tauri::command]
pub async fn github_device_done<R: Runtime>(app: AppHandle<R>) -> CommandResult<Account> {
    let result = async { github(&app)?.device_done().await }.await;
    signed_in(&app, result)
}

#[tauri::command]
pub async fn github_device_stop<R: Runtime>(app: AppHandle<R>) -> CommandResult<()> {
    answer(github(&app).map(|g| g.stop_asking()))
}

#[tauri::command]
pub async fn github_sign_out<R: Runtime>(app: AppHandle<R>) -> CommandResult<()> {
    let result = apart(&app, |g, _| g.sign_out()).await;
    record(&app, &result, "GITHUB_SIGN_OUT", String::new());
    answer(result)
}

#[tauri::command]
pub async fn github_repositories<R: Runtime>(app: AppHandle<R>) -> CommandResult<Vec<Repository>> {
    answer(async { github(&app)?.repositories().await }.await)
}

/// Which of these repositories have a project, for the list.
#[tauri::command]
pub async fn github_contents<R: Runtime>(
    app: AppHandle<R>,
    names: Vec<String>,
) -> CommandResult<BTreeMap<String, Holds>> {
    answer(async { github(&app)?.contents(&names).await }.await)
}

#[tauri::command]
pub async fn github_create<R: Runtime>(
    app: AppHandle<R>,
    json: String,
    name: String,
    description: String,
    private: bool,
) -> CommandResult<String> {
    let result = async {
        github(&app)?
            .create(&json, &name, &description, private)
            .await
    }
    .await;
    let made = result.clone().unwrap_or_default();
    record(
        &app,
        &result,
        "GITHUB_CREATE",
        format!("repository={made} private={private}"),
    );
    answer(result)
}

#[tauri::command]
pub async fn github_connect<R: Runtime>(
    app: AppHandle<R>,
    json: String,
    name: String,
) -> CommandResult<()> {
    let detail = format!("repository={name}");
    let result = apart(&app, move |g, _| g.connect(&json, &name, &g.keys.token()?)).await;
    record(&app, &result, "GITHUB_CONNECT", detail);
    answer(result)
}

#[tauri::command]
pub async fn github_commit<R: Runtime>(
    app: AppHandle<R>,
    json: String,
    message: String,
) -> CommandResult<String> {
    let result = apart(&app, move |g, tia| g.commit(&json, &message, tia)).await;
    let made = result.clone().unwrap_or_default();
    record(&app, &result, "GITHUB_VERSION", format!("version={made}"));
    answer(result)
}

#[tauri::command]
pub async fn github_push<R: Runtime>(app: AppHandle<R>, project: String) -> CommandResult<()> {
    let detail = format!("project={project}");
    let result = apart(&app, move |g, _| g.push(&project, &g.keys.token()?)).await;
    record(&app, &result, "GITHUB_SEND", detail);
    answer(result)
}

#[tauri::command]
pub async fn github_fetch<R: Runtime>(app: AppHandle<R>, project: String) -> CommandResult<()> {
    answer(apart(&app, move |g, _| g.fetch(&project, &g.keys.token()?)).await)
}

#[tauri::command]
pub async fn github_merge<R: Runtime>(
    app: AppHandle<R>,
    json: String,
    choices: BTreeMap<String, Side>,
    seen: Option<String>,
    message: String,
) -> CommandResult<Pulled> {
    let merge = move |g: &GitHub, tia: &TiaService| {
        g.merge(&json, &choices, seen.as_deref(), &message, tia)
    };
    answer(apart(&app, merge).await)
}

#[tauri::command]
pub async fn github_accept<R: Runtime>(
    app: AppHandle<R>,
    project: String,
    version: String,
) -> CommandResult<()> {
    let detail = format!("project={project} version={version}");
    let result = apart(&app, move |g, _| g.accept(&project, &version)).await;
    record(&app, &result, "GITHUB_TAKE_OVER", detail);
    answer(result)
}

#[tauri::command]
pub async fn github_history<R: Runtime>(
    app: AppHandle<R>,
    project: String,
    skip: usize,
    count: usize,
) -> CommandResult<Vec<Version>> {
    answer(apart(&app, move |g, _| g.history(&project, skip, count)).await)
}

#[tauri::command]
pub async fn github_changes<R: Runtime>(
    app: AppHandle<R>,
    project: String,
    version: String,
) -> CommandResult<Vec<Change>> {
    answer(apart(&app, move |g, _| g.changes(&project, &version)).await)
}

#[tauri::command]
pub async fn github_branches<R: Runtime>(
    app: AppHandle<R>,
    project: String,
) -> CommandResult<Vec<Branch>> {
    answer(apart(&app, move |g, _| g.branches(&project)).await)
}

/// `json` is the project in the window. `from` stands on the left, `to` on the right.
#[tauri::command]
pub async fn github_compare<R: Runtime>(
    app: AppHandle<R>,
    json: String,
    from: Point,
    to: Point,
) -> CommandResult<Compared> {
    answer(apart(&app, move |g, tia| g.compare(&json, [&from, &to], tia)).await)
}

#[tauri::command]
pub async fn github_version<R: Runtime>(
    app: AppHandle<R>,
    project: String,
    version: String,
) -> CommandResult<Loaded> {
    answer(apart(&app, move |g, tia| g.version(&project, &version, tia)).await)
}

/// The window has opened an older version, or the newest one again.
#[tauri::command]
pub async fn github_visit<R: Runtime>(
    app: AppHandle<R>,
    json: String,
    version: Option<String>,
) -> CommandResult<()> {
    let detail = format!("version={}", version.as_deref().unwrap_or("newest"));
    let result = apart(&app, move |g, tia| g.visit(&json, version.as_deref(), tia)).await;
    record(&app, &result, "GITHUB_GO_TO", detail);
    answer(result)
}

#[tauri::command]
pub async fn github_arrive<R: Runtime>(
    app: AppHandle<R>,
    name: String,
    spot: Option<Spot>,
) -> CommandResult<Arrival> {
    answer(
        apart(&app, move |g, tia| {
            g.arrive(&name, spot.as_ref(), &g.keys.token()?, tia)
        })
        .await,
    )
}

/// Writes a version as a project file; a window of the system asks where. The open project stays as it is.
#[tauri::command]
pub async fn github_save_version<R: Runtime>(
    app: AppHandle<R>,
    project: String,
    version: String,
) -> CommandResult<Option<PathBuf>> {
    let result = async {
        let (name, content) = apart(&app, move |g, _| g.file_of(&project, &version)).await?;
        let saved = files::save_copy(&app, &name, &content).await;
        saved.map_err(Problem::Other)
    }
    .await;
    if let Ok(Some(path)) = &result {
        let detail = format!("path={}", path.display());
        record(&app, &result, "GITHUB_SAVE_VERSION", detail);
        app.state::<LastSaved>().set(path);
    }
    answer(result)
}

#[tauri::command]
pub async fn github_arrived<R: Runtime>(app: AppHandle<R>, project: String) -> CommandResult<()> {
    let detail = format!("project={project}");
    let result = apart(&app, move |g, _| g.arrived(&project)).await;
    record(&app, &result, "GITHUB_OPEN", detail);
    answer(result)
}

#[tauri::command]
pub async fn github_unlink<R: Runtime>(app: AppHandle<R>, project: String) -> CommandResult<()> {
    let detail = format!("project={project}");
    let result = apart(&app, move |g, _| g.unlink(&project)).await;
    record(&app, &result, "GITHUB_UNLINK", detail);
    answer(result)
}

#[tauri::command]
pub async fn github_page<R: Runtime>(app: AppHandle<R>, page: Page) -> CommandResult<()> {
    let address = apart(&app, move |g, _| match page {
        Page::Project { project } => g.page(&project, None),
        Page::Version { project, version } => g.page(&project, Some(&version)),
        Page::NewToken => Ok(NEW_TOKEN.to_string()),
        Page::Device => Ok(DEVICE.to_string()),
    });
    let shown = address
        .await
        .and_then(|a| desktop::open_page(&a).map_err(Problem::Other));
    answer(shown)
}
