//! The file while entries are written and when that fails.

use super::*;

#[test]
fn chain_valid_after_records() {
    let trail = AuditTrail::new();
    trail.record("user", "START", "sim", "abc");
    trail.record("user", "STOP", "sim", "abc");
    assert!(trail.verify_chain());
    assert_eq!(trail.entries().len(), 2);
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
