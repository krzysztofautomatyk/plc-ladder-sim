//! A log that has grown too long.

use super::*;

fn logs(dir: &TempDir) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    all.sort();
    all
}

#[test]
fn a_full_log_is_set_aside_whole_and_the_new_one_names_its_end() {
    let dir = TempDir::new();
    let (trail, _, _) = open_log(&dir.log());
    for n in 0..5 {
        trail.record("operator", "STEP", format!("{n}"), "hash");
    }
    let old = std::fs::read(dir.log()).unwrap();
    let head = trail.report().head_hash;

    let next = AuditTrail::new();
    let opened = next.open_up_to(old.len() - 1, Ok(dir.0.clone()), "hash");
    assert_eq!(opened, (0, "set_aside"));
    let all = logs(&dir);
    assert_eq!(all.len(), 2);
    assert_eq!(
        std::fs::read(&all[0]).unwrap(),
        old,
        "nothing of the old log is lost"
    );
    let first = &next.entries()[0];
    assert_eq!(first.action, "AUDIT_LOG_SET_ASIDE");
    let name = all[0].file_name().unwrap().to_str().unwrap();
    assert!(first.detail.contains(name) && first.detail.contains(&head));
    assert!(first.detail.contains("entries=5") && first.detail.ends_with("chain ok"));

    // The new one is a chain of its own that the next start checks.
    let (_, count, valid) = open_log(&dir.log());
    assert_eq!((count, valid), (1, true));
}

#[test]
fn a_log_that_is_not_full_stays() {
    let dir = TempDir::new();
    let (trail, _, _) = open_log(&dir.log());
    trail.record("operator", "STEP", "", "hash");
    let size = std::fs::metadata(dir.log()).unwrap().len() as usize;
    let opened = AuditTrail::new().open_up_to(size, Ok(dir.0.clone()), "hash");
    assert_eq!(opened, (1, "ok"));
    assert_eq!(logs(&dir).len(), 1);
}

#[test]
fn a_break_in_the_old_log_is_told_in_the_new_one() {
    let dir = TempDir::new();
    let (trail, _, _) = open_log(&dir.log());
    trail.record("operator", "STEP", "one", "hash");
    trail.record("operator", "STEP", "two", "hash");
    let text = std::fs::read_to_string(dir.log()).unwrap();
    std::fs::write(dir.log(), text.replacen("one", "ONE", 1)).unwrap();
    let next = AuditTrail::new();
    next.open_up_to(10, Ok(dir.0.clone()), "hash");
    assert!(next.entries()[0].detail.ends_with("chain breaks at line 1"));
}

#[test]
fn a_log_that_gets_full_while_the_application_runs_is_set_aside_too() {
    let dir = TempDir::new();
    let trail = AuditTrail::new();
    trail.open_up_to(2_000, Ok(dir.0.clone()), "hash");
    for n in 0..20 {
        trail.record("operator", "STEP", format!("{n}"), "hash");
    }
    assert!(trail.verify_chain());
    assert_eq!(trail.status().unsaved, 0);

    // Every step is in one of the files, and each file is a chain that goes on in the next.
    let all = logs(&dir);
    assert!(all.len() > 2);
    let mut steps = 0;
    let mut heads: Vec<String> = Vec::new();
    let mut named = 0;
    for path in &all {
        let entries = parse_lines(&std::fs::read(path).unwrap()).entries;
        assert_eq!(first_break(&entries), None);
        steps += entries.iter().filter(|e| e.action == "STEP").count();
        heads.push(entries.last().unwrap().entry_hash.clone());
        let first = &entries[0];
        named += usize::from(heads.iter().any(|h| first.detail.contains(h.as_str())));
    }
    assert_eq!(steps, 20);
    // The names sort by time, and the one in use comes last.
    assert_eq!(named, all.len() - 1);
}
