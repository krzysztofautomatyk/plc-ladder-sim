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
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WriteCause {
    /// The system refused; `error` is its own text.
    Io { error: String },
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
            if let Err(e) = append(&path, entry) {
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
            None => info!(path = %path, entries = written, "audit log saved again"),
        }
        self.problem = next;
        true
    }
}

/// One line is one write, so the line and its newline go out together.
fn append(path: &Path, entry: &AuditEntry) -> io::Result<()> {
    let mut line = serde_json::to_string(entry)?;
    line.push('\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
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

    pub fn set_log_path(&self, path: PathBuf) {
        self.inner.write().path = Some(path);
    }

    /// Load previously persisted entries from the append-only log so the
    /// cryptographic hash chain **continues across application restarts**.
    ///
    /// Returns `(loaded_count, chain_intact)`. `chain_intact` is `false` if any
    /// line failed to parse or the recomputed hash chain does not validate —
    /// i.e. the on-disk trail was tampered with or truncated.
    pub fn load_persisted(&self) -> (usize, bool) {
        let path = self.inner.read().path.clone();
        let Some(path) = path else {
            return (0, true);
        };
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

    fn temp_log() -> PathBuf {
        std::env::temp_dir().join(format!("plc_audit_test_{}.jsonl", Uuid::new_v4()))
    }

    #[test]
    fn persisted_chain_continues_across_restart() {
        let path = temp_log();

        // Session 1: two entries mirrored to disk.
        let a = AuditTrail::new();
        a.set_log_path(path.clone());
        a.record("operator", "START_SIMULATION", "cycle_ms=20", "hash1");
        a.record("operator", "STOP_SIMULATION", "scan_count=5", "hash1");

        // Session 2: fresh trail restores from disk and keeps chaining.
        let b = AuditTrail::new();
        b.set_log_path(path.clone());
        let (count, intact) = b.load_persisted();
        assert_eq!(count, 2, "both entries restored");
        assert!(intact, "restored chain must validate");

        // New record continues the same chain (prev_hash = restored head).
        let e3 = b.record("operator", "UPDATE_PROGRAM", "hash=hash2", "hash2");
        assert_eq!(e3.sequence, 3, "sequence continues across restart");
        assert!(b.verify_chain(), "chain still valid after continuation");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn tampered_persisted_log_is_detected() {
        let path = temp_log();

        let a = AuditTrail::new();
        a.set_log_path(path.clone());
        a.record("operator", "START_SIMULATION", "cycle_ms=20", "hash1");
        a.record("operator", "SET_DISCRETE", "I0=true", "hash1");

        // Tamper: rewrite the log with a modified detail field on the first entry.
        let original = std::fs::read_to_string(&path).unwrap();
        let tampered = original.replacen("cycle_ms=20", "cycle_ms=99", 1);
        assert_ne!(original, tampered, "tamper must actually change content");
        std::fs::write(&path, tampered).unwrap();

        let b = AuditTrail::new();
        b.set_log_path(path.clone());
        let (count, intact) = b.load_persisted();
        assert_eq!(count, 2);
        assert!(!intact, "tampered on-disk trail must fail integrity check");

        let _ = std::fs::remove_file(&path);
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
        trail.set_log_path(path.to_path_buf());
        let (count, intact) = trail.load_persisted();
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
            .map(|line| serde_json::from_str::<AuditEntry>(line).unwrap().action)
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
    fn missing_log_is_not_an_integrity_failure() {
        let a = AuditTrail::new();
        a.set_log_path(temp_log()); // path that does not exist yet
        let (count, intact) = a.load_persisted();
        assert_eq!(count, 0);
        assert!(intact);
    }
}
