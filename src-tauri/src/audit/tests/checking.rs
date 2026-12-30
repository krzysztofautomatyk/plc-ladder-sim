//! Where the chain breaks, and what a check does not notice.

use super::*;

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
fn chain_notices_every_field_but_not_the_end() {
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

    // (what, the file, whether the chain notices)
    let cases = [
        ("the last line removed", edited(&|l| l.truncate(1)), false),
        ("the file emptied", Vec::new(), false),
        ("another id", edited(&|l| l[0]["id"] = "other".into()), true),
        (
            "an added field",
            edited(&|l| l[0]["note"] = "added".into()),
            true,
        ),
        (
            "a form that nobody knows",
            edited(&|l| l[0]["form"] = 3.into()),
            true,
        ),
        (
            "the older form",
            edited(&|l| {
                l[0].as_object_mut().unwrap().remove("form");
            }),
            true,
        ),
        (
            "a | moved from the detail to the program hash",
            edited(&|l| {
                l[1]["detail"] = "left".into();
                l[1]["program_hash"] = "right|hash".into();
            }),
            true,
        ),
    ];

    for (label, content, noticed) in cases {
        assert_ne!(content, original, "{label}");
        let (_dir, trail, _, state) = start_on(&content);
        assert_eq!(state == "broken", noticed, "{label}");
        assert_eq!(trail.status().break_line.is_some(), noticed, "{label}");
        assert_eq!(trail.verify_chain(), !noticed, "{label}");
    }
}

/// Written down with version 1.16.0: every number of digits that a time can have.
#[test]
fn hashes_of_the_first_form_never_change() {
    for (sequence, time, hash) in [
        (
            1,
            "09Z",
            "fee23855d3e38cc8446164039780df682c33e089784bbfa3c6b854f1f1b1b869",
        ),
        (
            2,
            "09.120Z",
            "d8ce2766bc33725a6ea7ae75426c6f37b81f8ca371bdf80264f2149963db6799",
        ),
        (
            3,
            "09.123456Z",
            "b92f769f33b52e3036100243668a814e969f798dae7aa72a91cf7692fff754bd",
        ),
        (
            4,
            "09.123456700Z",
            "5188337cdadc0779db1ff118634d1496d4f15ff4021d12becedf428308312156",
        ),
        (
            5,
            "09.000000005Z",
            "e46ef688827b21afa0aa020262e0d0779a3bdac80744ceb4d5225704b7b01d7d",
        ),
    ] {
        let entry = serde_json::json!({
            "id": "x", "sequence": sequence, "timestamp": format!("2026-12-30T06:33:{time}"),
            "actor": "operator", "action": "STEP", "detail": "a|b \u{142}",
            "program_hash": "hash", "prev_hash": GENESIS_HASH, "entry_hash": hash,
        });
        let read: AuditEntry = serde_json::from_value(entry.clone()).unwrap();
        assert_eq!(read.computed_hash().as_deref(), Some(hash), "{time}");
        // And it is written back as it was.
        assert_eq!(serde_json::to_value(read).unwrap(), entry);
    }
}

#[test]
fn numbers_go_on_after_a_line_that_cannot_be_read() {
    let lines = session_lines(3);
    let damaged = file_of(&[&lines[0], "garbage", &lines[2]]);
    let (_dir, trail, ..) = start_on(&damaged);
    // The warning about the break is the entry after number 3.
    assert_eq!(trail.entries().last().unwrap().sequence, 4);
}
