//! Each trouble is told once, also with a missing folder.

use super::*;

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
