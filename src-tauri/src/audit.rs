//! =============================================================================
//! Audit trail: operator and system actions in a hash chain.
//!
//! The entries are linked by SHA-256 without a key: each hash covers the hash
//! of the entry before it, the time, actor, action, detail, program hash and
//! sequence number. The log file is checked when the app starts. The check
//! finds a changed field that the hash covers, and an entry removed, inserted
//! or moved before the end of the file. It does not find a rewritten file or an
//! end that was cut off, nor a change to the `id`, an added field or a `|`
//! moved between neighbouring fields.
//! =============================================================================

// The log file is data from outside and release builds abort on a panic.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod chain;
mod log_file;

use chain::*;
use log_file::*;

use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::{info, warn};
use uuid::Uuid;

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Name of the log file in the data folder of the app.
const LOG_FILE: &str = "audit_trail.jsonl";

/// A longer log is set aside at the next start: it is read whole at every start and held in memory.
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
pub struct AuditEntry {
    pub id: String,
    pub sequence: u64,
    pub timestamp: DateTime<Utc>,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub program_hash: String,
    pub prev_hash: String,
    pub entry_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub generated_at: DateTime<Utc>,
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
}
impl AuditTrail {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: RwLock::new(Inner::default()),
        })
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
            let mut inner = self.inner.write();
            inner.path = Some(path);
            inner.usage = FileUse::ToCreate;
            return (0, "not_read");
        }
        let read = std::fs::read(&path);
        let mut inner = self.inner.write();
        inner.path = Some(path.clone());
        let bytes = match read {
            Ok(bytes) => bytes,
            // Only a missing file is a first run. A link whose target is missing
            // is not: the log is kept elsewhere, for example on another disk.
            Err(e) if e.kind() == io::ErrorKind::NotFound && path.symlink_metadata().is_err() => {
                inner.usage = FileUse::ToCreate;
                return (0, "new");
            }
            Err(e) => {
                inner.usage = FileUse::Never;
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
        if bytes.len() > full {
            let name = format!(
                "audit_trail-{}.jsonl",
                Utc::now().format("%Y%m%d-%H%M%S%3f")
            );
            // A log that cannot be renamed is used on, as long as it is.
            if std::fs::rename(&path, dir.join(&name)).is_ok() {
                inner.usage = FileUse::ToCreate;
                drop(inner);
                let head = entries.last().map_or(GENESIS_HASH, |e| &e.entry_hash);
                let state = match break_line {
                    Some(line) => format!("chain breaks at line {line}"),
                    None => "chain ok".into(),
                };
                self.record(
                    "system",
                    "AUDIT_LOG_SET_ASIDE",
                    format!("file={name} entries={count} head={head} {state}"),
                    program_hash,
                );
                return (0, "set_aside");
            }
        }
        inner.usage = FileUse::Loaded;
        inner.own_len = bytes.len() as u64;
        let tail_start = bytes.len().saturating_sub(TAIL);
        inner.tail = bytes.get(tail_start..).unwrap_or_default().to_vec();
        inner.persisted = count;
        inner.entries = entries;
        inner.break_line = break_line;
        drop(inner);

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

    /// Adds an entry to the chain and appends it to the log file.
    pub fn record(
        &self,
        actor: impl Into<String>,
        action: impl Into<String>,
        detail: impl Into<String>,
        program_hash: impl Into<String>,
    ) -> AuditEntry {
        let actor = actor.into();
        let action = action.into();
        let detail = detail.into();
        let program_hash = program_hash.into();
        let timestamp = Utc::now();

        let mut inner = self.inner.write();
        let sequence = inner.entries.len() as u64 + 1;
        let prev_hash = inner
            .entries
            .last()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| GENESIS_HASH.to_string());

        let entry_hash = compute_hash(
            &prev_hash,
            &timestamp,
            &actor,
            &action,
            &detail,
            &program_hash,
            sequence,
        );

        let entry = AuditEntry {
            id: Uuid::new_v4().to_string(),
            sequence,
            timestamp,
            actor: actor.clone(),
            action: action.clone(),
            detail: detail.clone(),
            program_hash,
            prev_hash,
            entry_hash,
        };

        info!(
            sequence = entry.sequence,
            action = %entry.action,
            hash = %entry.entry_hash,
            "audit"
        );

        // Written under the same lock: the order in the file is the chain order.
        inner.entries.push(entry.clone());
        inner.flush();
        entry
    }

    pub fn entries(&self) -> Vec<AuditEntry> {
        self.inner.read().entries.clone()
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
            checked: inner.usage == FileUse::Loaded,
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
            generated_at: Utc::now(),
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
