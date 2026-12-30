//! Projects on GitHub: signing in, a repository for a project, versions, sending, fetching and the history.
//!
//! Nothing goes to GitHub without a command of the user. The token stays in the keychain (`account.rs`) and is given
//! only to GitHub. What comes from there reaches the window as the text of a project; it becomes the last version here
//! only after the window has taken it over (`accept`), so a refused question loses nothing.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod account;
mod api;
pub mod commands;
mod compare;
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
    pub changes: Vec<Change>,
    /// Versions to send and to fetch.
    pub ahead: usize,
    pub behind: usize,
    pub last: Option<Version>,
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
    let value: Value = serde_json::from_str(text).map_err(|_| Problem::NoProject)?;
    value.is_object().then_some(value).ok_or(Problem::NoProject)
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
        Ok(Some(Link {
            full_name: self.name_of(&repo)?,
            branch: repo.branch().to_string(),
            changes: project::changes(&old, &project),
            ahead,
            behind,
            last: repo
                .history(0, usize::MAX)?
                .into_iter()
                .find(|v| !v.incoming),
            import_missing,
        }))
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
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        self.repo(project)?.push(&self.access(token))
    }

    pub fn fetch(&self, project: &str, token: &str) -> Done<()> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        self.repo(project)?.fetch(&self.access(token))
    }

    /// Joins the fetched versions with the ones here. Changes that are in no version yet would get lost, so they have
    /// to become one first.
    pub fn merge(
        &self,
        json: &str,
        choices: &BTreeMap<String, Side>,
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
        let merged = project::merge(&old, &ours, &theirs, choices);
        if !merged.conflicts.is_empty() {
            return Ok(Pulled::Conflicts {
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

    /// Fetches a repository. It counts only after `arrived`.
    pub fn arrive(&self, name: &str, token: &str, tia: &TiaService) -> Done<Loaded> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let name = full_name(name)?;
        let place = self.folder.join(ARRIVING);
        self.clear(&place)?;
        std::fs::create_dir_all(&self.folder).map_err(|e| Problem::Other(e.to_string()))?;
        let repo = Repo::clone(&place, &self.url(name), &self.access(token))?;
        let head = repo.head().ok_or(Problem::Empty)?;
        let text = repo.content(head)?.ok_or(Problem::NoProject)?;
        let known = project::text(&parse(&text)?, "id").to_string();
        // A file from before projects had an id gets one that is the same on every computer.
        let id = match known.is_empty() {
            true => format!(
                "github-{}",
                hex::encode(Sha256::digest(name))
                    .get(..16)
                    .unwrap_or_default()
            ),
            false => known,
        };
        let mut loaded = self.loaded(&text, tia, Some(&id))?;
        loaded.linked = self.place(&loaded.id)?.exists();
        Ok(loaded)
    }

    /// The window has taken the fetched project over, or it links its own project to that repository.
    pub fn arrived(&self, project: &str) -> Done<()> {
        let _turn = self.turn.try_lock().ok_or(Problem::Busy)?;
        let (from, to) = (self.folder.join(ARRIVING), self.place(project)?);
        if !from.is_dir() {
            return Err(Problem::Stale);
        }
        let other = |e: std::io::Error| Problem::Other(e.to_string());
        // The repository that was here goes only when the new one stands in its place.
        let old = to.with_extension(OLD);
        self.clear(&old)?;
        let before = to.exists();
        if before {
            storage::rename(&to, &old).map_err(other)?;
        }
        if let Err(e) = storage::rename(&from, &to) {
            if before {
                if let Err(e) = storage::rename(&old, &to) {
                    tracing::error!(error = %e, folder = %old.display(), "repository not put back");
                }
            }
            return Err(other(e));
        }
        if let Err(e) = self.clear(&old) {
            tracing::warn!(error = ?e, "the replaced repository was not removed");
        }
        Ok(())
    }

    /// Puts back what `arrived` had set aside when the application ended in the middle of it.
    fn put_back(folder: &Path) {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        for old in entries.map(|e| e.path()) {
            let place = old.with_extension("");
            if old.extension().is_some_and(|e| e == OLD) && !place.exists() {
                if let Err(e) = storage::rename(&old, &place) {
                    tracing::error!(error = %e, folder = %old.display(), "repository not put back");
                }
            }
        }
    }

    /// Forgets the history on this computer. The repository on GitHub stays.
    pub fn unlink(&self, project: &str) -> Done<()> {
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
