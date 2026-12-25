//! =============================================================================
//! Audit Trail — military/medical grade cryptographic hash chaining.
//! Each entry hashes: prev_hash || timestamp || actor || action || detail.
//! Exportable report for regulatory review (IEC 62304 / 21 CFR Part 11 style).
//! =============================================================================

use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::{info, warn};
use uuid::Uuid;

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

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
    /// Full path of the log file; `None` while no path is set.
    pub path: Option<String>,
    pub problem: Option<AuditProblem>,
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

#[derive(Default)]
struct Inner {
    entries: Vec<AuditEntry>,
    path: Option<PathBuf>,
    /// How many entries, from the first one, are in the file.
    persisted: usize,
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
        let mut written = 0;
        while let Some(entry) = self.entries.get(self.persisted) {
            let entry = entry.clone();
            if let Err(e) = self.append(&path, &entry) {
                let cause = WriteCause::Io {
                    error: e.to_string(),
                };
                return self.set_problem(Some(AuditProblem::NotSaving { cause }), written);
            }
            self.persisted += 1;
            written += 1;
        }
        self.set_problem(None, written)
    }

    /// Scaffold: the way of writing from before, with the hooks of the tests.
    fn append(&mut self, path: &Path, entry: &AuditEntry) -> io::Result<()> {
        let mut line = serde_json::to_string(entry)?;
        line.push('\n');
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        #[cfg(test)]
        if let Some(foreign) = self.foreign.take() {
            file.write_all(&foreign)?;
        }
        #[cfg(test)]
        if let Some(bytes) = self.fail_after {
            let piece = line.as_bytes();
            file.write_all(piece.get(..bytes).unwrap_or(piece))?;
            return Err(io::ErrorKind::StorageFull.into());
        }
        file.write_all(line.as_bytes())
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
        match &next {
            Some(AuditProblem::NotSaving {
                cause: WriteCause::Io { error },
            }) => {
                if self.problem.is_none() {
                    self.outage = self.outage.saturating_add(1);
                }
                warn!(path = %path, error = %error, "audit log not saved");
            }
            Some(_) => {}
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

    /// Load previously persisted entries from the append-only log so the
    /// cryptographic hash chain **continues across application restarts**.
    ///
    /// Returns `(loaded_count, chain_intact)`. `chain_intact` is `false` if any
    /// line failed to parse or the recomputed hash chain does not validate —
    /// i.e. the on-disk trail was tampered with or truncated.
    pub fn open(&self, path: PathBuf) -> (usize, bool) {
        self.inner.write().path = Some(path.clone());
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            // No file yet (first run) is not an integrity failure.
            Err(_) => return (0, true),
        };

        let mut loaded: Vec<AuditEntry> = Vec::new();
        let mut parse_ok = true;
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            match serde_json::from_str::<AuditEntry>(line) {
                Ok(e) => loaded.push(e),
                Err(e) => {
                    parse_ok = false;
                    warn!(error = %e, "audit log: unparseable line — chain integrity suspect");
                }
            }
        }

        let count = loaded.len();
        {
            let mut inner = self.inner.write();
            inner.persisted = count;
            inner.entries = loaded;
        }
        let valid = parse_ok && self.verify_chain();
        if count > 0 {
            info!(count, valid, "audit trail restored from disk");
        }
        (count, valid)
    }

    /// Append immutable audit record with hash chain.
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
            break_line: inner.break_line,
            unsaved: inner.entries.len().saturating_sub(inner.persisted),
            outage: inner.outage,
        }
    }

    pub fn verify_chain(&self) -> bool {
        let inner = self.inner.read();
        let entries = &inner.entries;
        let mut expected_prev = GENESIS_HASH.to_string();
        for (i, e) in entries.iter().enumerate() {
            if e.prev_hash != expected_prev {
                warn!(sequence = e.sequence, "audit chain break (prev_hash)");
                return false;
            }
            let recomputed = compute_hash(
                &e.prev_hash,
                &e.timestamp,
                &e.actor,
                &e.action,
                &e.detail,
                &e.program_hash,
                e.sequence,
            );
            if recomputed != e.entry_hash {
                warn!(sequence = e.sequence, "audit chain break (entry_hash)");
                return false;
            }
            if e.sequence != (i as u64 + 1) {
                return false;
            }
            expected_prev = e.entry_hash.clone();
        }
        true
    }

    pub fn report(&self) -> AuditReport {
        let entries = self.entries();
        let chain_valid = self.verify_chain();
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
            self.0.join("audit_trail.jsonl")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Every test below opens the log the same way, as a start of the app does.
    fn open_log(path: &Path) -> (Arc<AuditTrail>, usize, bool) {
        let trail = AuditTrail::new();
        let (count, intact) = trail.open(path.to_path_buf());
        (trail, count, intact)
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
}
