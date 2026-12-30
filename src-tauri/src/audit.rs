//! =============================================================================
//! Audit trail: operator and system actions in a hash chain.
//!
//! The entries are linked by SHA-256 without a key: each hash covers the hash
//! of the entry before it and every field of the entry (`entry.rs`). The log file
//! is checked when the app starts. The check finds a changed field, and an entry
//! removed, inserted or moved before the end of the file. Whether the end was cut
//! off or the whole file rewritten is found by `seal.rs`, where it is in use.
//!
//! `record` puts an entry into the chain in the memory. The file is written by a
//! thread of its own (`write_in_background`), so nobody waits for the disk.
//! =============================================================================

mod chain;
mod entry;
mod log_file;
mod seal;

use chain::*;
pub use entry::AuditEntry;
use log_file::*;
pub use seal::Key;
use seal::*;

use crate::stamp::Stamp;
use once_cell::sync::OnceCell;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::Duration;
use tracing::{info, warn};
use uuid::Uuid;

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Name of the log file in the data folder of the app.
const LOG_FILE: &str = "audit_trail.jsonl";

/// A longer log is set aside: it is read whole at every start and held in memory.
const FULL: usize = 20 * 1024 * 1024;

/// How many bytes of its own end the session remembers. A line ends with its
/// `entry_hash`, so this tells one log from another.
const TAIL: usize = 128;

/// Texts for the failures that have no system error to show. The first two are
/// for the logs only, the window has its own.
const MISSING_TEXT: &str = "the log file is missing";

const CHANGED_TEXT: &str = "the log file was changed while the app was running";

const NOT_READ_TEXT: &str = "the file appeared after the app started, so it was not loaded";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub generated_at: Stamp,
    pub entry_count: usize,
    pub chain_valid: bool,
    pub head_hash: String,
    pub entries: Vec<AuditEntry>,
}

/// State of the log file, as the window reads it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AuditStatus {
    /// Full path of the log file; `None` without a data folder.
    pub path: Option<String>,
    pub problem: Option<AuditProblem>,
    /// Whether a file was there at start-up and was read. A log that this
    /// session started has not been checked by anything.
    pub checked: bool,
    /// First break of the chain, as a line number of the file.
    pub break_line: Option<usize>,
    /// Entries held in memory that are not in the file.
    pub unsaved: usize,
    /// Raised each time writing starts to fail, so that a recovery between two
    /// questions is still seen.
    pub outage: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuditProblem {
    /// The system gave no data folder: there is no file to write.
    NoFolder { error: String },
    /// The data folder cannot be created; the next entry tries again.
    Folder { folder: String, error: String },
    /// New entries do not reach the file.
    NotSaving { cause: WriteCause },
    /// The file could not be read at start-up: this session never writes to it.
    Unreadable { error: String },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WriteCause {
    /// The system refused; `error` is its own text.
    Io { error: String },
    /// The file is gone and the session does not start a new one.
    Missing,
    /// The file at the path is not as the session left it.
    Changed,
}

/// How the session may use the log file.
#[derive(Default, Clone, Copy, PartialEq)]
enum FileUse {
    /// Not there at start-up: the session creates it.
    ToCreate,
    /// Created by this session.
    Created,
    /// Read at start-up.
    Loaded,
    /// Not read by this session, so never written by it.
    #[default]
    Never,
}

/// Why a line did not reach the file.
enum WriteFail {
    /// The data folder cannot be created.
    Folder(PathBuf, io::Error),
    Missing,
    Changed,
    /// A file that this session has not read is where it wanted to create one.
    NotRead,
    Io(io::Error),
}
impl WriteFail {
    fn into_problem(self) -> AuditProblem {
        let cause = match self {
            Self::Folder(folder, e) => {
                return AuditProblem::Folder {
                    folder: folder.display().to_string(),
                    error: e.to_string(),
                }
            }
            Self::Missing => WriteCause::Missing,
            Self::Changed => WriteCause::Changed,
            Self::Io(e) => WriteCause::Io {
                error: e.to_string(),
            },
            Self::NotRead => {
                return AuditProblem::Unreadable {
                    error: NOT_READ_TEXT.to_string(),
                }
            }
        };
        AuditProblem::NotSaving { cause }
    }
}

pub struct AuditTrail {
    inner: RwLock<Inner>,
    /// Whoever writes holds this. It is taken before `inner`, never after it.
    file: Mutex<LogFile>,
    /// Wakes the thread that writes; without one `record` writes itself.
    wake: OnceCell<mpsc::SyncSender<()>>,
}
impl AuditTrail {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: RwLock::new(Inner::default()),
            file: Mutex::new(LogFile::default()),
            wake: OnceCell::new(),
        })
    }

    /// From now on a thread writes the file. `keys` gives the key for the seal of the end of
    /// the log, or `None` where there is none. Call once, after `open`.
    pub fn write_in_background(
        self: &Arc<Self>,
        key: impl FnOnce() -> Option<Key> + Send + 'static,
    ) {
        // One place is enough: a wake that waits covers everything up to its turn.
        let (wake, woken) = mpsc::sync_channel(1);
        let own = Arc::clone(self);
        let thread = std::thread::Builder::new().name("audit-log".into());
        let made = thread.spawn(move || {
            own.begin_seal(key());
            loop {
                match woken.recv_timeout(SEAL_PAUSE) {
                    Ok(()) => drop(own.flush()),
                    Err(mpsc::RecvTimeoutError::Timeout) => own.file.lock().seal_end(),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        match made {
            Ok(_) => drop(self.wake.set(wake)),
            Err(e) => warn!(error = %e, "the audit log is written without a thread of its own"),
        }
    }

    /// Checks the seal of the last session and begins the one of this session.
    fn begin_seal(&self, key: Option<Key>) {
        let mut file = self.file.lock();
        let found = file.begin_seal(key);
        drop(file);
        if let Some(problem) = found {
            warn!("{problem}");
            let hash = self.last_program_hash();
            self.record("system", "AUDIT_END_WARNING", problem, hash);
        }
    }

    fn last_program_hash(&self) -> String {
        let inner = self.inner.read();
        let last = inner.entries.last();
        last.map(|e| e.program_hash.clone()).unwrap_or_default()
    }

    /// The application closes: everything reaches the file before this returns.
    pub fn close(&self) {
        self.flush();
        self.file.lock().seal_end();
    }

    /// Takes the data folder, or why the system gave none, and reads the log
    /// of earlier sessions in it, so that the chain continues across restarts.
    /// Call once, before the first `record`.
    ///
    /// Returns how many entries were loaded and the state of the log:
    /// - `new`: there was no file; the session creates it with its first entry.
    /// - `ok`: the file was read and the chain holds.
    /// - `broken`: the file was read and the chain breaks at `break_line`. An
    ///   `AUDIT_CHAIN_WARNING` entry records it, with `program_hash`. The file
    ///   is not repaired: new entries are added behind what is there.
    /// - `not_read`: nothing was loaded. Either the file cannot be read, and
    ///   this session never writes to it, or there is no data folder, or it
    ///   cannot be created yet; the entries then wait in memory.
    /// - `set_aside`: the log was full. It lies next to the new one under another
    ///   name, and the first entry of the new one holds that name and its last hash.
    pub fn open(
        &self,
        data_dir: Result<PathBuf, String>,
        program_hash: impl Into<String>,
    ) -> (usize, &'static str) {
        self.open_up_to(FULL, data_dir, program_hash)
    }

    fn open_up_to(
        &self,
        full: usize,
        data_dir: Result<PathBuf, String>,
        program_hash: impl Into<String>,
    ) -> (usize, &'static str) {
        let program_hash = &program_hash.into();
        let dir = match data_dir {
            Ok(dir) => dir,
            Err(error) => {
                let problem = AuditProblem::NoFolder { error };
                self.inner.write().set_problem(Some(problem), 0);
                return (0, "not_read");
            }
        };
        let path = dir.join(LOG_FILE);
        // A folder that cannot be created is not read either: the error of that
        // read differs between systems. The first entry reports the folder.
        if std::fs::create_dir_all(&dir).is_err() {
            let mut file = self.file.lock();
            file.path = Some(path.clone());
            file.full = full;
            file.usage = FileUse::ToCreate;
            self.inner.write().path = Some(path);
            return (0, "not_read");
        }
        let read = std::fs::read(&path);
        let mut file = self.file.lock();
        let mut inner = self.inner.write();
        inner.path = Some(path.clone());
        file.path = Some(path.clone());
        file.full = full;
        let bytes = match read {
            Ok(bytes) => bytes,
            // Only a missing file is a first run. A link whose target is missing
            // is not: the log is kept elsewhere, for example on another disk.
            Err(e) if e.kind() == io::ErrorKind::NotFound && path.symlink_metadata().is_err() => {
                file.usage = FileUse::ToCreate;
                file.read_seal(&[]);
                return (0, "new");
            }
            Err(e) => {
                file.usage = FileUse::Never;
                let error = e.to_string();
                inner.set_problem(Some(AuditProblem::Unreadable { error }), 0);
                return (0, "not_read");
            }
        };

        let Parsed {
            entries,
            lines,
            unreadable,
        } = parse_lines(&bytes);
        // The position in the list is not the line: empty and unreadable lines
        // are not in the list.
        let misfit = first_break(&entries).and_then(|at| lines.get(at).copied());
        let break_line = unreadable.into_iter().chain(misfit).min();
        let count = entries.len();
        file.read_seal(&entries);
        file.usage = FileUse::Loaded;
        file.own_len = bytes.len() as u64;
        let tail_start = bytes.len().saturating_sub(TAIL);
        file.tail = bytes.get(tail_start..).unwrap_or_default().to_vec();
        inner.checked = true;
        inner.persisted = count;
        inner.entries = entries;
        inner.break_line = break_line;
        if inner.set_aside(&mut file, program_hash) {
            drop(inner);
            drop(file);
            self.flush();
            return (0, "set_aside");
        }
        drop(inner);
        drop(file);

        let state = if break_line.is_some() { "broken" } else { "ok" };
        if count > 0 {
            info!(count, state, "audit trail restored from disk");
        }
        if let Some(line) = break_line {
            warn!(path = %path.display(), line, "audit log hash chain breaks");
            // The place only: the check cannot tell what caused the break.
            self.record(
                "system",
                "AUDIT_CHAIN_WARNING",
                format!("audit log hash chain breaks at line {line}"),
                program_hash,
            );
        }
        (count, state)
    }

    /// Adds an entry to the chain. The file gets it at once from the thread that writes, or
    /// here when there is none.
    pub fn record(
        &self,
        actor: impl Into<String>,
        action: impl Into<String>,
        detail: impl Into<String>,
        program_hash: impl Into<String>,
    ) -> AuditEntry {
        let entry = self.inner.write().push(
            actor.into(),
            action.into(),
            detail.into(),
            program_hash.into(),
        );
        info!(
            sequence = entry.sequence,
            action = %entry.action,
            hash = %entry.entry_hash,
            "audit"
        );
        match self.wake.get() {
            // A full channel means that a wake waits already.
            Some(wake) => drop(wake.try_send(())),
            None => drop(self.flush()),
        }
        entry
    }

    /// Writes the waiting entries in order and stops at the first failure; the
    /// next record tries again, nothing retries by itself. Returns whether the
    /// problem changed. The disk is waited for without `inner`, so others go on.
    fn flush(&self) -> bool {
        let mut file = self.file.lock();
        if file.path.is_none() || file.usage == FileUse::Never {
            return false;
        }
        let mut written = 0;
        let mut problem = loop {
            let inner = self.inner.read();
            let next = inner.entries.get(inner.persisted).cloned();
            drop(inner);
            let Some(entry) = next else {
                break None;
            };
            if let Err(fail) = file.append(&entry) {
                break Some(fail.into_problem());
            }
            self.inner.write().persisted += 1;
            written += 1;
        };
        if let Err(fail) = file.sync() {
            problem = problem.or(Some(fail.into_problem()));
        }
        let fine = problem.is_none();
        let mut inner = self.inner.write();
        let changed = inner.set_problem(problem, written);
        // Not while an entry waits: it belongs to the chain of the old file.
        let whole = inner.persisted == inner.entries.len();
        let hash = inner.entries.last().map(|e| e.program_hash.clone());
        if fine && whole && inner.set_aside(&mut file, &hash.unwrap_or_default()) {
            drop(inner);
            drop(file);
            // The first entry of the new file.
            self.flush();
        }
        changed
    }

    #[cfg(test)]
    pub fn entries(&self) -> Vec<AuditEntry> {
        self.recent(usize::MAX)
    }

    /// The last `limit` entries, the oldest of them first.
    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        let inner = self.inner.read();
        let from = inner.entries.len().saturating_sub(limit);
        inner.entries.get(from..).unwrap_or_default().to_vec()
    }

    /// Copies the small state only: the window asks every second, so this neither
    /// clones entries nor computes hashes nor touches the file.
    pub fn status(&self) -> AuditStatus {
        let inner = self.inner.read();
        AuditStatus {
            path: inner
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            problem: inner.problem.clone(),
            checked: inner.checked,
            break_line: inner.break_line,
            unsaved: inner.entries.len().saturating_sub(inner.persisted),
            outage: inner.outage,
        }
    }

    /// The answer of `Inner::passes_check`. Logs nothing: the window and the
    /// export ask often, and a break is logged once, by `open`.
    pub fn verify_chain(&self) -> bool {
        self.inner.read().passes_check()
    }

    pub fn report(&self) -> AuditReport {
        // One lock, so that the count, the result and the head are of one state.
        let inner = self.inner.read();
        let entries = inner.entries.clone();
        let chain_valid = inner.passes_check();
        drop(inner);
        let head_hash = entries
            .last()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| GENESIS_HASH.to_string());
        AuditReport {
            generated_at: Stamp::now(),
            entry_count: entries.len(),
            chain_valid,
            head_hash,
            entries,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;
