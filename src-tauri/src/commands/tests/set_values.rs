//! Written and forced values.

use super::*;

#[test]
fn set_coil_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = set_coil(app.state(), 5, true);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data, Some(true));
    assert!(state.memory.get_coil(5).unwrap());
    let entry = operator("SET_COIL", "Q5=true");
    assert_eq!(entries(&state), std::slice::from_ref(&entry));

    // The same value again is a command of the operator too.
    assert!(set_coil(app.state(), 5, true).ok);
    assert_eq!(entries(&state), [entry.clone(), entry]);
}

#[test]
fn set_holding_register_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = set_holding_register(app.state(), 100, 888);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data, Some(888));
    assert_eq!(state.memory.get_holding(100).unwrap(), 888);
    let entry = operator("SET_HOLDING", "R100=888");
    assert_eq!(entries(&state), std::slice::from_ref(&entry));

    assert!(set_holding_register(app.state(), 100, 888).ok);
    assert_eq!(entries(&state), [entry.clone(), entry]);
}

#[test]
fn set_memory_bit_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = set_memory_bit(app.state(), 5, true);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data, Some(true));
    assert!(state.memory.get_memory_bit(5).unwrap());
    let entry = operator("SET_MEMORY_BIT", "M5=true");
    assert_eq!(entries(&state), std::slice::from_ref(&entry));

    assert!(set_memory_bit(app.state(), 5, true).ok);
    assert_eq!(entries(&state), [entry.clone(), entry]);
}

#[test]
fn set_memory_word_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = set_memory_word(app.state(), 5, 12);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data, Some(12));
    assert_eq!(state.memory.get_memory_word(5).unwrap(), 12);
    let entry = operator("SET_MEMORY_WORD", "MR5=12");
    assert_eq!(entries(&state), std::slice::from_ref(&entry));

    assert!(set_memory_word(app.state(), 5, 12).ok);
    assert_eq!(entries(&state), [entry.clone(), entry]);
}

#[test]
fn set_coil_refusal_changes_nothing() {
    assert_refused(
        |state| set_coil(state, 4096, true),
        "address out of range in coil: 4096",
    );
}

#[test]
fn set_holding_register_refusal_changes_nothing() {
    assert_refused(
        |state| set_holding_register(state, 4096, 888),
        "address out of range in holding_register: 4096",
    );
}

#[test]
fn set_memory_bit_refusal_changes_nothing() {
    assert_refused(
        |state| set_memory_bit(state, 4096, true),
        "address out of range in memory_bit: 4096",
    );
}

#[test]
fn set_memory_word_refusal_changes_nothing() {
    assert_refused(
        |state| set_memory_word(state, 4096, 12),
        "address out of range in memory_word: 4096",
    );
}

#[test]
fn failed_audit_write_does_not_change_the_answer() {
    let dir = TempDir::new();
    let app = app();
    let state = app.state::<AppState>();
    state.audit.open(Ok(dir.0.clone()), "hash");
    state
        .audit
        .record("system", "FIRST", "creates the file", "hash");
    let path = PathBuf::from(state.audit.status().path.unwrap());
    assert!(path.starts_with(&dir.0), "{path:?}");
    // A directory where the log is: writing to it fails on every system.
    std::fs::rename(&path, path.with_extension("aside")).unwrap();
    std::fs::create_dir(&path).unwrap();

    let answer = set_coil(app.state(), 5, true);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data, Some(true));
    assert!(state.memory.get_coil(5).unwrap());
    assert_eq!(
        entries(&state).last(),
        Some(&operator("SET_COIL", "Q5=true"))
    );
    let status = state.audit.status();
    assert!(status.problem.is_some(), "{status:?}");
    assert_eq!(status.unsaved, 1);
}

/// The window reads the freshness of its message from the report it gets back.
#[test]
fn trace_records_the_chosen_signals_and_refuses_an_address_outside_the_memory() {
    let app = app();
    let state = app.state::<AppState>();
    let point = |index| TracePoint {
        area: MemArea::Coil,
        index,
        bit: None,
    };
    let id = set_trace_points(app.state(), vec![point(0)]).data.unwrap();
    let refused = set_trace_points(app.state(), vec![point(u16::MAX)]);
    assert!(!refused.ok);
    assert!(refused.error.unwrap().contains("out of range"));
    let read = read_trace(app.state(), 0).data.unwrap();
    assert_eq!((read.id, read.values.len()), (id, 1));
    // Nothing in the simulator changed, so nothing is logged.
    assert!(entries(&state).is_empty());
}

#[test]
fn force_commands_record_each_change_and_refuse_bad_data() {
    let app = app();
    let state = app.state::<AppState>();

    let set = set_force_value(app.state(), MemArea::Coil, 5, None, 1);
    assert!(set.ok, "{:?}", set.error);
    assert_eq!(state.memory.forces().len(), 1);
    assert!(state.memory.get_coil(5).unwrap());
    assert!(!state.memory.get_coil(6).unwrap());
    assert_eq!(entries(&state), [operator("SET_FORCE", "Q5=1")]);

    let bad = set_force_value(app.state(), MemArea::Coil, 5, None, 2);
    assert!(!bad.ok);
    let far = set_force_value(app.state(), MemArea::Holding, 4096, None, 7);
    assert!(!far.ok);
    assert_eq!(state.memory.forces().len(), 1);

    let word = set_force_value(app.state(), MemArea::Holding, 20, None, 123);
    assert!(word.ok);
    assert_eq!(state.memory.get_holding(20).unwrap(), 123);
    let bit = set_force_value(app.state(), MemArea::Holding, 20, Some(3), 1);
    assert!(bit.ok);
    assert_eq!(state.memory.get_holding(20).unwrap(), 123 | (1 << 3));

    let released = release_force_value(app.state(), MemArea::Holding, 20, Some(3));
    assert_eq!(released.data, Some(true));
    let missing = release_force_value(app.state(), MemArea::Holding, 20, Some(3));
    assert_eq!(missing.data, Some(false));
    let all = release_all_forces(app.state());
    assert_eq!(all.data, Some(2));
    assert!(state.memory.forces().is_empty());
    assert_eq!(get_forces(app.state()).data.unwrap().len(), 0);

    let actions: Vec<String> = entries(&state).into_iter().map(|(_, a, _)| a).collect();
    assert_eq!(
        actions,
        [
            "SET_FORCE",
            "SET_FORCE",
            "SET_FORCE",
            "RELEASE_FORCE",
            "RELEASE_ALL_FORCES"
        ]
    );
}
