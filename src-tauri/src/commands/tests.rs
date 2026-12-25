//! Tests of the commands: the real functions of `commands.rs` on a real
//! `AppState`. No test reaches the log file of the user: the app of a test never
//! calls `AuditTrail::open` unless it gives it a folder of its own.

use super::*;
use crate::plc::modbus::tests::{connect, free_port, transact, write_r0};
use crate::plc::modbus_map::ModbusMap;
use crate::plc::symbols::DataType;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::test::{mock_app, MockRuntime};
use tauri::Manager;

/// Commands that change the state of the simulator: each one leaves an entry and
/// has a test of the change.
const STATE_CHANGING: [&str; 23] = [
    "update_program",
    "load_demo_program",
    "import_program_json",
    "import_program_bytecode",
    "start_simulation",
    "stop_simulation",
    "reset_memory",
    "set_cycle_ms",
    "set_discrete_input",
    "set_coil",
    "set_holding_register",
    "set_memory_bit",
    "set_memory_word",
    "set_symbols",
    "upsert_symbol",
    "remove_symbol",
    "start_modbus",
    "stop_modbus",
    "set_modbus_port",
    "set_modbus_write_enabled",
    "set_modbus_map",
    "set_memory_config",
    "clear_logs",
];

/// The other commands: they read, export, or act on the window only.
const OTHER: [&str; 18] = [
    "check_program",
    "get_memory_snapshot",
    "get_status",
    "export_program_json",
    "export_program_bytecode",
    "export_audit_report",
    "get_audit_entries",
    "verify_audit_chain",
    "get_audit_status",
    "get_program",
    "get_active_elements",
    "get_symbols",
    "get_modbus_status",
    "get_modbus_map",
    "get_logs",
    "get_memory_config",
    "set_unsaved_changes",
    "discard_and_close",
];

/// A new command has to be sorted into one of the two lists, so that nobody adds
/// one that changes the state without an audit entry.
#[test]
fn every_registered_command_is_sorted() {
    // Read from here: in `lib.rs` the test would find its own text.
    let lib = include_str!("../lib.rs");
    let code: Vec<&str> = lib
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .collect();
    let code = code.join("\n");
    let parts: Vec<&str> = code.split("generate_handler![").collect();
    assert_eq!(parts.len(), 2, "lib.rs must have one generate_handler![");
    let (list, _) = parts[1].split_once(']').expect("the end of the list");
    let mut registered: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|element| !element.is_empty())
        .map(|element| {
            element.strip_prefix("commands::").unwrap_or_else(|| {
                panic!("`{element}` in generate_handler! is not a plain `commands::name`")
            })
        })
        .collect();
    let mut sorted: Vec<&str> = STATE_CHANGING.iter().chain(&OTHER).copied().collect();
    registered.sort_unstable();
    sorted.sort_unstable();

    for (place, names) in [("lib.rs", &registered), ("the two lists", &sorted)] {
        let twice: Vec<_> = names.windows(2).filter(|w| w[0] == w[1]).collect();
        assert!(twice.is_empty(), "named twice in {place}: {twice:?}");
    }
    let unsorted: Vec<_> = registered.iter().filter(|n| !sorted.contains(n)).collect();
    assert!(
        unsorted.is_empty(),
        "registered in lib.rs but in neither list: {unsorted:?}. Add each one to \
         STATE_CHANGING or OTHER. A command that changes the state also needs an \
         audit entry (`AuditTrail::record`) and a test of the change, the entry \
         and the refusal."
    );
    let gone: Vec<_> = sorted.iter().filter(|n| !registered.contains(n)).collect();
    assert!(
        gone.is_empty(),
        "in a list but not registered in lib.rs: {gone:?}"
    );
}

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

/// Loads the demo program past the commands, so that the trail stays empty.
fn load_demo(state: &AppState) {
    state.engine.load_program(compile(demo_program()).unwrap());
}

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

    // Not hex, not a package, and a package that does not compile.
    for (data, error) in [
        ("not hex".to_string(), "hex decode: "),
        ("deadbeef".to_string(), "serialization failed: "),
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

/// `start_simulation` as the window calls it.
fn run(app: &tauri::App<MockRuntime>) -> CommandResult<SimStatus> {
    start_simulation(app.handle().clone(), app.state())
}

/// Starts the engine past the commands, so that the trail stays empty.
fn start_engine(app: &tauri::App<MockRuntime>) {
    let state = app.state::<AppState>();
    state.engine.start(app.handle().clone()).unwrap();
    wait_for_next_scan(&state);
}

/// Returns once the engine has made another scan.
fn wait_for_next_scan(state: &AppState) {
    let seen = state.memory.scan_count();
    let deadline = Instant::now() + Duration::from_secs(10);
    while state.memory.scan_count() <= seen {
        assert!(Instant::now() < deadline, "no scan after {seen}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// `fingerprint` for a running engine: of the process image, which changes with
/// every scan, only values that the demo program does not write.
fn fingerprint_in_run(state: &AppState) -> serde_json::Value {
    let mut all = fingerprint(state);
    all["memory"] = serde_json::json!([
        state.memory.get_coil(100).unwrap(),
        state.memory.get_holding(100).unwrap(),
        state.memory.get_memory_bit(5).unwrap(),
        state.memory.get_memory_word(5).unwrap(),
        state.memory.program_hash(),
        state.memory.cycle_ms(),
    ]);
    all
}

/// Writes the values that `fingerprint_in_run` reads.
fn force_unused_values(state: &AppState) {
    state.memory.set_coil(100, true).unwrap();
    state.memory.set_holding(100, 888).unwrap();
    state.memory.set_memory_bit(5, true).unwrap();
    state.memory.set_memory_word(5, 12).unwrap();
}

#[test]
fn start_simulation_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    load_demo(&state);
    state.memory.set_cycle_ms(10);

    let answer = run(&app);

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(status.running);
    assert_eq!(status.run_state, PlcRunState::Run);
    wait_for_next_scan(&state);
    wait_for_next_scan(&state);
    assert!(state.engine.is_running());
    assert_eq!(state.memory.run_state(), PlcRunState::Run);
    let entry = operator("START_SIMULATION", "cycle_ms=10");
    assert_eq!(entries(&state), [entry]);
    assert!(stop_simulation(app.state()).ok);
}

#[test]
fn stop_simulation_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    load_demo(&state);
    start_engine(&app);
    // The program does not write Q100, so only the stop can clear it.
    state.memory.set_coil(100, true).unwrap();
    wait_for_next_scan(&state);
    assert!(state.memory.get_coil(100).unwrap());

    let answer = stop_simulation(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(!status.running);
    assert_eq!(status.run_state, PlcRunState::Stop);
    assert!(!state.engine.is_running());
    assert!(!state.memory.get_coil(100).unwrap());
    // No scan can change the count any more.
    let detail = format!("scan_count={}", state.memory.scan_count());
    let entry = operator("STOP_SIMULATION", &detail);
    assert_eq!(entries(&state), std::slice::from_ref(&entry));

    // A stop of a stopped engine leaves an entry too, and a forced output.
    state.memory.set_coil(100, true).unwrap();
    assert!(stop_simulation(app.state()).ok);
    assert!(state.memory.get_coil(100).unwrap());
    assert_eq!(entries(&state), [entry.clone(), entry]);
}

#[test]
fn start_simulation_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    load_demo(&state);
    start_engine(&app);
    force_unused_values(&state);
    let before = fingerprint_in_run(&state);

    let answer = run(&app);

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    assert_eq!(answer.error.as_deref(), Some("simulation already running"));
    wait_for_next_scan(&state);
    assert_eq!(state.memory.run_state(), PlcRunState::Run);
    assert_eq!(entries(&state), []);
    assert_eq!(fingerprint_in_run(&state), before);
    assert!(stop_simulation(app.state()).ok);
}

#[test]
fn reset_memory_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    force_unused_values(&state);

    let answer = reset_memory(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    assert!(!state.memory.get_coil(100).unwrap());
    assert_eq!(state.memory.get_holding(100).unwrap(), 0);
    assert!(!state.memory.get_memory_bit(5).unwrap());
    assert_eq!(state.memory.get_memory_word(5).unwrap(), 0);
    let entry = operator("RESET_MEMORY", "process image cleared");
    assert_eq!(entries(&state), [entry]);
}

#[test]
fn reset_memory_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    load_demo(&state);
    start_engine(&app);
    force_unused_values(&state);
    let before = fingerprint_in_run(&state);

    let answer = reset_memory(app.state());

    assert!(!answer.ok);
    assert!(answer.data.is_none());
    assert_eq!(
        answer.error.as_deref(),
        Some("stop simulation before reset")
    );
    wait_for_next_scan(&state);
    assert_eq!(state.memory.run_state(), PlcRunState::Run);
    assert_eq!(entries(&state), []);
    assert_eq!(fingerprint_in_run(&state), before);
    assert!(stop_simulation(app.state()).ok);
}

#[test]
fn set_cycle_ms_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    // In the range, below it and above it.
    for (asked, taken) in [(50, 50), (1, 5), (1000, 100)] {
        let answer = set_cycle_ms(app.state(), asked);

        assert!(answer.ok, "{:?}", answer.error);
        assert_eq!(answer.data, Some(taken));
        assert_eq!(state.memory.cycle_ms(), taken);
    }
    let taken = ["50", "5", "100"].map(|detail| operator("SET_CYCLE_MS", detail));
    assert_eq!(entries(&state), taken);
}
