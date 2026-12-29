//! The history of one project: a bare Git repository in the data folder of the application.
//!
//! There are no working files. A version is made straight from the project, so nothing on the disk can be out of step
//! with it, and other files of the repository (a README, for example) stay as they are.

use super::Problem;
use chrono::DateTime;
use git2::{
    Commit, Cred, Direction, ErrorCode, FetchOptions, FetchPrune, ObjectType, Oid, ProxyOptions,
    PushOptions, RemoteCallbacks, Repository, RepositoryInitOptions, Signature, Sort,
};
use serde::Serialize;
use std::cell::RefCell;
use std::path::Path;

pub const DEFAULT_BRANCH: &str = "main";
const FILE: &str = "project.plcproj";
const ENDING: &str = ".plcproj";
const REMOTE: &str = "origin";
const BRANCH_KEY: &str = "plcsim.branch";
const FILE_KEY: &str = "plcsim.file";
const FILE_MODE: i32 = 0o100_644;
/// GitHub refuses a file of 100 MB.
const MAX_PUSHED: usize = 95 * 1024 * 1024;
const MAX_READ: usize = 256 * 1024 * 1024;

type Done<T> = Result<T, Problem>;

pub struct Repo {
    git: Repository,
    branch: String,
    file: String,
}

/// Who signs a version.
#[derive(Debug, Clone)]
pub struct Author {
    pub name: String,
    pub email: String,
}

/// For which address the token is, and nothing else.
pub struct Access<'a> {
    pub token: &'a str,
    pub host: &'a str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Version {
    pub id: String,
    pub title: String,
    pub text: String,
    pub author: String,
    pub at: String,
    /// Joins two sides.
    pub merge: bool,
    /// The version before it; of a join the side that was here.
    pub parent: Option<String>,
    /// Not on GitHub yet.
    pub unsent: bool,
    /// On GitHub, but not taken over yet.
    pub incoming: bool,
}

impl Access<'_> {
    /// Whether the address is on this host, and not on one whose name only begins like it.
    pub fn covers(&self, url: &str) -> bool {
        url.strip_prefix(self.host)
            .is_some_and(|rest| rest.starts_with('/'))
    }

    fn callbacks(&self) -> RemoteCallbacks<'_> {
        let mut asked = false;
        let mut callbacks = RemoteCallbacks::new();
        callbacks.credentials(move |url, _, _| {
            // Settings of Git on this computer can point an address elsewhere; the token does not go there.
            if !self.covers(url) {
                return Err(git2::Error::from_str(
                    "the address is not the one of GitHub",
                ));
            }
            // Asked again means refused. Without this Git would ask for ever.
            if std::mem::replace(&mut asked, true) {
                return Err(git2::Error::new(
                    ErrorCode::Auth,
                    git2::ErrorClass::Http,
                    "the token was refused",
                ));
            }
            Cred::userpass_plaintext("x-access-token", self.token)
        });
        callbacks
    }
}

fn proxy<'a>() -> ProxyOptions<'a> {
    let mut proxy = ProxyOptions::new();
    proxy.auto();
    proxy
}

impl Repo {
    pub fn create(folder: &Path, url: &str) -> Done<Self> {
        let mut options = RepositoryInitOptions::new();
        // No templates: they could bring hooks and settings of this computer.
        options
            .bare(true)
            .external_template(false)
            .initial_head(DEFAULT_BRANCH);
        let git = Repository::init_opts(folder, &options)?;
        git.remote(REMOTE, url)?;
        let repo = Self {
            git,
            branch: DEFAULT_BRANCH.into(),
            file: FILE.into(),
        };
        repo.remember()?;
        Ok(repo)
    }

    /// `None` when the project has no history here.
    pub fn open(folder: &Path) -> Done<Option<Self>> {
        if !folder.is_dir() {
            return Ok(None);
        }
        let git = Repository::open_bare(folder)?;
        let config = git.config()?;
        let (branch, file) = (config.get_string(BRANCH_KEY)?, config.get_string(FILE_KEY)?);
        Ok(Some(Self { git, branch, file }))
    }

    /// Whether nobody has put anything into the repository on GitHub yet.
    pub fn nothing_there(&self, access: &Access) -> Done<bool> {
        let mut remote = self.git.find_remote(REMOTE)?;
        let callbacks = Some(access.callbacks());
        let connection = remote.connect_auth(Direction::Fetch, callbacks, Some(proxy()))?;
        Ok(connection.list()?.is_empty())
    }

    fn remember(&self) -> Done<()> {
        let mut config = self.git.config()?;
        config.set_str(BRANCH_KEY, &self.branch)?;
        config.set_str(FILE_KEY, &self.file)?;
        Ok(())
    }

    /// Takes the whole history of a repository and finds the project in it.
    pub fn clone(folder: &Path, url: &str, access: &Access) -> Done<Self> {
        let mut repo = Self::create(folder, url)?;
        let branch = {
            let mut remote = repo.git.find_remote(REMOTE)?;
            let connection =
                remote.connect_auth(Direction::Fetch, Some(access.callbacks()), Some(proxy()))?;
            let head = connection.default_branch().map_err(|_| Problem::Empty)?;
            let head = head.as_str().map_err(|_| Problem::Empty)?.to_string();
            head.strip_prefix("refs/heads/")
                .ok_or(Problem::Empty)?
                .to_string()
        };
        repo.branch = branch;
        repo.fetch(access)?;
        let head = repo.remote_head().ok_or(Problem::Empty)?;
        repo.git.set_head(&repo.local_name())?;
        repo.git
            .reference(&repo.local_name(), head, true, "clone")?;
        repo.file = repo.find_file(head)?;
        repo.remember()?;
        Ok(repo)
    }

    /// `project.plcproj`, or the only project file on the first level.
    fn find_file(&self, at: Oid) -> Done<String> {
        let tree = self.git.find_commit(at)?.tree()?;
        if tree.get_name(FILE).is_some() {
            return Ok(FILE.into());
        }
        let names: Vec<String> = tree
            .iter()
            .filter(|e| e.kind() == Some(ObjectType::Blob))
            .map(|e| String::from_utf8_lossy(e.name_bytes()).into_owned())
            .filter(|name| name.to_lowercase().ends_with(ENDING))
            .collect();
        match names.as_slice() {
            [only] => Ok(only.clone()),
            _ => Err(Problem::NoProject),
        }
    }

    fn local_name(&self) -> String {
        format!("refs/heads/{}", self.branch)
    }

    fn remote_name(&self) -> String {
        format!("refs/remotes/{REMOTE}/{}", self.branch)
    }

    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub fn url(&self) -> Done<String> {
        let remote = self.git.find_remote(REMOTE)?;
        Ok(String::from_utf8_lossy(remote.url_bytes()).into_owned())
    }

    /// The last version here.
    pub fn head(&self) -> Option<Oid> {
        self.git.refname_to_id(&self.local_name()).ok()
    }

    /// The last version on GitHub that is known here.
    pub fn remote_head(&self) -> Option<Oid> {
        self.git.refname_to_id(&self.remote_name()).ok()
    }

    /// The branches on GitHub that are known here, with their last versions.
    pub fn branches(&self) -> Done<Vec<(String, Oid)>> {
        let start = format!("refs/remotes/{REMOTE}/");
        let mut all = Vec::new();
        for one in self.git.references_glob(&format!("{start}*"))? {
            let one = one?;
            let full = String::from_utf8_lossy(one.name_bytes()).into_owned();
            if let (Some(name), Some(tip)) = (full.strip_prefix(&start), one.target()) {
                all.push((name.to_string(), tip));
            }
        }
        Ok(all)
    }

    pub fn id(&self, text: &str) -> Done<Oid> {
        let id = Oid::from_str(text)?;
        self.git.find_commit(id)?;
        Ok(id)
    }

    pub fn base(&self, one: Oid, two: Oid) -> Option<Oid> {
        self.git.merge_base(one, two).ok()
    }

    /// How many versions wait to be sent, and how many to be fetched.
    pub fn distance(&self) -> Done<(usize, usize)> {
        let count = |id: Oid| -> Done<usize> {
            let mut walk = self.git.revwalk()?;
            walk.push(id)?;
            Ok(walk.count())
        };
        Ok(match (self.head(), self.remote_head()) {
            (Some(here), Some(there)) => self.git.graph_ahead_behind(here, there)?,
            (Some(here), None) => (count(here)?, 0),
            (None, Some(there)) => (0, count(there)?),
            (None, None) => (0, 0),
        })
    }

    /// The project file of a version. `None` when that version has none.
    pub fn content(&self, at: Oid) -> Done<Option<String>> {
        let tree = self.git.find_commit(at)?.tree()?;
        let Some(entry) = tree.get_name(&self.file) else {
            return Ok(None);
        };
        // Looked at before it is read: the repository can come from anybody.
        let (size, kind) = self.git.odb()?.read_header(entry.id())?;
        if kind != ObjectType::Blob || size > MAX_READ {
            return Err(Problem::TooLarge);
        }
        let blob = self.git.find_blob(entry.id())?;
        let text = std::str::from_utf8(blob.content()).map_err(|_| Problem::NoProject)?;
        Ok(Some(text.to_string()))
    }

    fn make(
        &self,
        content: &str,
        message: &str,
        author: &Author,
        parents: &[Oid],
        name: Option<&str>,
    ) -> Done<Oid> {
        if content.len() > MAX_PUSHED {
            return Err(Problem::TooLarge);
        }
        let parents: Vec<Commit> = parents
            .iter()
            .map(|id| self.git.find_commit(*id))
            .collect::<Result<_, _>>()?;
        // Of a join the other side: files beside the project come from GitHub.
        let before = parents.last().map(Commit::tree).transpose()?;
        let mut builder = self.git.treebuilder(before.as_ref())?;
        builder.insert(&self.file, self.git.blob(content.as_bytes())?, FILE_MODE)?;
        let tree = self.git.find_tree(builder.write()?)?;
        let who = Signature::now(&author.name, &author.email)?;
        let parents: Vec<&Commit> = parents.iter().collect();
        Ok(self
            .git
            .commit(name, &who, &who, message, &tree, &parents)?)
    }

    /// Puts a new version after the last one.
    pub fn commit(&self, content: &str, message: &str, author: &Author) -> Done<Oid> {
        let parents: Vec<Oid> = self.head().into_iter().collect();
        self.make(content, message, author, &parents, Some(&self.local_name()))
    }

    /// A version that joins both sides. It counts only after `accept`.
    pub fn join(
        &self,
        content: &str,
        message: &str,
        author: &Author,
        sides: [Oid; 2],
    ) -> Done<Oid> {
        self.make(content, message, author, &sides, None)
    }

    /// Makes a prepared or fetched version the last one here. It has to follow the one of now: nothing gets lost.
    pub fn accept(&self, id: Oid) -> Done<()> {
        if let Some(head) = self.head() {
            if head != id && !self.git.graph_descendant_of(id, head)? {
                return Err(Problem::Stale);
            }
        }
        self.git
            .reference(&self.local_name(), id, true, "take over")?;
        Ok(())
    }

    pub fn fetch(&self, access: &Access) -> Done<()> {
        let mut options = FetchOptions::new();
        options
            .remote_callbacks(access.callbacks())
            .proxy_options(proxy());
        // All branches, so that they can be compared; one that is gone on GitHub goes here as well.
        options.prune(FetchPrune::On);
        let names = format!("+refs/heads/*:refs/remotes/{REMOTE}/*");
        self.git
            .find_remote(REMOTE)?
            .fetch(&[names], Some(&mut options), None)?;
        Ok(())
    }

    /// Sends the versions. Never by force: newer ones on GitHub have to be fetched first.
    pub fn push(&self, access: &Access) -> Done<()> {
        let head = self.head().ok_or(Problem::Empty)?;
        let refused = RefCell::new(None);
        let mut callbacks = access.callbacks();
        callbacks.push_update_reference(|_, status| {
            *refused.borrow_mut() = status.map(str::to_string);
            Ok(())
        });
        let mut options = PushOptions::new();
        options.remote_callbacks(callbacks).proxy_options(proxy());
        let name = self.local_name();
        let mut remote = self.git.find_remote(REMOTE)?;
        remote.push(&[format!("{name}:{name}")], Some(&mut options))?;
        drop(options);
        if let Some(reason) = refused.into_inner() {
            let newer = ["fetch first", "non-fast-forward", "stale info"];
            return Err(match newer.iter().any(|n| reason.contains(n)) {
                true => Problem::RemoteNewer,
                false => Problem::Other(reason),
            });
        }
        self.git
            .reference(&self.remote_name(), head, true, "push")?;
        Ok(())
    }

    pub fn version(&self, id: Oid) -> Done<Version> {
        let commit = self.git.find_commit(id)?;
        let message = String::from_utf8_lossy(commit.message_bytes()).into_owned();
        let (title, text) = message.split_once('\n').unwrap_or((&message, ""));
        let covers = |tip: Option<Oid>| -> Done<bool> {
            Ok(match tip {
                Some(tip) => tip == id || self.git.graph_descendant_of(tip, id)?,
                None => false,
            })
        };
        let author = commit.author();
        let author = String::from_utf8_lossy(author.name_bytes()).into_owned();
        Ok(Version {
            id: id.to_string(),
            title: title.trim().to_string(),
            text: text.trim().to_string(),
            author,
            at: DateTime::from_timestamp(commit.time().seconds(), 0)
                .map(|at| at.to_rfc3339())
                .unwrap_or_default(),
            merge: commit.parent_count() > 1,
            parent: commit.parent_ids().next().map(|id| id.to_string()),
            unsent: !covers(self.remote_head())?,
            incoming: !covers(self.head())?,
        })
    }

    /// The versions of both sides, the newest first.
    pub fn history(&self, skip: usize, count: usize) -> Done<Vec<Version>> {
        let mut walk = self.git.revwalk()?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
        for tip in [self.head(), self.remote_head()].into_iter().flatten() {
            walk.push(tip)?;
        }
        walk.skip(skip)
            .take(count)
            .map(|id| self.version(id?))
            .collect()
    }

    /// The version before this one; of a join the side that was here.
    pub fn parent(&self, id: Oid) -> Done<Option<Oid>> {
        Ok(self.git.find_commit(id)?.parent_ids().next())
    }
}
