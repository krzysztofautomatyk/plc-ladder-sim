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

#[derive(Default)]
struct Inner {
    entries: Vec<AuditEntry>,
    path: Option<PathBuf>,
    /// How many entries, from the first one, are in the file.
    persisted: usize,
    usage: FileUse,
    /// The length the session left the file with, and its last bytes.
    own_len: u64,
    tail: Vec<u8>,
    problem: Option<AuditProblem>,
    break_line: Option<usize>,
    outage: u32,
    /// Test only: how many bytes of a line go out before the disk is full.
    #[cfg(test)]
    fail_after: Option<usize>,
    /// Test only: the piece of a failed write stays in the file.
    #[cfg(test)]
    skip_cut_back: bool,
    /// Test only: bytes another program adds just before the next write.
    #[cfg(test)]
    foreign: Option<Vec<u8>>,
}

impl Inner {
    /// Appends the waiting entries in order and stops at the first failure; the
    /// next record tries again, nothing retries in the background. Returns
    /// whether the problem changed.
    fn flush(&mut self) -> bool {
        let Some(path) = self.path.clone() else {
            return false;
        };
        if self.usage == FileUse::Never {
            return false;
        }
        let mut written = 0;
        while let Some(entry) = self.entries.get(self.persisted) {
            let result = serde_json::to_string(entry)
                .map_err(|e| WriteFail::Io(e.into()))
                .and_then(|json| self.append(&path, &json));
            if let Err(fail) = result {
                return self.set_problem(Some(fail.into_problem()), written);
            }
            self.persisted += 1;
            written += 1;
        }
        self.set_problem(None, written)
    }

    /// Writes one line, but only to the file as the session left it.
    fn append(&mut self, path: &Path, json: &str) -> Result<(), WriteFail> {
        let mut file = self.open_for_append(path)?;
        let mut line = Vec::with_capacity(json.len() + 2);
        // A loaded file may end without a newline: never join two entries.
        if self.tail.last().is_some_and(|byte| *byte != b'\n') {
            line.push(b'\n');
        }
        line.extend_from_slice(json.as_bytes());
        line.push(b'\n');

        if piece_after_own_end(&mut file, self.own_len, &self.tail, &line)? > 0 {
            cut_back(path, self.own_len, &self.tail, &line)?;
        }
        #[cfg(test)]
        if let Some(foreign) = self.foreign.take() {
            file.write_all(&foreign).map_err(WriteFail::Io)?;
        }
        if let Err(error) = self.write_line(&mut file, &line) {
            #[cfg(test)]
            if self.skip_cut_back {
                return Err(WriteFail::Io(error));
            }
            // A second copy may have written since the check above, so
            // `cut_back` looks again. When it cannot, the next attempt does.
            return Err(match cut_back(path, self.own_len, &self.tail, &line) {
                Err(WriteFail::Changed) => WriteFail::Changed,
                _ => WriteFail::Io(error),
            });
        }

        self.own_len += line.len() as u64;
        self.tail.extend_from_slice(&line);
        let excess = self.tail.len().saturating_sub(TAIL);
        self.tail.drain(..excess);
        Ok(())
    }

    /// Opens the log for appending, and is the one place that can create it:
    /// when it was not there at start-up and nothing has been written to it. A
    /// file that vanished is not started anew, in the middle of the chain. The
    /// data folder is created here too, so that a later entry can still do it.
    fn open_for_append(&mut self, path: &Path) -> Result<File, WriteFail> {
        let mut options = OpenOptions::new();
        options.read(true).append(true);
        if self.usage == FileUse::ToCreate {
            // Told apart from the file by the step that failed: both steps can
            // answer `AlreadyExists`.
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)
                    .map_err(|e| WriteFail::Folder(folder.to_path_buf(), e))?;
            }
        } else {
            match options.open(path) {
                Ok(file) => return Ok(file),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if self.usage != FileUse::Created || self.persisted > 0 {
                        return Err(WriteFail::Missing);
                    }
                }
                Err(e) => return Err(WriteFail::Io(e)),
            }
        }
        // One step: a check for the file before creating it would race.
        match options.create_new(true).open(path) {
            Ok(file) => {
                self.usage = FileUse::Created;
                Ok(file)
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                self.usage = FileUse::Never;
                Err(WriteFail::NotRead)
            }
            Err(e) => Err(WriteFail::Io(e)),
        }
    }

    fn write_line(&mut self, file: &mut File, line: &[u8]) -> io::Result<()> {
        #[cfg(test)]
        if let Some(bytes) = self.fail_after {
            file.write_all(line.get(..bytes).unwrap_or(line))?;
            return Err(io::ErrorKind::StorageFull.into());
        }
        file.write_all(line)
    }

    /// Whether the entries in memory fit each other and the file they came from
    /// was read and unbroken. A failed write alone does not change the answer.
    fn passes_check(&self) -> bool {
        self.break_line.is_none()
            && !matches!(self.problem, Some(AuditProblem::Unreadable { .. }))
            && first_break(&self.entries).is_none()
    }

    /// The one place that changes the problem. A change is logged, a repeat is
    /// not, at any level: the log buffer keeps `debug` too.
    fn set_problem(&mut self, next: Option<AuditProblem>, written: usize) -> bool {
        if self.problem == next {
            return false;
        }
        let path = self
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        // The folder and the file are one kind of failure: writing. Its path is
        // the one the window shows, so the folder for a folder.
        let writing_fails = matches!(
            next,
            Some(AuditProblem::Folder { .. } | AuditProblem::NotSaving { .. })
        );
        if writing_fails && self.problem.is_none() {
            self.outage = self.outage.saturating_add(1);
        }
        match &next {
            Some(AuditProblem::NoFolder { error }) => {
                warn!(error = %error, "audit log has no data folder")
            }
            Some(AuditProblem::Folder { folder, error }) => {
                warn!(path = %folder, error = %error, "audit log not saved")
            }
            Some(AuditProblem::NotSaving { cause }) => {
                let error = match cause {
                    WriteCause::Io { error } => error,
                    WriteCause::Missing => MISSING_TEXT,
                    WriteCause::Changed => CHANGED_TEXT,
                };
                warn!(path = %path, error = %error, "audit log not saved");
            }
            Some(AuditProblem::Unreadable { error }) => warn!(
                path = %path,
                error = %error,
                "audit log cannot be read, this session is not written to it"
            ),
            None => info!(path = %path, entries = written, "audit log saved again"),
        }
        self.problem = next;
        true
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
    pub fn open(
        &self,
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

/// Position of the first entry that does not follow the one before it: another
/// `prev_hash`, a hash that is not of its fields or a number that is not its
/// position. A chain that starts anew in the middle is such a break.
fn first_break(entries: &[AuditEntry]) -> Option<usize> {
    let mut expected_prev = GENESIS_HASH;
    entries.iter().zip(1u64..).position(|(e, sequence)| {
        let fits = e.prev_hash == expected_prev
            && e.entry_hash
                == compute_hash(
                    &e.prev_hash,
                    &e.timestamp,
                    &e.actor,
                    &e.action,
                    &e.detail,
                    &e.program_hash,
                    e.sequence,
                )
            && e.sequence == sequence;
        expected_prev = &e.entry_hash;
        !fits
    })
}

/// What a log file holds. Lines are numbered from 1, empty ones too, as a text
/// editor shows them.
struct Parsed {
    entries: Vec<AuditEntry>,
    /// The line of each entry.
    lines: Vec<usize>,
    /// The first line with content that is not an entry.
    unreadable: Option<usize>,
}

/// Reads the entries that can be read. Nothing is logged per line: a binary
/// file would fill the whole log buffer.
fn parse_lines(bytes: &[u8]) -> Parsed {
    let mut parsed = Parsed {
        entries: Vec::new(),
        lines: Vec::new(),
        unreadable: None,
    };
    for (number, line) in (1..).zip(bytes.split(|byte| *byte == b'\n')) {
        let line = line.trim_ascii();
        if line.is_empty() {
            continue;
        }
        match std::str::from_utf8(line)
            .ok()
            .and_then(|text| serde_json::from_str::<AuditEntry>(text).ok())
        {
            Some(entry) => {
                parsed.entries.push(entry);
                parsed.lines.push(number);
            }
            None => {
                parsed.unreadable.get_or_insert(number);
            }
        }
    }
    parsed
}

/// What lies behind the session's own end: nothing, or a piece of `line`, as a
/// failed write leaves it. Returns the length of that piece. Anything else
/// means the file is not the one the session left.
fn piece_after_own_end(
    file: &mut File,
    own_len: u64,
    tail: &[u8],
    line: &[u8],
) -> Result<usize, WriteFail> {
    if file.metadata().map_err(WriteFail::Io)?.len() < own_len {
        return Err(WriteFail::Changed);
    }
    let mut end = Vec::new();
    // One byte more than the longest piece, so that a longer file shows.
    let longest = (tail.len() + line.len() + 1) as u64;
    file.seek(SeekFrom::Start(own_len.saturating_sub(tail.len() as u64)))
        .and_then(|_| (&mut *file).take(longest).read_to_end(&mut end))
        .map_err(WriteFail::Io)?;
    match end.strip_prefix(tail) {
        Some(piece) if line.starts_with(piece) => Ok(piece.len()),
        _ => Err(WriteFail::Changed),
    }
}

/// The only thing that shortens the log. It removes a piece of the line being
/// written, back to the length the session left, and looks at the bytes through
/// the handle it truncates, so that a file put at the same path in between is
/// not cut on the strength of a look at another one.
///
/// The handle is a separate one because on Windows an append handle has no
/// right to change the length, which tests on macOS and Linux do not show.
fn cut_back(path: &Path, own_len: u64, tail: &[u8], line: &[u8]) -> Result<(), WriteFail> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(WriteFail::Io)?;
    if piece_after_own_end(&mut file, own_len, tail, line)? > 0 {
        file.set_len(own_len).map_err(WriteFail::Io)?;
    }
    Ok(())
}

fn compute_hash(
    prev_hash: &str,
    timestamp: &DateTime<Utc>,
    actor: &str,
    action: &str,
    detail: &str,
    program_hash: &str,
    sequence: u64,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(timestamp.to_rfc3339().as_bytes());
    hasher.update(b"|");
    hasher.update(actor.as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(detail.as_bytes());
    hasher.update(b"|");
    hasher.update(program_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(sequence.to_string().as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn chain_valid_after_records() {
        let trail = AuditTrail::new();
        trail.record("user", "START", "sim", "abc");
        trail.record("user", "STOP", "sim", "abc");
        assert!(trail.verify_chain());
        assert_eq!(trail.entries().len(), 2);
    }

    /// A folder of its own for one test, removed even when the test fails.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("plc_audit_test_{}", Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn log(&self) -> PathBuf {
            self.0.join(LOG_FILE)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Every test below opens the log the same way, as a start of the app does.
    fn open_log(path: &Path) -> (Arc<AuditTrail>, usize, bool) {
        let (trail, count, state) = open_state(path);
        (trail, count, matches!(state, "new" | "ok"))
    }

    /// The same, with the word `open` gives for the state of the log.
    fn open_state(path: &Path) -> (Arc<AuditTrail>, usize, &'static str) {
        let trail = AuditTrail::new();
        let (count, state) = trail.open(Ok(path.parent().unwrap().to_path_buf()), "hash");
        (trail, count, state)
    }

    /// Puts a directory where the log is: writing to it fails on every system.
    fn block(path: &Path) {
        std::fs::rename(path, path.with_extension("aside")).unwrap();
        std::fs::create_dir(path).unwrap();
    }

    fn unblock(path: &Path) {
        std::fs::remove_dir(path).unwrap();
        std::fs::rename(path.with_extension("aside"), path).unwrap();
    }

    fn actions_on_disk(path: &Path) -> Vec<String> {
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| {
                serde_json::from_str::<AuditEntry>(line)
                    .map_or_else(|_| format!("UNREADABLE {line}"), |entry| entry.action)
            })
            .collect()
    }

    fn note(trail: &AuditTrail, action: &str) -> AuditEntry {
        trail.record("operator", action, "detail", "hash")
    }

    #[test]
    fn failed_write_keeps_the_entry_and_is_reported() {
        let dir = TempDir::new();
        let path = dir.log();
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");

        block(&path);
        let second = note(&trail, "SECOND");

        assert_eq!(second.sequence, 2);
        assert_eq!(trail.entries().len(), 2);
        let status = trail.status();
        assert!(
            matches!(
                &status.problem,
                Some(AuditProblem::NotSaving { cause: WriteCause::Io { error } }) if !error.is_empty()
            ),
            "{status:?}"
        );
        assert_eq!(status.unsaved, 1);
        assert_eq!(status.path.as_deref(), path.to_str());
    }

    #[test]
    fn waiting_entries_are_written_in_order_after_recovery() {
        let dir = TempDir::new();
        let path = dir.log();
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");
        block(&path);
        note(&trail, "SECOND");

        unblock(&path);
        note(&trail, "THIRD");

        assert_eq!(actions_on_disk(&path), ["FIRST", "SECOND", "THIRD"]);
        let status = trail.status();
        assert_eq!(status.problem, None);
        assert_eq!(status.unsaved, 0);
        let (_, count, intact) = open_log(&path);
        assert_eq!((count, intact), (3, true));
    }

    #[test]
    fn repeated_failure_is_one_transition() {
        let dir = TempDir::new();
        let path = dir.log();
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");

        block(&path);
        note(&trail, "SECOND");
        note(&trail, "THIRD");
        assert_eq!(trail.status().outage, 1);
        assert!(
            !trail.inner.write().flush(),
            "the same failure again is no transition"
        );

        unblock(&path);
        note(&trail, "FOURTH");
        assert_eq!(trail.status().problem, None);
        assert_eq!(trail.status().outage, 1);

        block(&path);
        note(&trail, "FIFTH");
        assert_eq!(trail.status().outage, 2);
    }

    #[test]
    fn status_has_the_shape_the_window_reads() {
        let dir = TempDir::new();
        let path = dir.log();
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");
        block(&path);
        note(&trail, "SECOND");

        let value = serde_json::to_value(trail.status()).unwrap();

        // The text of a system error differs between systems.
        let error = value["problem"]["cause"]["error"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(!error.is_empty(), "{value}");
        assert_eq!(
            value,
            serde_json::json!({
                "path": path.to_str(),
                "problem": { "type": "not_saving", "cause": { "type": "io", "error": error } },
                "checked": false,
                "break_line": null,
                "unsaved": 1,
                "outage": 1,
            })
        );
    }

    #[test]
    fn persisted_chain_continues_across_restart() {
        let dir = TempDir::new();
        let path = dir.log();

        // Session 1: two entries mirrored to disk.
        let (a, ..) = open_log(&path);
        a.record("operator", "START_SIMULATION", "cycle_ms=20", "hash1");
        a.record("operator", "STOP_SIMULATION", "scan_count=5", "hash1");

        // Session 2: fresh trail restores from disk and keeps chaining.
        let (b, count, intact) = open_log(&path);
        assert_eq!(count, 2, "both entries restored");
        assert!(intact, "restored chain must validate");

        // New record continues the same chain (prev_hash = restored head).
        let e3 = b.record("operator", "UPDATE_PROGRAM", "hash=hash2", "hash2");
        assert_eq!(e3.sequence, 3, "sequence continues across restart");
        assert!(b.verify_chain(), "chain still valid after continuation");
    }

    #[test]
    fn tampered_persisted_log_is_detected() {
        let dir = TempDir::new();
        let path = dir.log();

        let (a, ..) = open_log(&path);
        a.record("operator", "START_SIMULATION", "cycle_ms=20", "hash1");
        a.record("operator", "SET_DISCRETE", "I0=true", "hash1");

        // Tamper: rewrite the log with a modified detail field on the first entry.
        let original = std::fs::read_to_string(&path).unwrap();
        let tampered = original.replacen("cycle_ms=20", "cycle_ms=99", 1);
        assert_ne!(original, tampered, "tamper must actually change content");
        std::fs::write(&path, tampered).unwrap();

        let (_, count, intact) = open_log(&path);
        assert_eq!(count, 2);
        assert!(!intact, "tampered on-disk trail must fail integrity check");
    }

    #[test]
    fn missing_log_is_not_an_integrity_failure() {
        let dir = TempDir::new();
        let (_, count, intact) = open_log(&dir.log()); // no file there yet
        assert_eq!(count, 0);
        assert!(intact);
    }

    fn problem(trail: &AuditTrail) -> Option<AuditProblem> {
        trail.status().problem
    }

    fn not_saving(cause: WriteCause) -> Option<AuditProblem> {
        Some(AuditProblem::NotSaving { cause })
    }

    fn is_io_failure(trail: &AuditTrail) -> bool {
        matches!(
            problem(trail),
            Some(AuditProblem::NotSaving {
                cause: WriteCause::Io { .. }
            })
        )
    }

    fn is_unreadable(trail: &AuditTrail) -> bool {
        matches!(
            problem(trail),
            Some(AuditProblem::Unreadable { error }) if !error.is_empty()
        )
    }

    /// A line as a second copy of the app would write it.
    fn foreign_line() -> Vec<u8> {
        let entry = note(&AuditTrail::new(), "FOREIGN");
        let mut line = serde_json::to_vec(&entry).unwrap();
        line.push(b'\n');
        line
    }

    fn read(path: &Path) -> Vec<u8> {
        std::fs::read(path).unwrap()
    }

    #[test]
    fn first_run_creates_the_file_without_a_problem() {
        let dir = TempDir::new();
        let path = dir.log();

        let (trail, count, intact) = open_log(&path);
        assert_eq!((count, intact), (0, true));
        assert_eq!(problem(&trail), None);
        assert!(!path.exists());

        note(&trail, "FIRST");

        assert_eq!(actions_on_disk(&path), ["FIRST"]);
        assert_eq!(problem(&trail), None);
    }

    #[test]
    fn half_written_line_is_cut_back() {
        let dir = TempDir::new();
        let path = dir.log();
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");
        let before = read(&path);

        trail.inner.write().fail_after = Some(7);
        note(&trail, "SECOND");

        assert_eq!(read(&path), before);
        assert!(is_io_failure(&trail), "{:?}", trail.status());
        assert_eq!(trail.status().unsaved, 1);

        trail.inner.write().fail_after = None;
        note(&trail, "THIRD");

        assert_eq!(actions_on_disk(&path), ["FIRST", "SECOND", "THIRD"]);
        assert_eq!(problem(&trail), None);
        let (_, count, intact) = open_log(&path);
        assert_eq!((count, intact), (3, true));
    }

    #[test]
    fn piece_that_could_not_be_cut_is_removed_on_the_next_try() {
        // A few bytes of the line, and the whole line before the error.
        for bytes in [7, usize::MAX] {
            let dir = TempDir::new();
            let path = dir.log();
            let (trail, ..) = open_log(&path);
            note(&trail, "FIRST");
            let before = read(&path);

            {
                let mut inner = trail.inner.write();
                inner.fail_after = Some(bytes);
                inner.skip_cut_back = true;
            }
            note(&trail, "SECOND");

            let left = read(&path);
            assert!(left.len() > before.len() && left.starts_with(&before));

            {
                let mut inner = trail.inner.write();
                inner.fail_after = None;
                inner.skip_cut_back = false;
            }
            note(&trail, "THIRD");

            assert_eq!(actions_on_disk(&path), ["FIRST", "SECOND", "THIRD"]);
            assert_eq!(problem(&trail), None);
            let (_, count, intact) = open_log(&path);
            assert_eq!((count, intact), (3, true), "bytes={bytes}");
        }
    }

    #[test]
    fn foreign_line_between_check_and_failed_write_survives() {
        // The failed write leaves a few bytes of its own, or none at all.
        for bytes in [7, 0] {
            let dir = TempDir::new();
            let path = dir.log();
            let (trail, ..) = open_log(&path);
            note(&trail, "FIRST");
            let original = read(&path);
            let foreign = foreign_line();

            {
                let mut inner = trail.inner.write();
                inner.foreign = Some(foreign.clone());
                inner.fail_after = Some(bytes);
            }
            note(&trail, "SECOND");

            let left = read(&path);
            let theirs = [original.as_slice(), &foreign].concat();
            assert!(left.starts_with(&theirs), "bytes={bytes}");
            assert_eq!(left.len(), theirs.len() + bytes);
            assert_eq!(problem(&trail), not_saving(WriteCause::Changed));
            assert_eq!(trail.status().unsaved, 1);

            trail.inner.write().fail_after = None;
            note(&trail, "THIRD");

            assert_eq!(read(&path), left);
            assert_eq!(problem(&trail), not_saving(WriteCause::Changed));
            assert_eq!(trail.status().unsaved, 2);

            std::fs::write(&path, &original).unwrap();
            note(&trail, "FOURTH");

            assert_eq!(
                actions_on_disk(&path),
                ["FIRST", "SECOND", "THIRD", "FOURTH"]
            );
            assert_eq!(problem(&trail), None);
            let (_, count, intact) = open_log(&path);
            assert_eq!((count, intact), (4, true));
        }
    }

    #[test]
    fn last_line_without_newline_is_not_joined_with_the_next_entry() {
        let dir = TempDir::new();
        let path = dir.log();
        let (first, ..) = open_log(&path);
        note(&first, "FIRST");
        note(&first, "SECOND");
        let mut content = read(&path);
        assert_eq!(content.pop(), Some(b'\n'));
        std::fs::write(&path, content).unwrap();

        let (second, count, intact) = open_log(&path);
        assert_eq!((count, intact), (2, true));
        note(&second, "THIRD");

        assert_eq!(problem(&second), None);
        assert_eq!(actions_on_disk(&path), ["FIRST", "SECOND", "THIRD"]);
        let (_, count, intact) = open_log(&path);
        assert_eq!((count, intact), (3, true));
    }

    #[test]
    fn vanished_file_is_not_created_again() {
        let dir = TempDir::new();
        let path = dir.log();
        let aside = path.with_extension("aside");
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");

        std::fs::rename(&path, &aside).unwrap();
        note(&trail, "SECOND");

        assert!(!path.exists());
        assert_eq!(problem(&trail), not_saving(WriteCause::Missing));
        assert_eq!(trail.status().unsaved, 1);
        note(&trail, "THIRD");
        assert!(!path.exists());

        std::fs::rename(&aside, &path).unwrap();
        note(&trail, "FOURTH");

        assert_eq!(
            actions_on_disk(&path),
            ["FIRST", "SECOND", "THIRD", "FOURTH"]
        );
        assert_eq!(problem(&trail), None);
        let (_, count, intact) = open_log(&path);
        assert_eq!((count, intact), (4, true));

        // A file the session created but never wrote to holds nothing to lose.
        let other = TempDir::new();
        let path = other.log();
        let (trail, ..) = open_log(&path);
        trail.inner.write().fail_after = Some(0);
        note(&trail, "FIRST");
        std::fs::remove_file(&path).unwrap();
        trail.inner.write().fail_after = None;
        note(&trail, "SECOND");

        assert_eq!(actions_on_disk(&path), ["FIRST", "SECOND"]);
        assert_eq!(problem(&trail), None);
    }

    #[test]
    fn changed_file_is_left_alone() {
        let dir = TempDir::new();
        let path = dir.log();
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");
        let older = read(&path);
        note(&trail, "SECOND");
        let original = read(&path);

        let mut same_length = original.clone();
        let near_end = same_length.len() - 4;
        same_length[near_end] ^= 1;
        let longer = [original.as_slice(), &foreign_line()].concat();
        let crlf = String::from_utf8(original.clone())
            .unwrap()
            .replace('\n', "\r\n")
            .into_bytes();

        for (label, content) in [
            ("empty", Vec::new()),
            ("an older, shorter copy", older),
            ("another one of the same length", same_length),
            ("a longer one with a foreign line", longer),
            ("the same one saved with CRLF", crlf),
        ] {
            std::fs::write(&path, &content).unwrap();
            note(&trail, "WAITING");

            assert_eq!(read(&path), content, "{label}");
            assert_eq!(problem(&trail), not_saving(WriteCause::Changed), "{label}");
        }

        std::fs::write(&path, &original).unwrap();
        note(&trail, "BACK");

        let written = actions_on_disk(&path);
        assert_eq!(written.len(), 8);
        assert_eq!(written.first().map(String::as_str), Some("FIRST"));
        assert_eq!(written.last().map(String::as_str), Some("BACK"));
        assert_eq!(problem(&trail), None);
        assert_eq!(trail.status().unsaved, 0);
        let (_, count, intact) = open_log(&path);
        assert_eq!((count, intact), (8, true));
    }

    #[test]
    fn second_copy_does_not_fork_the_chain() {
        let dir = TempDir::new();
        let path = dir.log();
        let (first, ..) = open_log(&path);
        note(&first, "A1");
        let (second, ..) = open_log(&path);
        note(&second, "B1");

        note(&first, "A2");

        assert_eq!(problem(&first), not_saving(WriteCause::Changed));
        assert_eq!(actions_on_disk(&path), ["A1", "B1"]);
        let (_, count, intact) = open_log(&path);
        assert_eq!((count, intact), (2, true));

        // Both started before there was a file: the later one has not read it.
        let other = TempDir::new();
        let path = other.log();
        let (first, ..) = open_log(&path);
        let (second, ..) = open_log(&path);
        note(&first, "A1");
        note(&second, "B1");
        note(&second, "B2");

        assert!(is_unreadable(&second), "{:?}", second.status());
        assert_eq!(second.status().unsaved, 2);
        assert_eq!(actions_on_disk(&path), ["A1"]);
    }

    #[test]
    fn unreadable_file_is_never_written() {
        let dir = TempDir::new();
        let path = dir.log();
        std::fs::create_dir(&path).unwrap();

        let (trail, count, intact) = open_log(&path);
        assert_eq!((count, intact), (0, false));
        assert!(is_unreadable(&trail), "{:?}", trail.status());
        note(&trail, "FIRST");
        assert_eq!(trail.entries().len(), 1);
        assert_eq!(trail.status().unsaved, 1);

        std::fs::remove_dir(&path).unwrap();
        let content = foreign_line();
        std::fs::write(&path, &content).unwrap();
        note(&trail, "SECOND");

        assert_eq!(read(&path), content);
        assert!(is_unreadable(&trail), "{:?}", trail.status());
        assert_eq!(trail.status().unsaved, 2);
        assert_eq!(trail.status().outage, 0);
    }

    #[test]
    fn each_new_failure_is_reported_once() {
        let dir = TempDir::new();
        let path = dir.log();
        let aside = path.with_extension("aside");
        let (trail, ..) = open_log(&path);
        note(&trail, "FIRST");
        let again = || trail.inner.write().flush();

        trail.inner.write().fail_after = Some(0);
        note(&trail, "SECOND");
        assert!(is_io_failure(&trail), "{:?}", trail.status());
        assert!(!again(), "the same error again");
        assert_eq!(trail.status().outage, 1);

        std::fs::rename(&path, &aside).unwrap();
        assert!(again(), "another cause");
        assert_eq!(problem(&trail), not_saving(WriteCause::Missing));
        assert!(!again());
        assert_eq!(trail.status().outage, 1);

        std::fs::rename(&aside, &path).unwrap();
        trail.inner.write().fail_after = None;
        assert!(again(), "writing is back");
        assert_eq!(problem(&trail), None);
        assert_eq!(trail.status().outage, 1);

        std::fs::rename(&path, &aside).unwrap();
        note(&trail, "THIRD");
        assert_eq!(problem(&trail), not_saving(WriteCause::Missing));
        assert_eq!(trail.status().outage, 2);
    }

    /// A data folder that cannot be created: a plain file stands in its place.
    fn blocked_folder() -> (TempDir, PathBuf, Arc<AuditTrail>) {
        let dir = TempDir::new();
        let data = dir.0.join("data");
        std::fs::write(&data, b"in the way").unwrap();
        let (trail, count, state) = open_state(&data.join(LOG_FILE));
        assert_eq!((count, state), (0, "not_read"));
        (dir, data, trail)
    }

    #[test]
    fn missing_data_folder_keeps_entries_in_memory() {
        let trail = AuditTrail::new();
        let opened = trail.open(Err("no home directory".to_string()), "hash");
        assert_eq!(opened, (0, "not_read"));

        note(&trail, "FIRST");
        note(&trail, "SECOND");

        assert_eq!(trail.entries().len(), 2);
        assert_eq!(
            serde_json::to_value(trail.status()).unwrap(),
            serde_json::json!({
                "path": null,
                "problem": { "type": "no_folder", "error": "no home directory" },
                "checked": false,
                "break_line": null,
                "unsaved": 2,
                "outage": 0,
            })
        );
    }

    #[test]
    fn blocked_data_folder_is_reported_and_recovers() {
        let (_dir, data, trail) = blocked_folder();
        let path = data.join(LOG_FILE);

        note(&trail, "FIRST");

        let value = serde_json::to_value(trail.status()).unwrap();
        // The text of a system error differs between systems.
        let error = value["problem"]["error"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(!error.is_empty(), "{value}");
        assert_eq!(
            value,
            serde_json::json!({
                "path": path.to_str(),
                "problem": { "type": "folder", "folder": data.to_str(), "error": error },
                "checked": false,
                "break_line": null,
                "unsaved": 1,
                "outage": 1,
            })
        );

        std::fs::remove_file(&data).unwrap();
        note(&trail, "SECOND");

        assert_eq!(actions_on_disk(&path), ["FIRST", "SECOND"]);
        assert_eq!(problem(&trail), None);
        assert_eq!(trail.status().unsaved, 0);
        let (again, count, intact) = open_log(&path);
        assert_eq!((count, intact), (2, true));
        assert_eq!(again.entries()[0].sequence, 1);
    }

    #[test]
    fn file_that_appears_in_a_created_folder_is_left_alone() {
        let (_dir, data, trail) = blocked_folder();
        let path = data.join(LOG_FILE);
        note(&trail, "FIRST");
        assert!(
            matches!(problem(&trail), Some(AuditProblem::Folder { .. })),
            "{:?}",
            trail.status()
        );

        std::fs::remove_file(&data).unwrap();
        std::fs::create_dir(&data).unwrap();
        let content = foreign_line();
        std::fs::write(&path, &content).unwrap();
        note(&trail, "SECOND");

        assert_eq!(read(&path), content);
        // Not the system's "File exists", which does not say why it is not read.
        let error = "the file appeared after the app started, so it was not loaded".to_string();
        assert_eq!(problem(&trail), Some(AuditProblem::Unreadable { error }));
        note(&trail, "THIRD");
        assert_eq!(read(&path), content);
        assert!(is_unreadable(&trail), "{:?}", trail.status());
        assert_eq!(trail.status().unsaved, 3);

        // The window says that nothing is written, so no file is started either.
        std::fs::remove_file(&path).unwrap();
        note(&trail, "FOURTH");
        assert!(!path.exists());
        assert_eq!(trail.status().unsaved, 4);
    }

    #[test]
    fn only_a_file_read_at_startup_counts_as_checked() {
        let dir = TempDir::new();
        let path = dir.log();
        let (first, ..) = open_log(&path);
        assert!(!first.status().checked);
        note(&first, "FIRST");
        assert!(!first.status().checked);

        let (second, ..) = open_log(&path);
        assert!(second.status().checked);

        // The history is gone, which the next start must not call checked.
        std::fs::remove_file(&path).unwrap();
        let (third, ..) = open_log(&path);
        note(&third, "THIRD");
        assert!(!third.status().checked);
        assert_eq!(problem(&third), None);

        std::fs::write(&path, "garbage\n").unwrap();
        let (broken, ..) = open_log(&path);
        assert!(broken.status().checked);
    }

    /// For example a log kept on a disk that is not connected.
    #[cfg(unix)]
    #[test]
    fn link_to_a_missing_file_is_not_a_first_run() {
        let dir = TempDir::new();
        let path = dir.log();
        let target = path.with_file_name("elsewhere.jsonl");
        std::os::unix::fs::symlink(&target, &path).unwrap();

        let (trail, count, state) = open_state(&path);
        note(&trail, "FIRST");

        assert_eq!((count, state), (0, "not_read"));
        let missing = io::Error::from_raw_os_error(2).to_string();
        assert_eq!(
            problem(&trail),
            Some(AuditProblem::Unreadable { error: missing })
        );
        assert!(!target.exists());
    }

    #[test]
    fn folder_and_write_failure_are_one_outage() {
        let (_dir, data, trail) = blocked_folder();
        note(&trail, "FIRST");
        assert!(
            matches!(problem(&trail), Some(AuditProblem::Folder { .. })),
            "{:?}",
            trail.status()
        );
        assert_eq!(trail.status().outage, 1);

        // The folder can be made now, the disk is full.
        std::fs::remove_file(&data).unwrap();
        trail.inner.write().fail_after = Some(0);
        note(&trail, "SECOND");

        assert!(is_io_failure(&trail), "{:?}", trail.status());
        assert_eq!(trail.status().outage, 1);
    }

    /// The lines of a log written by one session that started from nothing.
    fn session_lines(count: usize) -> Vec<String> {
        let dir = TempDir::new();
        let (trail, ..) = open_log(&dir.log());
        for step in 1..=count {
            note(&trail, &format!("STEP_{step}"));
        }
        let text = std::fs::read_to_string(dir.log()).unwrap();
        text.lines().map(String::from).collect()
    }

    fn file_of<S: AsRef<str>>(lines: &[S]) -> Vec<u8> {
        lines
            .iter()
            .flat_map(|line| [line.as_ref().as_bytes(), b"\n"].concat())
            .collect()
    }

    /// Starts the app on a log with this content.
    fn start_on(content: &[u8]) -> (TempDir, Arc<AuditTrail>, usize, &'static str) {
        let dir = TempDir::new();
        std::fs::write(dir.log(), content).unwrap();
        let (trail, count, state) = open_state(&dir.log());
        (dir, trail, count, state)
    }

    /// The details of the chain warnings in memory.
    fn warnings(trail: &AuditTrail) -> Vec<String> {
        trail
            .entries()
            .into_iter()
            .filter(|entry| entry.action == "AUDIT_CHAIN_WARNING")
            .map(|entry| entry.detail)
            .collect()
    }

    fn warning_at(line: usize) -> String {
        format!("audit log hash chain breaks at line {line}")
    }

    fn changed_actor(line: &str) -> String {
        line.replacen("\"operator\"", "\"intruder\"", 1)
    }

    #[test]
    fn break_is_the_first_line_that_does_not_fit() {
        let lines = session_lines(5);
        let [a, b, c, d, e] = [0, 1, 2, 3, 4].map(|i| lines[i].as_str());
        let changed_b = changed_actor(b);
        let changed_c = changed_actor(c);

        let cases: [(&str, Vec<&str>, Option<usize>); 7] = [
            ("untouched", vec![a, b, c, d, e], None),
            ("empty lines alone", vec![a, "", b, c, "", d, e], None),
            ("line 2 changed", vec![a, &changed_b, c, d, e], Some(2)),
            ("the first line removed", vec![b, c, d, e], Some(1)),
            ("a middle line removed", vec![a, b, d, e], Some(3)),
            ("two lines swapped", vec![a, b, d, c, e], Some(3)),
            (
                "empty lines before a changed one",
                vec![a, "", b, "", &changed_c, d, e],
                Some(5),
            ),
        ];

        for (label, content, expected) in cases {
            let (_dir, trail, _, state) = start_on(&file_of(&content));

            assert_eq!(trail.status().break_line, expected, "{label}");
            let word = if expected.is_some() { "broken" } else { "ok" };
            assert_eq!(state, word, "{label}");
            let recorded: Vec<String> = expected.into_iter().map(warning_at).collect();
            assert_eq!(warnings(&trail), recorded, "{label}");
        }
    }

    #[test]
    fn second_chain_in_one_file_breaks_where_it_starts() {
        // The second session did not read the file: it starts a chain anew.
        let lines = [session_lines(3), session_lines(2)].concat();

        let (_dir, trail, count, state) = start_on(&file_of(&lines));

        assert_eq!((count, state), (5, "broken"));
        assert_eq!(trail.status().break_line, Some(4));
        let entries = trail.entries();
        assert_eq!(entries[3].sequence, 1);
        assert_eq!(entries[3].prev_hash, GENESIS_HASH);
    }

    #[test]
    fn line_with_invalid_encoding_is_skipped_and_numbered() {
        let lines = session_lines(3);
        let mut content = file_of(&lines[..2]);
        content.extend_from_slice(b"\xff\xfe not text\n");
        content.extend_from_slice(&file_of(&lines[2..]));

        let (dir, trail, count, state) = start_on(&content);

        assert_eq!((count, state), (3, "broken"));
        assert_eq!(trail.status().break_line, Some(3));
        let actions: Vec<String> = trail.entries().into_iter().map(|e| e.action).collect();
        assert_eq!(
            actions,
            ["STEP_1", "STEP_2", "STEP_3", "AUDIT_CHAIN_WARNING"]
        );
        assert!(read(&dir.log()).starts_with(&content));
    }

    #[test]
    fn file_without_a_readable_line_warns_on_every_start() {
        for (content, line) in [(b"garbage\n".as_slice(), 1), (b"\ngarbage\n", 2)] {
            let (dir, trail, count, state) = start_on(content);
            assert_eq!((count, state), (0, "broken"));
            assert_eq!(trail.status().break_line, Some(line));
            assert_eq!(warnings(&trail), [warning_at(line)]);
            assert_eq!(trail.entries()[0].actor, "system");

            let (again, count, state) = open_state(&dir.log());
            assert_eq!((count, state), (1, "broken"));
            assert_eq!(again.status().break_line, Some(line));
            assert_eq!(warnings(&again), [warning_at(line), warning_at(line)]);
            assert!(read(&dir.log()).starts_with(content));
        }
    }

    #[test]
    fn broken_file_keeps_its_lines_and_gets_new_entries() {
        let lines = session_lines(3);
        let changed = file_of(&[&lines[0], &changed_actor(&lines[1]), &lines[2]]);
        // As after a power cut: a piece of a line and no newline.
        let mut torn = file_of(&lines[..2]);
        torn.extend_from_slice(&lines[2].as_bytes()[..40]);

        for (before, line, last_readable) in [(changed, 2, &lines[2]), (torn, 3, &lines[1])] {
            let (dir, trail, ..) = start_on(&before);
            note(&trail, "AFTER");
            note(&trail, "LATER");

            let after = read(&dir.log());
            assert!(after.starts_with(&before), "line {line}");
            let mut added = &after[before.len()..];
            if !before.ends_with(b"\n") {
                assert_eq!(added.first(), Some(&b'\n'), "line {line}");
                added = &added[1..];
            }
            let added: Vec<AuditEntry> = std::str::from_utf8(added)
                .unwrap()
                .lines()
                .map(|text| serde_json::from_str(text).unwrap())
                .collect();
            let actions: Vec<&str> = added.iter().map(|e| e.action.as_str()).collect();
            assert_eq!(actions, ["AUDIT_CHAIN_WARNING", "AFTER", "LATER"]);
            let last: AuditEntry = serde_json::from_str(last_readable).unwrap();
            assert_eq!(added[0].prev_hash, last.entry_hash, "line {line}");
            assert_eq!(trail.status().break_line, Some(line));
            assert_eq!(problem(&trail), None);

            let (again, ..) = open_state(&dir.log());
            assert_eq!(again.status().break_line, Some(line));
        }
    }

    /// What the check command and the report say.
    fn passes(trail: &AuditTrail) -> (bool, bool) {
        let report = trail.report();
        let entries = trail.entries();
        assert_eq!(report.entry_count, entries.len());
        if let Some(last) = entries.last() {
            assert_eq!(report.head_hash, last.entry_hash);
        }
        (trail.verify_chain(), report.chain_valid)
    }

    #[test]
    fn check_and_report_fail_for_a_broken_or_unreadable_file() {
        let dir = TempDir::new();
        let (trail, _, state) = open_state(&dir.log());
        assert_eq!(state, "new");
        assert_eq!(passes(&trail), (true, true), "first run");
        note(&trail, "FIRST");
        block(&dir.log());
        note(&trail, "SECOND");
        assert!(is_io_failure(&trail), "{:?}", trail.status());
        assert_eq!(passes(&trail), (true, true), "not saving");

        let trail = AuditTrail::new();
        trail.open(Err("no home directory".to_string()), "hash");
        note(&trail, "FIRST");
        assert_eq!(passes(&trail), (true, true), "no data folder");

        let lines = session_lines(2);
        let changed = file_of(&[&lines[0], &changed_actor(&lines[1])]);
        let (_dir, trail, ..) = start_on(&changed);
        assert_eq!(passes(&trail), (false, false), "a changed line");

        // Without the last line the readable entries fit each other.
        let trailing = [file_of(&lines), b"garbage\n".to_vec()].concat();
        let (_dir, trail, ..) = start_on(&trailing);
        note(&trail, "AFTER");
        assert_eq!(passes(&trail), (false, false), "an unreadable line");

        let dir = TempDir::new();
        std::fs::create_dir(dir.log()).unwrap();
        let (trail, _, state) = open_state(&dir.log());
        assert_eq!(state, "not_read");
        assert!(is_unreadable(&trail), "{:?}", trail.status());
        assert_eq!(passes(&trail), (false, false), "unreadable at start-up");

        // A file that appears later was not read either.
        let dir = TempDir::new();
        let (first, ..) = open_log(&dir.log());
        let (second, ..) = open_log(&dir.log());
        note(&first, "A1");
        note(&second, "B1");
        assert_eq!(passes(&second), (false, false), "unreadable later");
    }

    #[test]
    fn entries_of_earlier_versions_still_pass() {
        let first = format!(
            r#"{{"id":"11111111-1111-4111-8111-111111111111","sequence":1,"timestamp":"2026-07-20T10:00:00Z","actor":"system","action":"APPLICATION_START","detail":"boot","program_hash":"abc","prev_hash":"{GENESIS_HASH}","entry_hash":"cb22f902d080965c7aa277eefd1663ef38bcdf36243f3e8de5f55e46be58069e"}}"#
        );
        let second = r#"{"id":"22222222-2222-4222-8222-222222222222","sequence":2,"timestamp":"2026-07-20T10:00:01.250Z","actor":"operator","action":"START_SIMULATION","detail":"cycle_ms=20","program_hash":"abc","prev_hash":"cb22f902d080965c7aa277eefd1663ef38bcdf36243f3e8de5f55e46be58069e","entry_hash":"ac88f1434566a65854fb0989e257ea20bfcfbb71948a8f908bb63872f25d7c6c"}"#;

        let (_dir, trail, count, state) = start_on(&file_of(&[first.as_str(), second]));

        assert_eq!((count, state), (2, "ok"));
        assert_eq!(trail.status().break_line, None);
        assert!(trail.verify_chain());
    }

    #[test]
    fn chain_does_not_notice_what_the_docs_exclude() {
        let dir = TempDir::new();
        let (trail, ..) = open_log(&dir.log());
        trail.record("operator", "FIRST", "detail", "hash");
        trail.record("operator", "SECOND", "left|right", "hash");
        let original = read(&dir.log());
        let lines: Vec<serde_json::Value> = std::str::from_utf8(&original)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let edited = |change: &dyn Fn(&mut Vec<serde_json::Value>)| {
            let mut lines = lines.clone();
            change(&mut lines);
            file_of(&lines.iter().map(ToString::to_string).collect::<Vec<_>>())
        };

        let cases = [
            ("the last line removed", edited(&|l| l.truncate(1))),
            ("the file emptied", Vec::new()),
            ("another id", edited(&|l| l[0]["id"] = "other".into())),
            ("an added field", edited(&|l| l[0]["note"] = "added".into())),
            (
                "a | moved from the detail to the program hash",
                edited(&|l| {
                    l[1]["detail"] = "left".into();
                    l[1]["program_hash"] = "right|hash".into();
                }),
            ),
        ];

        for (label, content) in cases {
            assert_ne!(content, original, "{label}");
            let (_dir, trail, _, state) = start_on(&content);
            assert_eq!(state, "ok", "{label}");
            assert_eq!(trail.status().break_line, None, "{label}");
            assert!(trail.verify_chain(), "{label}");
        }
    }
}
