//! The seal of the end, and the thread that writes.

use super::*;
use std::time::Instant;

const SECRET: &str = "a secret of this computer";

fn key(fresh: bool) -> Option<Key> {
    let secret = SECRET.to_string();
    Some(Key { secret, fresh })
}

/// A session: opens the log, begins the seal, makes `steps` entries and closes. Gives what it
/// said about the end of the one before.
fn session(dir: &TempDir, key: Option<Key>, steps: usize) -> Option<String> {
    let (trail, ..) = open_log(&dir.log());
    trail.begin_seal(key);
    for _ in 0..steps {
        note(&trail, "STEP");
    }
    trail.close();
    let entries = trail.entries();
    let warned = entries
        .iter()
        .rev()
        .find(|e| e.action == "AUDIT_END_WARNING");
    warned.map(|e| e.detail.clone())
}

/// Two sessions, a change of the files, and what a third one says.
fn after(change: impl FnOnce(&TempDir), key_then: Option<Key>) -> Option<String> {
    let dir = TempDir::new();
    assert_eq!(session(&dir, key(true), 3), None);
    assert_eq!(session(&dir, key(false), 3), None, "an untouched log");
    change(&dir);
    session(&dir, key_then, 0)
}

fn seal(dir: &TempDir) -> PathBuf {
    dir.0.join("audit_trail.seal.json")
}

#[test]
fn an_end_that_was_cut_off_is_found() {
    let cut = |dir: &TempDir| {
        let text = std::fs::read_to_string(dir.log()).unwrap();
        let lines: Vec<&str> = text.lines().take(4).collect();
        std::fs::write(dir.log(), lines.join("\n") + "\n").unwrap();
    };
    let said = after(cut, key(false)).unwrap();
    assert!(said.contains("entry 6"), "{said}");

    let gone = |dir: &TempDir| std::fs::remove_file(dir.log()).unwrap();
    assert!(after(gone, key(false)).unwrap().contains("entry 6"));

    // A whole new chain, right in itself.
    let another = |dir: &TempDir| {
        std::fs::remove_file(dir.log()).unwrap();
        let (trail, ..) = open_log(&dir.log());
        (0..9).for_each(|_| drop(note(&trail, "STEP")));
    };
    assert!(after(another, key(false)).unwrap().contains("entry 6"));
}

#[test]
fn a_seal_that_was_changed_or_is_gone_is_told() {
    let gone = |dir: &TempDir| std::fs::remove_file(seal(dir)).unwrap();
    assert!(after(gone, key(false)).unwrap().contains("is gone"));
    let forged = |dir: &TempDir| {
        let text = std::fs::read_to_string(seal(dir)).unwrap();
        std::fs::write(seal(dir), text.replace("\"sequence\":6", "\"sequence\":5")).unwrap();
    };
    assert!(after(forged, key(false)).unwrap().contains("was changed"));
    let garbage = |dir: &TempDir| std::fs::write(seal(dir), "x").unwrap();
    assert!(after(garbage, key(false)).unwrap().contains("damaged"));
    let other = Key {
        secret: "of another computer".into(),
        fresh: true,
    };
    assert!(after(|_| {}, Some(other))
        .unwrap()
        .contains("another computer"));
}

#[test]
fn entries_after_the_seal_are_no_trouble_and_without_a_key_nothing_is_said() {
    // The application was killed before it sealed the last ones.
    let more = |dir: &TempDir| {
        let (trail, ..) = open_log(&dir.log());
        note(&trail, "STEP");
    };
    assert_eq!(after(more, key(false)), None);
    assert_eq!(
        after(|dir| std::fs::remove_file(seal(dir)).unwrap(), None),
        None
    );
}

#[test]
fn a_thread_writes_in_order_and_closing_waits_for_it() {
    let dir = TempDir::new();
    let (trail, ..) = open_log(&dir.log());
    trail.write_in_background(|| key(true));
    let many: Vec<_> = (0..4)
        .map(|_| {
            let trail = Arc::clone(&trail);
            std::thread::spawn(move || (0..100).for_each(|_| drop(note(&trail, "STEP"))))
        })
        .collect();
    many.into_iter().for_each(|t| t.join().unwrap());
    trail.close();

    assert_eq!(trail.status().unsaved, 0);
    // The thread asks for its key when it begins, perhaps only now.
    let end = Instant::now() + Duration::from_secs(10);
    while !seal(&dir).is_file() {
        assert!(Instant::now() < end, "the end is not sealed");
        std::thread::sleep(Duration::from_millis(5));
    }
    let (_, count, intact) = open_log(&dir.log());
    assert_eq!((count, intact), (400, true));
}
