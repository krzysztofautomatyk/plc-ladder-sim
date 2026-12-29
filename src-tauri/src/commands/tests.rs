//! Tests of the commands: the real functions of `commands.rs` on a real
//! `AppState`. No test reaches the log file of the user: the app of a test never
//! calls `AuditTrail::open` unless it gives it a folder of its own.

use super::*;
use crate::industrial_mcp::Workshop;
use crate::plc::memconfig::MemoryConfig;
use crate::plc::modbus::tests::{assert_gate_order, connect, free_port, transact, write_r0};
use crate::plc::modbus_map::{ModbusMap, WriteProtectMode};
use crate::plc::symbols::DataType;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::test::{mock_app, MockRuntime};
use tauri::Manager;

/// Commands that change the state of the simulator: each one leaves an entry and
/// has a test of the change.
const STATE_CHANGING: [&str; 39] = [
    "tia_add_access",
    "leave_windows",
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
    "set_force_value",
    "release_force_value",
    "release_all_forces",
    "set_symbols",
    "upsert_symbol",
    "remove_symbol",
    "start_modbus",
    "stop_modbus",
    "set_modbus_port",
    "set_modbus_write_enabled",
    "set_modbus_map",
    "start_mcp",
    "stop_mcp",
    "set_mcp_port",
    "add_mcp_client",
    "remove_mcp_client",
    "decide_mcp_proposal",
    "set_memory_config",
    "clear_logs",
    "install_update",
    "tia_export",
    "tia_create",
    "tia_import",
    "tia_decide",
];

/// The other commands: they read, export, or act on the window only.
const OTHER: [&str; 105] = [
    "s7_apply_set",
    "s7_set_back",
    "s7_set_approved",
    "export_for_ai",
    "s7_plant_launch",
    "tia_edit",
    "tia_revert",
    "s7_plant",
    "s7_plant_picture",
    "s7_ask",
    "s7_scene_offered",
    "s7_scene_close",
    "s7_scene_check",
    "s7_scene_imported",
    "s7_origins",
    "s7_signals",
    "s7_signal_map",
    "s7_effects",
    "s7_signal_confirmed",
    "s7_plant_carry",
    "s7_plant_trip",
    "s7_load",
    "s7_unload",
    "s7_status",
    "s7_notes",
    "s7_control",
    "s7_settings",
    "s7_read",
    "s7_write",
    "s7_force",
    "s7_release_all",
    "s7_probes",
    "s7_live",
    "tia_tools",
    "tia_mirror_table",
    "tia_mirror_base",
    "tia_take",
    "tia_interfaces",
    "tia_compare_online",
    "tia_mirror_cancel",
    "tia_mirror_search",
    "tia_mirror_problems",
    "tia_mirror_tags",
    "tia_mirror_panels",
    "tia_mirror_alarms",
    "save_workbook",
    "tia_mirror_calls",
    "tia_mirror_uses",
    "tia_pictures",
    "tia_gsd",
    "tia_save_gsd",
    "recent_files",
    "forget_recent_file",
    "pick_tia_project",
    "open_project_file",
    "write_project_file",
    "tia_side_by_side",
    "tia_mirror",
    "tia_mirror_index",
    "tia_mirror_item",
    "tia_compare",
    "tia_merge",
    "tia_open_created",
    "tia_default_folder",
    "tia_access",
    "check_program",
    "get_memory_snapshot",
    "get_status",
    "get_forces",
    "set_trace_points",
    "read_trace",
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
    "get_mcp_status",
    "test_mcp",
    "get_mcp_proposals",
    "get_app_info",
    "open_project_link",
    "save_text_file",
    "show_saved_file",
    "save_project_file",
    "load_project_file",
    "save_workspace_file",
    "load_workspace_file",
    "get_logs",
    "get_memory_config",
    "set_unsaved_changes",
    "discard_and_close",
    "check_update",
    "download_update",
    "tia_status",
    "tia_inspect",
    "tia_set_project",
    "tia_check",
    "tia_preview",
    "tia_requests",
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
            let name = element.strip_prefix("tia::").unwrap_or(element);
            let name = name.strip_prefix("s7::").unwrap_or(name);
            name.strip_prefix("commands::").unwrap_or_else(|| {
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
    let symbols = SymbolTable::new();
    let engine = PlcEngine::new(Arc::clone(&memory));
    let modbus = ModbusController::new(Arc::clone(&memory), ModbusMap::new(), Arc::clone(&audit));
    let mem_config = crate::plc::memconfig::MemoryConfigStore::new();
    let workshop = Workshop::new(
        Arc::clone(&engine),
        Arc::clone(&symbols),
        modbus.map(),
        Arc::clone(&mem_config),
        Arc::clone(&memory),
    );
    app.manage(AppState {
        s7: Arc::clone(&workshop.s7),
        tia: crate::tia::service::TiaService::new(),
        engine,
        mcp: McpController::new(
            Arc::clone(&memory),
            Arc::clone(&symbols),
            Arc::clone(&audit),
            workshop,
        ),
        modbus,
        audit,
        symbols,
        mem_config,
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
        siemens: None,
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
fn gate_command_and_writes_keep_their_order() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);

    assert_gate_order(
        port,
        &state.audit,
        "MODBUS_SET_WRITE_ENABLED",
        |allow| assert!(set_modbus_write_enabled(app.state(), allow).ok),
        || {
            state.modbus.stop();
        },
    );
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

// Every command that can refuse has a `_refusal_changes_nothing` test (or, for
// `start_modbus`, the busy port test). Eight commands cannot refuse:
//
// - `load_demo_program`: the program is fixed,
// - `stop_simulation`: takes no data and works when nothing runs,
// - `stop_modbus`: takes no data and works when no server runs,
// - `set_cycle_ms`: takes any number and clamps it to 5..100,
// - `set_symbols`: takes any table of tags,
// - `upsert_symbol`: takes any tag,
// - `set_modbus_write_enabled`: takes yes or no,
// - `clear_logs`: takes no data.
//
// The `START_SIMULATION_FAILED` branch has no test of the command: it runs only
// when the system cannot create the scan thread, which a command cannot force.
// The failure itself is tested in `plc/engine.rs`.
//
// A test starts a Modbus server only on a port from `free_port`: the default
// port may be in use by the application of the user.

#[test]
fn set_discrete_input_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = set_discrete_input(app.state(), 3, true);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data, Some(true));
    assert!(state.memory.get_discrete(3).unwrap());
    assert_eq!(entries(&state), [operator("SET_DISCRETE", "I3=true")]);
}

#[test]
fn set_discrete_input_refusal_changes_nothing() {
    assert_refused(
        |state| set_discrete_input(state, 4096, true),
        "address out of range in discrete_input: 4096",
    );
}

#[test]
fn set_modbus_port_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    let mut expected = fingerprint(&state);
    expected["modbus"]["port"] = port.into();

    // A stopped server: only the number changes.
    let answer = set_modbus_port(app.state(), port);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data.unwrap().port, port);
    assert_eq!(fingerprint(&state), expected);
    let first = operator("MODBUS_SET_PORT", &port.to_string());
    assert_eq!(entries(&state), std::slice::from_ref(&first));

    // A running server moves to the new port.
    state.modbus.start().unwrap();
    connect(port).unwrap();
    let new_port = free_port();

    let answer = set_modbus_port(app.state(), new_port);

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(status.running);
    assert_eq!(status.port, new_port);
    connect(new_port).unwrap();
    assert!(connect(port).is_err(), "old port still open");
    let second = operator("MODBUS_SET_PORT", &new_port.to_string());
    assert_eq!(entries(&state), [first, second]);
    state.modbus.stop();
}

#[test]
fn set_modbus_port_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    state.modbus.set_port(port).unwrap();
    state.modbus.start().unwrap();
    let mut client = connect(port).unwrap();
    let before = fingerprint(&state);

    let answer = set_modbus_port(app.state(), 0);

    let error = "port must be 1\u{2013}65535";
    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    assert_eq!(answer.error.as_deref(), Some(error));
    let entry = operator("MODBUS_SET_PORT_FAILED", error);
    assert_eq!(entries(&state), std::slice::from_ref(&entry));
    assert_eq!(fingerprint(&state), before);
    // Reading R0: the connection from before the refusal still works.
    let reply = transact(&mut client, &[0x03, 0, 0, 0, 1]).unwrap();
    assert_eq!(reply, [0x03, 2, 0, 0]);
    connect(port).unwrap();
    assert_eq!(entries(&state), [entry]);
    state.modbus.stop();
}

#[test]
fn start_modbus_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    state.modbus.set_port(port).unwrap();

    let answer = start_modbus(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(status.enabled && status.running);
    assert_eq!(status.port, port);
    connect(port).unwrap();
    let entry = operator("MODBUS_START", &format!("port={port}"));
    assert_eq!(entries(&state), [entry]);
    state.modbus.stop();
}

#[test]
fn start_modbus_on_a_busy_port_only_reports_the_error() {
    let app = app();
    let state = app.state::<AppState>();
    let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = holder.local_addr().unwrap().port();
    state.modbus.set_port(port).unwrap();
    let mut expected = fingerprint(&state);

    let answer = start_modbus(app.state());

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    let error = answer.error.unwrap();
    assert!(error.contains(&port.to_string()), "{error}");
    let entry = operator("MODBUS_START_FAILED", &error);
    assert_eq!(entries(&state), [entry]);
    let status = state.modbus.status();
    assert!(!status.enabled && !status.running);
    // The window shows the cause, so it is the one thing that stays.
    expected["modbus"]["last_error"] = error.into();
    assert_eq!(fingerprint(&state), expected);
}

#[test]
fn stop_modbus_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    state.modbus.set_port(port).unwrap();
    state.modbus.start().unwrap();
    connect(port).unwrap();

    let answer = stop_modbus(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(!status.enabled && !status.running);
    assert!(connect(port).is_err(), "port still open");
    let entry = operator("MODBUS_STOP", &format!("port={port}"));
    assert_eq!(entries(&state), std::slice::from_ref(&entry));

    // A stop of a stopped server leaves an entry too.
    assert!(stop_modbus(app.state()).ok);
    assert_eq!(entries(&state), [entry.clone(), entry]);
}

#[test]
fn set_modbus_write_enabled_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    for allow in [true, false] {
        let answer = set_modbus_write_enabled(app.state(), allow);

        assert!(answer.ok, "{:?}", answer.error);
        assert_eq!(answer.data.unwrap().write_enabled, allow);
        assert_eq!(state.modbus.status().write_enabled, allow);
    }
    let changes = ["true", "false"].map(|detail| operator("MODBUS_SET_WRITE_ENABLED", detail));
    assert_eq!(entries(&state), changes);
}

#[test]
fn set_modbus_map_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let mut map = state.modbus.map().snapshot();
    map.entries.truncate(2);
    map.write_protect_mode = WriteProtectMode::SilentDrop;
    let wanted = serde_json::to_value(&map).unwrap();

    let answer = set_modbus_map(app.state(), map);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(serde_json::to_value(answer.data.unwrap()).unwrap(), wanted);
    let saved = state.modbus.map().snapshot();
    assert_eq!(serde_json::to_value(saved).unwrap(), wanted);
    let entry = operator("MODBUS_SET_MAP", "entries=2 write_protect_mode=SilentDrop");
    assert_eq!(entries(&state), [entry]);
}

#[test]
fn set_modbus_map_refusal_changes_nothing() {
    // A map with a new mode, so that a partly stored one would show.
    let mut map = ModbusMap::new().snapshot();
    map.write_protect_mode = WriteProtectMode::SilentDrop;

    let mut bit_offset = map.clone();
    bit_offset.entries[0].plc_bit_offset = 16;
    assert_refused(
        |state| set_modbus_map(state, bit_offset),
        "entry[0] id=map_i0: plc_bit_offset 16 out of range 0\u{2013}15",
    );

    let mut twice = map;
    let mut copy = twice.entries[0].clone();
    copy.id = "copy".into();
    twice.entries = vec![twice.entries[0].clone(), copy];
    assert_refused(
        |state| set_modbus_map(state, twice),
        "overlapping Modbus bit mapping on Discrete:0",
    );
}

/// An allocation in which all eight numbers differ.
fn allocation() -> MemoryConfig {
    MemoryConfig {
        inputs: 1,
        outputs: 2,
        markers: 3,
        data16: 4,
        data32: 5,
        internal16: 6,
        timers: 7,
        counters: 8,
    }
}

#[test]
fn set_memory_config_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    let answer = set_memory_config(app.state(), allocation());

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data.unwrap().config, allocation());
    assert_eq!(state.mem_config.get(), allocation());
    let entry = operator("MEMORY_CONFIG_SET", "I=1 Q=2 M=3 R16=4 R32=5 MR=6 T=7 C=8");
    assert_eq!(entries(&state), [entry]);
}

#[test]
fn set_memory_config_refusal_changes_nothing() {
    let over = MemoryConfig {
        markers: 4097,
        ..allocation()
    };
    assert_refused(
        |state| set_memory_config(state, over),
        "markers 4097 exceeds maximum 4096",
    );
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

#[test]
fn exported_audit_report_answers_with_its_own_entry() {
    let app = app();
    let state = app.state::<AppState>();
    assert!(set_coil(app.state(), 5, true).ok);

    let answer = export_audit_report(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let report = answer.data.unwrap();
    let export = operator("EXPORT_AUDIT", "entries=1 valid=true");
    let last = report.entries.last().unwrap();
    assert_eq!(
        (&last.actor, &last.action, &last.detail),
        (&export.0, &export.1, &export.2)
    );
    assert_eq!(report.entry_count, 2);
    assert_eq!(report.entries.len(), 2);
    assert_eq!(entries(&state), [operator("SET_COIL", "Q5=true"), export]);
}

#[test]
fn mcp_commands_change_the_server_and_are_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let dir = std::env::temp_dir().join(format!("plc-mcp-{}", uuid::Uuid::new_v4()));
    state.mcp.open(dir.join("mcp_config.json"));
    let port = free_port();
    let all = || vec!["*".to_string()];

    assert!(!start_mcp(app.state()).ok);
    assert!(!set_mcp_port(app.state(), 0).ok);
    assert_eq!(set_mcp_port(app.state(), port).data.unwrap().port, port);
    let added = add_mcp_client(app.state(), "claude".into(), Role::Viewer, all(), 30);
    let token = added.data.unwrap().token;
    assert!(!add_mcp_client(app.state(), "claude".into(), Role::Viewer, all(), 30).ok);
    assert!(start_mcp(app.state()).data.unwrap().running);
    assert!(get_mcp_status(app.state()).data.unwrap().running);
    assert_eq!(test_mcp(app.state(), Some(token)).data.unwrap().len(), 8);
    assert!(!stop_mcp(app.state()).data.unwrap().running);
    assert!(!remove_mcp_client(app.state(), "nobody".into()).ok);
    let left = remove_mcp_client(app.state(), "claude".into())
        .data
        .unwrap();
    assert!(serde_json::to_value(&left).unwrap()["clients"] == serde_json::json!([]));
    std::fs::remove_dir_all(&dir).unwrap();

    let own: Vec<String> = entries(&state)
        .into_iter()
        .filter(|(actor, _, _)| actor == "operator")
        .map(|(_, action, _)| action)
        .collect();
    let expected = [
        "MCP_START_FAILED",
        "MCP_SET_PORT",
        "MCP_ADD_CLIENT",
        "MCP_START",
        "MCP_TEST",
        "MCP_STOP",
        "MCP_REMOVE_CLIENT",
    ];
    assert_eq!(own, expected);
}

#[test]
fn install_update_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let guard = app.state::<CloseGuard>();

    let done = install_with(&guard, &state, "1.0.0", Some("2.0.0".into()), || Ok(()));

    assert_eq!(done, Ok(()));
    assert_eq!(
        entries(&state),
        [operator("UPDATE_INSTALL", "from=1.0.0 to=2.0.0")]
    );
}

#[test]
fn failed_update_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let guard = app.state::<CloseGuard>();

    let done = install_with(&guard, &state, "1.0.0", Some("2.0.0".into()), || {
        Err("no rights".into())
    });

    assert_eq!(done, Err("no rights".into()));
    assert_eq!(
        entries(&state).last(),
        Some(&("system".into(), "UPDATE_FAILED".into(), "no rights".into()))
    );
}

#[test]
fn install_update_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    let guard = app.state::<CloseGuard>();
    let before = fingerprint(&state);
    let never = || -> Result<(), String> { panic!("the installer must not start") };

    assert!(install_with(&guard, &state, "1.0.0", None, never).is_err());
    guard.set_unsaved(true);
    assert!(install_with(&guard, &state, "1.0.0", Some("2.0.0".into()), never).is_err());

    assert_eq!(entries(&state), []);
    assert_eq!(fingerprint(&state), before);
}

/// Every attempt to change TIA Portal is in the log, also one that fails, and so is
/// what the user answers to an AI client.
#[test]
fn transfers_to_tia_portal_leave_an_entry() {
    use crate::tia::commands::{tia_create, tia_decide, tia_export, tia_import};
    use crate::tia::model::Project;
    use crate::tia::service::{CpuRef, Direction, NewTiaProject};
    let app = app();
    let handle = || app.handle().clone();
    // No TIA Portal has this version, so nothing outside is touched.
    let cpu = CpuRef {
        process_id: 1,
        version: 99,
        cpu: "PLC_1".into(),
    };
    let new = NewTiaProject {
        version: 99,
        folder: String::new(),
        name: "X".into(),
        cpu: "PLC_1".into(),
        order: "Y".into(),
    };
    let state = app.state::<AppState>();
    let last = || {
        let entry = state.audit.entries().last().cloned().unwrap();
        (entry.action, entry.detail)
    };
    let wait = tauri::async_runtime::block_on::<
        std::pin::Pin<Box<dyn std::future::Future<Output = CommandResult<serde_json::Value>>>>,
    >;
    let export = tia_export(
        handle(),
        Project::default(),
        cpu.clone(),
        "plan".into(),
        true,
        true,
    );
    assert!(!wait(Box::pin(export)).ok);
    assert_eq!(last().0, "TIA_EXPORT_FAILED");
    assert!(!wait(Box::pin(tia_create(handle(), Project::default(), new))).ok);
    assert_eq!(last().0, "TIA_CREATE_FAILED");
    assert!(!wait(Box::pin(tia_import(handle(), cpu.clone(), false))).ok);
    assert_eq!(last().0, "TIA_IMPORT_FAILED");

    let ask = || {
        let (title, text) = ("t".to_string(), "s".to_string());
        state
            .tia
            .ask("claude", Direction::ToTia, cpu.clone(), title, text)
    };
    let id = ask();
    assert!(tia_decide(app.state(), id.clone(), false, "nie".into()).ok);
    assert_eq!(last(), ("TIA_REQUEST_REJECTED".into(), id.clone()));
    // Decided once: a second answer is refused and leaves nothing.
    let entries = state.audit.entries().len();
    assert!(!tia_decide(app.state(), id, true, String::new()).ok);
    assert_eq!(state.audit.entries().len(), entries);
    let id = ask();
    assert!(tia_decide(app.state(), id.clone(), true, String::new()).ok);
    assert_eq!(last(), ("TIA_REQUEST_DONE".into(), id));
}

#[test]
fn windows_is_left_only_without_unsaved_edits() {
    use crate::tia::access::Leave;
    use crate::tia::commands::leave_with;
    let app = app();
    let (state, guard) = (app.state::<AppState>(), app.state::<CloseGuard>());
    let last = || state.audit.entries().last().cloned().unwrap().action;
    guard.set_unsaved(true);
    let never = |_| panic!("the computer would restart");
    assert!(leave_with(&state, &guard, Leave::Restart, never).is_err());
    guard.set_unsaved(false);
    leave_with(&state, &guard, Leave::Restart, |how| {
        assert_eq!(how, Leave::Restart);
        Ok(())
    })
    .unwrap();
    assert_eq!(last(), "LEAVE_WINDOWS");
    assert!(leave_with(&state, &guard, Leave::SignOut, |_| Err("no".into())).is_err());
    assert_eq!(last(), "LEAVE_WINDOWS_FAILED");
}
