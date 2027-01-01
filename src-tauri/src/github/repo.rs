//! The history of one project: a bare Git repository in the data folder of the application.
//!
//! There are no working files. A version is made straight from the project, so nothing on the disk can be out of step
//! with it, and other files of the repository (a README, for example) stay as they are.

use super::Problem;
use crate::stamp::Stamp;
use git2::{
    build::TreeUpdateBuilder, Commit, Cred, Direction, ErrorCode, FetchOptions, FetchPrune,
    FileMode, ObjectType, Oid, ProxyOptions, PushOptions, RemoteCallbacks, Repository,
    RepositoryInitOptions, Signature, Sort,
};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{hash_map::Entry, HashMap};
use std::path::Path;

pub const DEFAULT_BRANCH: &str = "main";
const FILE: &str = "project.plcproj";
const ENDING: &str = ".plcproj";
const REMOTE: &str = "origin";
const BRANCH_KEY: &str = "plcsim.branch";
const FILE_KEY: &str = "plcsim.file";
const VISIT_KEY: &str = "plcsim.visit";
const LINK_MODE: i32 = 0o120_000;
/// Deeper folders are not looked through, and more files than this are not offered.
const MAX_DEPTH: usize = 12;
const MAX_SPOTS: usize = 100;
/// Of all branches together. Folders can name each other, so a small repository can have endless paths.
const MAX_LOOKED: usize = 1_000_000;
/// GitHub refuses a file of 100 MB.
const MAX_PUSHED: usize = 95 * 1024 * 1024;
const MAX_READ: usize = 256 * 1024 * 1024;

type Done<T> = Result<T, Problem>;

/// Whether a file with this name is a project.
pub fn is_project(name: &str) -> bool {
    name.to_lowercase().ends_with(ENDING)
}

pub struct Repo {
    git: Repository,
    branch: String,
    file: String,
}

/// A project file in a repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spot {
    pub branch: String,
    /// With its folders.
    pub file: String,
    /// The last version of the branch.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub at: String,
}

impl Spot {
    pub fn same(&self, other: &Self) -> bool {
        self.branch == other.branch && self.file == other.file
    }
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

    /// Takes the whole history of a repository. Where the project is in it says `settle`.
    pub fn clone(folder: &Path, url: &str, access: &Access) -> Done<Self> {
        let mut repo = Self::create(folder, url)?;
        let main = {
            let mut remote = repo.git.find_remote(REMOTE)?;
            let connection =
                remote.connect_auth(Direction::Fetch, Some(access.callbacks()), Some(proxy()))?;
            let head = connection.default_branch().ok();
            let head = head.and_then(|name| name.as_str().ok().map(str::to_string));
            head.and_then(|name| name.strip_prefix("refs/heads/").map(str::to_string))
        };
        repo.fetch(access)?;
        // The main branch can be named but missing, while others are there.
        let names: Vec<String> = repo.branches()?.into_iter().map(|(name, _)| name).collect();
        repo.branch = main
            .filter(|name| names.contains(name))
            .or_else(|| names.first().cloned())
            .ok_or(Problem::Empty)?;
        repo.remember()?;
        Ok(repo)
    }

    /// Every project file on every branch, the main one first.
    pub fn spots(&self) -> Done<Vec<Spot>> {
        let mut branches = self.branches()?;
        branches.sort_by_key(|(name, _)| *name != self.branch);
        let mut seen: HashMap<Oid, Vec<String>> = HashMap::new();
        let mut all = Vec::new();
        let mut left = MAX_LOOKED;
        for (branch, tip) in branches {
            let commit = self.git.find_commit(tip)?;
            let files = match seen.entry(commit.tree_id()) {
                Entry::Occupied(known) => known.into_mut(),
                Entry::Vacant(new) => new.insert(self.files_in(commit.tree_id(), &mut left)?),
            };
            let version = self.version(tip)?;
            all.extend(files.iter().map(|file| Spot {
                branch: branch.clone(),
                file: file.clone(),
                title: version.title.clone(),
                at: version.at.clone(),
            }));
        }
        all.truncate(MAX_SPOTS);
        Ok(all)
    }

    /// The project files of a tree, the ones closest to its top first.
    fn files_in(&self, root: Oid, left: &mut usize) -> Done<Vec<String>> {
        let mut found = Vec::new();
        let mut open = vec![(String::new(), root, 0)];
        while let Some((folder, id, depth)) = open.pop() {
            for entry in self.git.find_tree(id)?.iter() {
                if *left == 0 || found.len() >= MAX_SPOTS {
                    tracing::warn!("the repository is too large to look through all of it");
                    open.clear();
                    break;
                }
                *left -= 1;
                // A name that is no text cannot be asked for either.
                let Ok(name) = std::str::from_utf8(entry.name_bytes()) else {
                    continue;
                };
                let path = format!("{folder}{name}");
                match entry.kind() {
                    Some(ObjectType::Tree) if depth < MAX_DEPTH => {
                        open.push((format!("{path}/"), entry.id(), depth + 1));
                    }
                    Some(ObjectType::Blob) if entry.filemode() != LINK_MODE && is_project(name) => {
                        found.push(path);
                    }
                    _ => {}
                }
            }
        }
        found.sort_by_key(|path| (path.matches('/').count(), path != FILE, path.clone()));
        Ok(found)
    }

    /// From now on the project is this file on this branch. For a repository that was just cloned.
    pub fn settle(&mut self, spot: &Spot) -> Done<()> {
        self.branch.clone_from(&spot.branch);
        self.file.clone_from(&spot.file);
        let head = self.remote_head().ok_or(Problem::Empty)?;
        self.git.set_head(&self.local_name())?;
        self.git
            .reference(&self.local_name(), head, true, "clone")?;
        self.remember()
    }

    /// The name that Git gives to a content.
    pub fn sum(content: &str) -> Done<Oid> {
        Ok(Oid::hash_object(ObjectType::Blob, content.as_bytes())?)
    }

    fn entry(&self, at: Oid) -> Done<Option<Oid>> {
        let tree = self.git.find_commit(at)?.tree()?;
        match tree.get_path(Path::new(&self.file)) {
            Ok(entry) => Ok(Some(entry.id())),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Remembers that an older version is open, and the text of the project right after it was opened. Kept with the
    /// repository: after a restart, edits of an old version must not count as work on the newest one.
    pub fn visit(&self, version: Oid, sum: Oid) -> Done<()> {
        let mut config = self.git.config()?;
        match self.head() == Some(version) {
            true => self.leave(),
            false => Ok(config.set_str(VISIT_KEY, &format!("{version} {sum}"))?),
        }
    }

    /// The older version that is open, and the text it had when it was opened.
    pub fn visited(&self) -> Option<(Oid, Oid)> {
        let kept = self.git.config().ok()?.get_string(VISIT_KEY).ok()?;
        let (version, sum) = kept.split_once(' ')?;
        Some((self.id(version).ok()?, Oid::from_str(sum).ok()?))
    }

    pub fn leave(&self) -> Done<()> {
        match self.git.config()?.remove(VISIT_KEY) {
            Err(e) if e.code() != ErrorCode::NotFound => Err(e.into()),
            _ => Ok(()),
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

    pub fn file(&self) -> &str {
        &self.file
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
        let Some(entry) = self.entry(at)? else {
            return Ok(None);
        };
        // Looked at before it is read: the repository can come from anybody.
        let (size, kind) = self.git.odb()?.read_header(entry)?;
        if kind != ObjectType::Blob || size > MAX_READ {
            return Err(Problem::TooLarge);
        }
        let blob = self.git.find_blob(entry)?;
        let text = std::str::from_utf8(blob.content()).map_err(|_| Problem::Damaged)?;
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
        let before = match parents.last() {
            Some(before) => before.tree()?,
            None => self.git.find_tree(self.git.treebuilder(None)?.write()?)?,
        };
        let blob = self.git.blob(content.as_bytes())?;
        let tree = TreeUpdateBuilder::new()
            .upsert(self.file.as_str(), blob, FileMode::Blob)
            .create_updated(&self.git, &before)?;
        let tree = self.git.find_tree(tree)?;
        let who = Signature::now(&author.name, &author.email)?;
        let parents: Vec<&Commit> = parents.iter().collect();
        Ok(self
            .git
            .commit(name, &who, &who, message, &tree, &parents)?)
    }

    /// Puts a new version after the last one.
    pub fn commit(&self, content: &str, message: &str, author: &Author) -> Done<Oid> {
        let parents: Vec<Oid> = self.head().into_iter().collect();
        let made = self.make(content, message, author, &parents, Some(&self.local_name()))?;
        self.leave()?;
        Ok(made)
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
        self.leave()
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
            at: Stamp::from_seconds(commit.time().seconds())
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
