//! Loading a program in all its forms.

use super::*;

#[test]
fn check_program_answers_as_a_load_would() {
    let mut program = demo_program();
    let accepted = check_program(program.clone());
    assert!(accepted.ok, "{:?}", accepted.error);

    if let Some(rung) = program.rungs.first_mut() {
        rung.elements.clear();
        rung.or_branches.clear();
    }
    let loaded = compile(program.clone())
        .map(drop)
        .map_err(|e| e.to_string());
    let refused = check_program(program);
    assert!(!refused.ok);
    assert_eq!(refused.error, loaded.err());
}

/// The entry of a load that answered with `info`.
fn update_entry(name: &str, version: &str, info: &ProgramInfo) -> (String, String, String) {
    let ProgramInfo {
        hash,
        instruction_count,
        ..
    } = info;
    operator(
        "UPDATE_PROGRAM",
        &format!("name={name} version={version} hash={hash} instr={instruction_count}"),
    )
}

/// The engine holds `program`, and the answer and the process image name it.
fn assert_loaded(state: &AppState, program: &LadderProgram, info: &ProgramInfo) {
    let loaded = state.engine.program_snapshot().expect("a loaded program");
    assert_eq!(
        serde_json::to_value(&loaded.source).unwrap(),
        serde_json::to_value(program).unwrap()
    );
    assert_eq!(info.hash, loaded.hash);
    assert_eq!(info.hash, state.memory.program_hash());
    assert_eq!(info.name, program.name);
    assert_eq!(info.version, program.version);
    assert_eq!(info.instruction_count, loaded.instructions.len());
    assert!(info.instruction_count > 0);
}

/// The demo program under a name and version of its own.
fn pump_program() -> LadderProgram {
    let mut program = demo_program();
    program.name = "Pump".into();
    program.version = "3.1.0".into();
    program
}

/// A program that does not compile: its first network is empty.
fn with_empty_network(mut program: LadderProgram) -> LadderProgram {
    let rung = &mut program.rungs[0];
    rung.elements.clear();
    rung.or_branches.clear();
    program
}

const EMPTY_NETWORK: &str = "rung rung_0: empty (no elements and no OR branches)";

#[test]
fn update_program_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = update_program(app.state(), pump_program());

    assert!(answer.ok, "{:?}", answer.error);
    let info = answer.data.unwrap();
    assert_loaded(&state, &pump_program(), &info);
    assert_eq!(entries(&state), [update_entry("Pump", "3.1.0", &info)]);
}

#[test]
fn load_demo_program_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = load_demo_program(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let info = answer.data.unwrap();
    assert_loaded(&state, &demo_program(), &info);
    assert_eq!(
        entries(&state),
        [update_entry("Demo_Start_Stop", "2.0.0", &info)]
    );
}

#[test]
fn import_program_json_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let json = serde_json::to_string(&pump_program()).unwrap();

    let answer = import_program_json(app.state(), json);

    assert!(answer.ok, "{:?}", answer.error);
    let info = answer.data.unwrap();
    assert_loaded(&state, &pump_program(), &info);
    assert_eq!(entries(&state), [update_entry("Pump", "3.1.0", &info)]);
}

#[test]
fn import_program_bytecode_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let bytes = export_bytecode(&compile(pump_program()).unwrap()).unwrap();

    let answer = import_program_bytecode(app.state(), hex::encode(bytes));

    assert!(answer.ok, "{:?}", answer.error);
    let info = answer.data.unwrap();
    assert_loaded(&state, &pump_program(), &info);
    let entry = operator("IMPORT_BYTECODE", &format!("hash={}", info.hash));
    assert_eq!(entries(&state), [entry]);
}

#[test]
fn update_program_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    load_demo(&state);
    let before = fingerprint(&state);

    let answer = update_program(app.state(), with_empty_network(pump_program()));

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    assert_eq!(answer.error.as_deref(), Some(EMPTY_NETWORK));
    let entry = operator("UPDATE_PROGRAM_FAILED", EMPTY_NETWORK);
    assert_eq!(entries(&state), [entry]);
    assert_eq!(fingerprint(&state), before);
}

#[test]
fn import_program_json_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    load_demo(&state);
    let before = fingerprint(&state);

    let answer = import_program_json(app.state(), "not a program".into());

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    let error = answer.error.unwrap();
    assert!(error.starts_with("invalid JSON: "), "{error}");
    assert_eq!(entries(&state), []);
    assert_eq!(fingerprint(&state), before);

    let json = serde_json::to_string(&with_empty_network(pump_program())).unwrap();
    let answer = import_program_json(app.state(), json);

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    assert_eq!(answer.error.as_deref(), Some(EMPTY_NETWORK));
    let entry = operator("UPDATE_PROGRAM_FAILED", EMPTY_NETWORK);
    assert_eq!(entries(&state), [entry]);
    assert_eq!(fingerprint(&state), before);
}

#[test]
fn import_program_bytecode_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    load_demo(&state);
    let before = fingerprint(&state);
    // A package that reads well, with a source that does not compile.
    let mut package = compile(pump_program()).unwrap();
    package.source = with_empty_network(package.source);
    let uncompilable = hex::encode(export_bytecode(&package).unwrap());
    // One instruction was changed, and the hash still says what it was.
    let mut changed = compile(pump_program()).unwrap();
    changed.instructions.pop();
    let changed = hex::encode(export_bytecode(&changed).unwrap());

    // Not hex, not a package, a damaged one, and one that does not compile.
    for (data, error) in [
        ("not hex".to_string(), "hex decode: "),
        ("deadbeef".to_string(), "serialization failed: "),
        (changed, "the file is damaged: "),
        (uncompilable, EMPTY_NETWORK),
    ] {
        let answer = import_program_bytecode(app.state(), data);

        assert!(!answer.ok, "{error}");
        assert!(answer.data.is_none(), "{:?}", answer.data);
        let said = answer.error.unwrap();
        assert!(said.starts_with(error), "{said}");
        assert_eq!(entries(&state), []);
        assert_eq!(fingerprint(&state), before);
    }
}
