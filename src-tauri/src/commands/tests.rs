//! Tests of the commands: the real functions of `commands.rs` on a real
//! `AppState`. No test reaches the log file of the user: the app of a test never
//! calls `AuditTrail::open` unless it gives it a folder of its own.

use super::*;
use crate::plc::modbus_map::ModbusMap;
use std::path::PathBuf;
use tauri::test::{mock_app, MockRuntime};
use tauri::Manager;

/// The state as `lib.rs` builds it, without a loaded program.
fn app() -> tauri::App<MockRuntime> {
    let app = mock_app();
    let memory = PlcMemory::new().into_arc();
    app.manage(AppState {
        engine: PlcEngine::new(Arc::clone(&memory)),
        audit: AuditTrail::new(),
        modbus: ModbusController::new(Arc::clone(&memory), ModbusMap::new()),
        symbols: SymbolTable::new(),
        mem_config: crate::plc::memconfig::MemoryConfigStore::new(),
        memory,
    });
    app.manage(CloseGuard::default());
    app
}

/// Actor, action and detail of every audit entry.
fn entries(state: &AppState) -> Vec<(String, String, String)> {
    state
        .audit
        .entries()
        .into_iter()
        .map(|e| (e.actor, e.action, e.detail))
        .collect()
}

/// Everything that a command can change, as one value. The audit trail is not in
/// it: `entries` is the check of that.
fn fingerprint(state: &AppState) -> serde_json::Value {
    serde_json::json!({
        "memory": state.memory.snapshot(),
        "program": state.engine.program_snapshot().map(|p| p.source),
        "symbols": state.symbols.snapshot(),
        "modbus": state.modbus.status(),
        "map": state.modbus.map().snapshot(),
        "allocation": state.mem_config.info(),
    })
}

/// An entry that `entries` gives for something done in the window.
fn operator(action: &str, detail: &str) -> (String, String, String) {
    ("operator".into(), action.into(), detail.into())
}

/// A folder of its own for one test, removed even when the test fails.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("plc_command_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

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

/// A refused call says why, changes nothing and leaves no entry.
fn assert_refused<T: Serialize + std::fmt::Debug>(
    call: impl FnOnce(State<'_, AppState>) -> CommandResult<T>,
    error: &str,
) {
    let app = app();
    let state = app.state::<AppState>();
    let before = fingerprint(&state);

    let answer = call(app.state());

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    assert_eq!(answer.error.as_deref(), Some(error));
    assert_eq!(entries(&state), []);
    assert_eq!(fingerprint(&state), before);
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
