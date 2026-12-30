//! Tests of `audit`.

mod checking;
mod full;
mod outages;
mod sealed;
mod writing;

use super::*;
use std::path::Path;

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
