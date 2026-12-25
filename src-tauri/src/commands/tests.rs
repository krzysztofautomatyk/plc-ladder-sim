//! Tests of the commands: the real functions of `commands.rs` on a real
//! `AppState`. No test reaches the log file of the user: the app of a test never
//! calls `AuditTrail::open` unless it gives it a folder of its own.

use super::*;
use crate::plc::modbus::tests::{connect, free_port, transact, write_r0};
use crate::plc::modbus_map::ModbusMap;
use crate::plc::symbols::DataType;
use std::path::PathBuf;
use tauri::test::{mock_app, MockRuntime};
use tauri::Manager;

/// The state as `lib.rs` builds it, without a loaded program.
fn app() -> tauri::App<MockRuntime> {
    let app = mock_app();
    let memory = PlcMemory::new().into_arc();
    let audit = AuditTrail::new();
    app.manage(AppState {
        engine: PlcEngine::new(Arc::clone(&memory)),
        modbus: ModbusController::new(Arc::clone(&memory), ModbusMap::new(), Arc::clone(&audit)),
        audit,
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

fn tag(id: &str, name: &str, area: MemArea, index: u16) -> PlcSymbol {
    PlcSymbol {
        id: id.into(),
        name: name.into(),
        area,
        index,
        data_type: DataType::Bool,
        comment: String::new(),
        address_display: String::new(),
    }
}

/// Tags as one value, so that two tables compare as a whole.
fn as_json(tags: &[PlcSymbol]) -> serde_json::Value {
    serde_json::to_value(tags).unwrap()
}

#[test]
fn set_symbols_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let mut table = state.symbols.list();
    table.retain(|t| t.id != "s_q1");
    for t in table.iter_mut().filter(|t| t.id == "s_q0") {
        t.name = "Pump".into();
    }
    table.push(tag("n1", "New_Tag", MemArea::Discrete, 0));

    let answer = set_symbols(app.state(), table.clone());

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(as_json(&answer.data.unwrap().symbols), as_json(&table));
    assert_eq!(as_json(&state.symbols.list()), as_json(&table));
    let changes = operator(
        "SET_SYMBOLS",
        "count=12 added=1 [New_Tag I0] removed=1 [Delay_Done Q1] \
         changed=1 [Motor_Run Q0 -> Pump Q0]",
    );
    assert_eq!(entries(&state), std::slice::from_ref(&changes));

    assert!(set_symbols(app.state(), table).ok);
    let nothing = operator("SET_SYMBOLS", "count=12 no changes");
    assert_eq!(entries(&state), [changes, nothing]);
}

#[test]
fn upsert_symbol_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = upsert_symbol(app.state(), tag("n1", "Lamp", MemArea::Coil, 7));

    assert!(answer.ok, "{:?}", answer.error);
    let saved: Vec<_> = state.symbols.list();
    assert!(saved.iter().any(|t| t.id == "n1" && t.name == "Lamp"));
    assert_eq!(entries(&state), [operator("UPSERT_SYMBOL", "Lamp Q7")]);
}

#[test]
fn remove_symbol_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = remove_symbol(app.state(), "s_q0".into());

    assert!(answer.ok, "{:?}", answer.error);
    assert!(state.symbols.list().iter().all(|t| t.id != "s_q0"));
    assert_eq!(entries(&state), [operator("REMOVE_SYMBOL", "Motor_Run Q0")]);
}

#[test]
fn remove_symbol_refusal_changes_nothing() {
    assert_refused(
        |state| remove_symbol(state, "x".into()),
        "no tag with id \"x\"",
    );
}

/// The only test that empties the log buffer, which the whole process shares.
#[test]
fn clear_logs_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let marker = format!("line to clear {}", uuid::Uuid::new_v4());
    crate::logbuf::push_for_test(&marker);
    let kept = || {
        crate::logbuf::snapshot(usize::MAX, "trace")
            .iter()
            .any(|line| line.message == marker)
    };
    assert!(kept());

    let answer = clear_logs(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let removed = answer.data.unwrap();
    assert!(removed >= 1);
    assert!(!kept());
    assert_eq!(
        entries(&state),
        [operator("CLEAR_LOGS", &format!("removed={removed}"))]
    );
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

/// An entry that `entries` gives for something a Modbus client did.
fn from_client(action: &str, detail: &str) -> (String, String, String) {
    ("modbus".into(), action.into(), detail.into())
}

/// Starts the server on a free port with SCADA writes enabled, past the
/// commands, so that the trail holds no entry of theirs.
fn start_server(state: &AppState) -> u16 {
    let port = free_port();
    state.modbus.set_port(port).unwrap();
    state.modbus.start().unwrap();
    state.memory.set_allow_modbus_write(true);
    port
}

/// R0=1, R0=2 and R0=3, over one connection.
fn write_three_times(port: u16) {
    let mut client = connect(port).unwrap();
    for value in 1..=3 {
        write_r0(&mut client, value).unwrap();
    }
}

/// What `write_three_times` leaves once its series has ended.
fn three_writes() -> [(String, String, String); 2] {
    [
        from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
        from_client("MODBUS_WRITE_COUNT", "requests=2"),
    ]
}

#[test]
fn stop_records_the_count_before_itself() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);

    assert!(stop_modbus(app.state()).ok);

    let [first, count] = three_writes();
    let stop = operator("MODBUS_STOP", &format!("port={port}"));
    assert_eq!(entries(&state), [first, count, stop]);
}

#[test]
fn port_change_records_the_count_before_itself() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);
    let new_port = free_port();

    assert!(set_modbus_port(app.state(), new_port).ok);

    let [first, count] = three_writes();
    let change = operator("MODBUS_SET_PORT", &new_port.to_string());
    assert_eq!(
        entries(&state),
        [first.clone(), count.clone(), change.clone()]
    );

    // The new server starts a series of its own.
    write_r0(&mut connect(new_port).unwrap(), 9).unwrap();
    let next = from_client("MODBUS_WRITE", "FC06 addr=0 R0=9");
    assert_eq!(entries(&state), [first, count, change, next]);
    state.modbus.stop();
}

#[test]
fn gate_change_records_the_count_before_itself() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);

    let answer = set_modbus_write_enabled(app.state(), false);

    assert!(answer.ok, "{:?}", answer.error);
    assert!(!answer.data.unwrap().write_enabled);
    let [first, count] = three_writes();
    let off = operator("MODBUS_SET_WRITE_ENABLED", "false");
    assert_eq!(entries(&state), [first.clone(), count.clone(), off.clone()]);

    // The next attempt is a first refusal.
    let reply = transact(&mut connect(port).unwrap(), &[0x06, 0, 0, 0, 9]).unwrap();
    assert_eq!(reply, [0x86, 4]);
    let refused = from_client(
        "MODBUS_WRITE_REFUSED",
        "reason=write_disabled FC06 addr=0 qty=1",
    );
    // The same value again is a command of the operator too.
    assert!(set_modbus_write_enabled(app.state(), false).ok);
    assert_eq!(entries(&state), [first, count, off.clone(), refused, off]);
    state.modbus.stop();
}

#[test]
fn exit_records_the_count() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);

    crate::on_exit(app.handle());

    // The operator stopped nothing, so there is no MODBUS_STOP.
    assert_eq!(entries(&state), three_writes());
    assert!(!state.modbus.status().running);
}

#[test]
fn exit_without_app_state_does_nothing() {
    let app = mock_app();

    crate::on_exit(app.handle());

    assert!(app.try_state::<AppState>().is_none());
}
