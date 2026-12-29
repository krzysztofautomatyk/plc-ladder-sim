//! The networks that the editor offers ready made.

use super::*;

/// One of the networks that the editor offers ready to insert.
fn ready_networks(id: &str) -> OfflineRun {
    let all: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../src/shared/ladder/readyNetworks.json"
    ))
    .unwrap();
    let one = all
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id)
        .unwrap();
    let program = LadderProgram {
        rungs: serde_json::from_value(one["rungs"].clone()).unwrap(),
        ..LadderProgram::default()
    };
    OfflineRun::new(compile(program).unwrap())
}

#[test]
fn ready_start_stop_holds_and_stop_wins() {
    let mut run = ready_networks("start_stop");
    let mut after = |start, stop| {
        run.put(MemArea::Discrete, 0, start);
        run.put(MemArea::Discrete, 1, stop);
        run.scan(10).unwrap();
        run.memory().get_coil(0).unwrap()
    };
    assert!(!after(0, 0));
    assert!(after(1, 0));
    assert!(after(0, 0));
    assert!(!after(1, 1));
    assert!(!after(0, 0));
}

#[test]
fn ready_blink_changes_every_half_second() {
    let mut run = ready_networks("blink");
    let mut lit_for = |enabled| {
        run.put(MemArea::Discrete, 0, enabled);
        let mut runs: Vec<(bool, u32)> = Vec::new();
        for _ in 0..300 {
            run.scan(10).unwrap();
            let lit = run.memory().get_coil(0).unwrap();
            match runs.last_mut() {
                Some((last, n)) if *last == lit => *n += 10,
                _ => runs.push((lit, 10)),
            }
        }
        runs
    };
    assert_eq!(lit_for(0), [(false, 3000)]);
    let runs = lit_for(1);
    assert!(runs.len() >= 5, "{runs:?}");
    // The last one is cut off by the end of the test.
    for (lit, ms) in &runs[..runs.len() - 1] {
        assert!((480..=520).contains(ms), "{lit} for {ms} ms in {runs:?}");
    }
}

#[test]
fn ready_two_pumps_take_turns() {
    let mut run = ready_networks("two_pumps");
    let mut pumps = |on| {
        run.put(MemArea::Discrete, 0, on);
        for _ in 0..5 {
            run.scan(10).unwrap();
        }
        let coil = |n| run.memory().get_coil(n).unwrap();
        (coil(0), coil(1))
    };
    assert_eq!(pumps(0), (false, false));
    assert_eq!(pumps(1), (true, false));
    assert_eq!(pumps(0), (false, false));
    assert_eq!(pumps(1), (false, true));
    assert_eq!(pumps(0), (false, false));
    assert_eq!(pumps(1), (true, false));
}

#[test]
fn ready_counter_counts_to_ten_and_starts_again() {
    let mut run = ready_networks("counter");
    let mut count = |times, reset| {
        run.put(MemArea::Discrete, 1, reset);
        for _ in 0..times {
            for level in [1, 0] {
                run.put(MemArea::Discrete, 0, level);
                run.scan(10).unwrap();
            }
        }
        run.memory().get_coil(0).unwrap()
    };
    assert!(!count(9, 0));
    assert!(count(1, 0));
    assert!(count(1, 0));
    assert!(!count(1, 1));
    assert!(!count(9, 0));
    assert!(count(1, 0));
}
