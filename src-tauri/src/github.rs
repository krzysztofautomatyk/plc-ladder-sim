//! Projects on GitHub: signing in, a repository for a project, versions, sending, fetching and the history.
//!
//! Nothing goes to GitHub without a command of the user. The token stays in the keychain (`account.rs`) and is given
//! only to GitHub. What comes from there reaches the window as the text of a project; it becomes the last version here
//! only after the window has taken it over (`accept`), so a refused question loses nothing.

mod account;
mod api;
mod arrive;
mod blocks;
pub mod commands;
mod compare;
mod imports;
mod problem;
// Fixed groups of three sides, which are indexed by constants.
#[allow(clippy::indexing_slicing)]
mod project;
mod repo;
mod sign_in;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;

use crate::files;
use crate::storage;
use crate::tia::service::TiaService;
use account::Keys;
use api::{Account, Api, CLIENT_ID};
use parking_lot::Mutex;
pub use problem::Problem;
use project::{Change, Conflict, Side};
use repo::{Access, Author, Repo, Version};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sign_in::Asking;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::Duration;

const HOST: &str = "https://github.com";
const API: &str = "https://api.github.com";
const FOLDER: &str = "github";
/// A repository that is being opened, until the window has taken its project over.
const ARRIVING: &str = "arriving";
/// Ending of a repository that is being replaced.
const OLD: &str = "old";
const MAX_NAME: usize = 100;
const MAX_MESSAGE: usize = 5000;
/// Longer than any project needs, but a dead connection does not hold the window for ever.
const PATIENCE: Duration = Duration::from_secs(300);

type Done<T> = Result<T, Problem>;

#[derive(Debug, Serialize)]
pub struct Status {
    pub account: Option<Account>,
    /// Signing in through the browser, and with the account of GitHub CLI.
    pub browser: bool,
    pub tool: bool,
    /// The token could not be kept, so signing in ends with the application.
    pub fleeting: bool,
    pub link: Option<Link>,
}

/// The repository of the open project.
#[derive(Debug, Serialize)]
pub struct Link {
    pub full_name: String,
    pub branch: String,
    pub file: String,
    pub changes: Vec<Change>,
    /// Versions to send and to fetch.
    pub ahead: usize,
    pub behind: usize,
    pub last: Option<Version>,
    /// The older version that is open, with edits or without.
    pub visited: Option<Version>,
    /// Something was changed since it was opened.
    pub edited: bool,
    /// The import from TIA Portal is neither on this computer nor in the last version.
    pub import_missing: bool,
}

/// A project from GitHub, for the window.
#[derive(Debug, Serialize)]
pub struct Loaded {
    pub json: String,
    pub id: String,
    pub name: String,
    /// This project has a history here already.
    pub linked: bool,
    pub import_problem: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Pulled {
    UpToDate,
    Conflicts {
        /// The version of GitHub that they are about.
        there: String,
        conflicts: Vec<Conflict>,
    },
    Ready {
        /// For `accept`, after the window has taken the project over.
        version: String,
        project: Loaded,
        renamed: Vec<String>,
    },
}

pub struct GitHub {
    folder: PathBuf,
    /// Address of the repositories; a folder in tests.
    host: String,
    keys: Arc<Keys>,
    api: Api,
    /// One thing at a time with the repositories.
    turn: Mutex<()>,
    /// What waits for the network has a turn of its own: a dead connection must not hold up the versions here.
    net: Mutex<()>,
    asking: Mutex<Option<Asking>>,
    /// Counts the sign-ins, so that an old one stops waiting.
    round: AtomicU64,
}

/// `owner/name`, as GitHub allows them. The name goes into an address.
fn full_name(text: &str) -> Done<&str> {
    let good = |part: &str| {
        !part.is_empty()
            && part.len() <= MAX_NAME
            && !matches!(part, "." | "..")
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    match text.split_once('/') {
        Some((owner, name)) if good(owner) && good(name) => Ok(text),
        _ => Err(Problem::BadName),
    }
}

fn message(text: &str) -> Done<String> {
    let text: String = text
        .trim()
        .replace('\0', "")
        .chars()
        .take(MAX_MESSAGE)
        .collect();
    (!text.is_empty()).then_some(text).ok_or(Problem::NoMessage)
}

fn parse(text: &str) -> Done<Value> {
    // An editor of Windows can put a mark at the beginning.
    let text = text.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(text).map_err(|_| Problem::Damaged)?;
    value.is_object().then_some(value).ok_or(Problem::Damaged)
}

fn author(account: &Account) -> Author {
    let name = account.name.as_deref().filter(|n| !n.trim().is_empty());
    Author {
        name: name.unwrap_or(&account.login).to_string(),
        // The address that GitHub gives for this: the real one stays private.
        email: format!("{}+{}@users.noreply.github.com", account.id, account.login),
    }
}

impl GitHub {
    pub fn open(data: &Path) -> Done<Self> {
        Self::with(data, HOST, API, true)
    }

    fn with(data: &Path, host: &str, api: &str, keychain: bool) -> Done<Self> {
        let folder = data.join(FOLDER);
        Self::put_back(&folder);
        Ok(Self {
            folder,
            host: host.into(),
            keys: Arc::new(Keys::new(keychain)),
            api: Api::new(api, host)?,
            turn: Mutex::new(()),
            net: Mutex::new(()),
            asking: Mutex::new(None),
            round: AtomicU64::new(0),
        })
    }

    fn url(&self, full_name: &str) -> String {
        format!("{}/{full_name}.git", self.host)
    }

    fn access<'a>(&'a self, token: &'a str) -> Access<'a> {
        Access {
            token,
            host: &self.host,
        }
    }

    /// The id comes from a file, so its sum names the folder.
    fn place(&self, project: &str) -> Done<PathBuf> {
        if project.is_empty() {
            return Err(Problem::NoProject);
        }
        let sum = hex::encode(Sha256::digest(project));
        Ok(self.folder.join(sum.get(..32).unwrap_or(&sum)))
    }

    fn repo(&self, project: &str) -> Done<Repo> {
        Repo::open(&self.place(project)?)?.ok_or(Problem::NotLinked)
    }

    fn name_of(&self, repo: &Repo) -> Done<String> {
        let url = repo.url()?;
        let name = url.strip_prefix(&format!("{}/", self.host));
        Ok(name
            .and_then(|n| n.strip_suffix(".git"))
            .unwrap_or(&url)
            .to_string())
    }

    fn me(&self) -> Done<Account> {
        account::known(&self.folder).ok_or(Problem::SignedOut)
    }

    // ── The open project ────────────────────────────────────────────────────

    /// The project as it goes into the repository, with its import from TIA Portal.
    fn pack(&self, json: &str, tia: &TiaService, repo: &Repo) -> Done<(Value, bool)> {
        let last = |id: &str| -> Option<Value> {
            let text = repo.content(repo.head()?).ok()??;
            files::import_of(parse(&text).ok()?, id)
        };
        let (project, _) = files::pack(json, tia, last).map_err(Problem::Other)?;
        let missing = files::mirror_of(&project).is_some() && project.get(files::IMPORT).is_none();
        Ok((project::stable(project), missing))
    }

    fn loaded(&self, text: &str, tia: &TiaService, id: Option<&str>) -> Done<Loaded> {
        let mut project = parse(text)?;
        if let (Some(id), Some(fields)) = (id, project.as_object_mut()) {
            fields.insert("id".into(), Value::String(id.into()));
        }
        let unpacked = files::unpack(&project.to_string(), tia).map_err(Problem::Other)?;
        Ok(Loaded {
            id: project::text(&unpacked.project, "id").to_string(),
            name: project::text(&unpacked.project, "name").to_string(),
            json: unpacked.json,
            linked: false,
            import_problem: unpacked.problem,
        })
    }

    pub fn status(&self, json: Option<&str>, tia: &TiaService) -> Done<Status> {
        let _turn = self
            .turn
            .try_lock_for(Duration::from_secs(5))
            .ok_or(Problem::Busy)?;
        let link = json.map(|json| self.link(json, tia)).transpose()?.flatten();
        Ok(Status {
            account: account::known(&self.folder),
            browser: CLIENT_ID.is_some(),
            tool: account::has_tool(),
            fleeting: self.keys.fleeting(),
            link,
        })
    }

    fn link(&self, json: &str, tia: &TiaService) -> Done<Option<Link>> {
        let id = project::text(&parse(json)?, "id").to_string();
        if id.is_empty() {
            return Ok(None);
        }
        let Some(repo) = Repo::open(&self.place(&id)?)? else {
            return Ok(None);
        };
        let (project, import_missing) = self.pack(json, tia, &repo)?;
        let old = match repo.head() {
            Some(head) => repo.content(head)?.map(|text| parse(&text)).transpose()?,
            None => None,
        };
        let old = project::stable(old.unwrap_or_else(|| Value::Object(Default::default())));
        let (ahead, behind) = repo.distance()?;
        let changes = project::changes(&old, &project);
        let last = repo.head().map(|id| repo.version(id)).transpose()?;
        // The same as the newest one is the newest one, whatever way it came.
        let visit = repo.visited().filter(|_| !changes.is_empty());
        let (visited, edited) = match visit {
            Some((id, sum)) => (Some(repo.version(id)?), Self::sum(&project)? != sum),
            None => (None, false),
        };
        Ok(Some(Link {
            full_name: self.name_of(&repo)?,
            branch: repo.branch().to_string(),
            file: repo.file().to_string(),
            changes,
            ahead,
            behind,
            last,
            visited,
            edited,
            import_missing,
        }))
    }

    fn sum(project: &Value) -> Done<git2::Oid> {
        Repo::sum(&project::write(project).map_err(Problem::Other)?)
    }

    /// The window has opened this version; `json` is what it made of it.
    /// Without a version it is the newest one again.
    pub fn visit(&self, json: &str, version: Option<&str>, tia: &TiaService) -> Done<()> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let repo = self.repo(project::text(&parse(json)?, "id"))?;
        let Some(version) = version else {
            return repo.leave();
        };
        let (project, _) = self.pack(json, tia, &repo)?;
        repo.visit(repo.id(version)?, Self::sum(&project)?)
    }

    /// Makes a repository on GitHub and links the project to it. The versions are sent by `push`.
    pub async fn create(&self, json: &str, name: &str, text: &str, private: bool) -> Done<String> {
        full_name(&format!("me/{name}"))?;
        let id = project::text(&parse(json)?, "id").to_string();
        let place = self.place(&id)?;
        if place.exists() {
            return Err(Problem::AlreadyLinked);
        }
        let made = self
            .api
            .create(&self.token().await?, name, text, private)
            .await?;
        full_name(&made.full_name)?;
        let _turn = self.turn.lock();
        Repo::create(&place, &self.url(&made.full_name))?;
        Ok(made.full_name)
    }

    /// Links the project to a repository that the user has made on GitHub and that is still empty.
    pub fn connect(&self, json: &str, name: &str, token: &str) -> Done<()> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let place = self.place(project::text(&parse(json)?, "id"))?;
        if place.exists() {
            return Err(Problem::AlreadyLinked);
        }
        let repo = Repo::create(&place, &self.url(full_name(name)?))?;
        match repo.nothing_there(&self.access(token)) {
            Ok(true) => Ok(()),
            other => {
                self.clear(&place)?;
                Err(other.err().unwrap_or(Problem::NotEmpty))
            }
        }
    }

    /// Makes a version of the project as it is now.
    pub fn commit(&self, json: &str, text: &str, tia: &TiaService) -> Done<String> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let (text, me) = (message(text)?, self.me()?);
        let repo = self.repo(project::text(&parse(json)?, "id"))?;
        let (project, _) = self.pack(json, tia, &repo)?;
        let content = project::write(&project).map_err(Problem::Other)?;
        if let Some(head) = repo.head() {
            let old = repo.content(head)?.and_then(|text| parse(&text).ok());
            if old.is_some_and(|old| project::stable(old) == project) {
                return Err(Problem::NothingChanged);
            }
        }
        Ok(repo.commit(&content, &text, &author(&me))?.to_string())
    }

    pub fn push(&self, project: &str, token: &str) -> Done<()> {
        let _net = self.net.try_lock().ok_or(Problem::Busy)?;
        self.repo(project)?.push(&self.access(token))
    }

    pub fn fetch(&self, project: &str, token: &str) -> Done<()> {
        let _net = self.net.try_lock().ok_or(Problem::Busy)?;
        self.repo(project)?.fetch(&self.access(token))
    }

    /// Joins the fetched versions with the ones here. Changes that are in no version yet would get lost, so they have
    /// to become one first.
    /// `seen` is the version of GitHub that the choices are about; for a newer one they do not count.
    pub fn merge(
        &self,
        json: &str,
        choices: &BTreeMap<String, Side>,
        seen: Option<&str>,
        text: &str,
        tia: &TiaService,
    ) -> Done<Pulled> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let id = project::text(&parse(json)?, "id").to_string();
        let repo = self.repo(&id)?;
        let (_, behind) = repo.distance()?;
        let (Some(there), true) = (repo.remote_head(), behind > 0) else {
            return Ok(Pulled::UpToDate);
        };
        let version = |at| -> Done<Value> {
            let text = repo.content(at)?.ok_or(Problem::NoProject)?;
            Ok(project::stable(parse(&text)?))
        };
        let theirs = version(there)?;
        let (project, _) = self.pack(json, tia, &repo)?;
        let here = repo.head();
        let ours = here.map(version).transpose()?;
        // Nothing has to be joined when the project here is the one of GitHub already.
        if ours.as_ref().is_some_and(|ours| *ours != project) && project != theirs {
            return Err(Problem::ChangesFirst);
        }
        let ready = |at: git2::Oid, content: &str, renamed| -> Done<Pulled> {
            Ok(Pulled::Ready {
                version: at.to_string(),
                project: self.loaded(content, tia, Some(&id))?,
                renamed,
            })
        };
        let (Some(here), Some(ours)) = (here, ours) else {
            return Err(Problem::ChangesFirst);
        };
        let base = repo.base(here, there);
        if base == Some(here) {
            return ready(
                there,
                &project::write(&theirs).map_err(Problem::Other)?,
                Vec::new(),
            );
        }
        let old = base.map(version).transpose()?;
        let old = old.unwrap_or_else(|| Value::Object(Default::default()));
        let none = BTreeMap::new();
        let known = seen == Some(there.to_string().as_str());
        let merged = project::merge(&old, &ours, &theirs, if known { choices } else { &none });
        if !merged.conflicts.is_empty() {
            return Ok(Pulled::Conflicts {
                there: there.to_string(),
                conflicts: merged.conflicts,
            });
        }
        let content = project::write(&merged.project).map_err(Problem::Other)?;
        let made = repo.join(
            &content,
            &message(text)?,
            &author(&self.me()?),
            [here, there],
        )?;
        ready(made, &content, merged.renamed)
    }

    /// The window has taken the project of this version over.
    pub fn accept(&self, project: &str, version: &str) -> Done<()> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let repo = self.repo(project)?;
        repo.accept(repo.id(version)?)
    }

    pub fn history(&self, project: &str, skip: usize, count: usize) -> Done<Vec<Version>> {
        self.repo(project)?.history(skip, count.min(200))
    }

    /// What a version has changed.
    pub fn changes(&self, project: &str, version: &str) -> Done<Vec<Change>> {
        let repo = self.repo(project)?;
        let id = repo.id(version)?;
        let read = |at: Option<git2::Oid>| -> Done<Value> {
            let text = at.map(|at| repo.content(at)).transpose()?.flatten();
            let value = text.map(|text| parse(&text)).transpose()?;
            Ok(project::stable(
                value.unwrap_or_else(|| Value::Object(Default::default())),
            ))
        };
        Ok(project::changes(&read(repo.parent(id)?)?, &read(Some(id))?))
    }

    /// The project as it was in a version. The window shows it as a change that can be saved.
    pub fn version(&self, project: &str, version: &str, tia: &TiaService) -> Done<Loaded> {
        let repo = self.repo(project)?;
        let text = repo.content(repo.id(version)?)?.ok_or(Problem::NoProject)?;
        self.loaded(&text, tia, Some(project))
    }

    /// Forgets the history on this computer. The repository on GitHub stays.
    pub fn unlink(&self, project: &str) -> Done<()> {
        let _net = self.net.try_lock().ok_or(Problem::Busy)?;
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        self.clear(&self.place(project)?)
    }

    /// Removes a repository of the application, which is always a folder right below its own.
    fn clear(&self, place: &Path) -> Done<()> {
        if place.parent() != Some(&self.folder) || !place.exists() {
            return Ok(());
        }
        storage::remove_folder(place).map_err(|e| Problem::Other(e.to_string()))
    }

    pub fn page(&self, project: &str, version: Option<&str>) -> Done<String> {
        let repo = self.repo(project)?;
        let name = self.name_of(&repo)?;
        let page = match version {
            Some(version) => format!("/commit/{}", repo.id(version)?),
            None => String::new(),
        };
        Ok(format!("{}/{}{page}", self.host, full_name(&name)?))
    }
}
