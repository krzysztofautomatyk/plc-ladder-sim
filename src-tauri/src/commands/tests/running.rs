//! Start, stop, reset and settings of the simulation.

use super::*;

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
    assert_eq!(answer.fault.map(|f| f.code), Some("ALREADY_RUNNING"));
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
