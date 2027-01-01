//! Start, stop, status and memory of the simulation.

use super::*;

#[derive(Debug, Serialize)]
pub struct SimStatus {
    pub running: bool,
    pub run_state: PlcRunState,
    pub cycle_ms: u32,
    pub scan_count: u64,
    pub last_scan_us: u64,
    pub program_hash: String,
    pub program_version: String,
    pub modbus_port: u16,
    pub modbus_enabled: bool,
    pub modbus_running: bool,
    pub modbus_error: String,
    pub fault_code: u16,
    pub fault_message: String,
}

/// Start PLC scan cycle simulation.
#[tauri::command]
pub fn start_simulation<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
) -> CommandResult<SimStatus> {
    if state.engine.is_running() {
        return CommandResult::coded(&crate::plc::engine::EngineError::AlreadyRunning);
    }
    match state.engine.start(app) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "START_SIMULATION",
                format!("cycle_ms={}", state.memory.cycle_ms()),
                state.memory.program_hash(),
            );
            CommandResult::ok(current_status(&state))
        }
        Err(e) => {
            state.audit.record(
                "operator",
                "START_SIMULATION_FAILED",
                e.to_string(),
                state.memory.program_hash(),
            );
            CommandResult::coded(&e)
        }
    }
}

/// Stop PLC scan cycle.
#[tauri::command]
pub fn stop_simulation(state: State<'_, AppState>) -> CommandResult<SimStatus> {
    state.engine.stop();
    state.audit.record(
        "operator",
        "STOP_SIMULATION",
        format!("scan_count={}", state.memory.scan_count()),
        state.memory.program_hash(),
    );
    // Brief wait for thread to notice — non-blocking from UI perspective
    CommandResult::ok(current_status(&state))
}

/// Full or compact process image snapshot.
#[tauri::command]
pub fn get_memory_snapshot(
    state: State<'_, AppState>,
    compact: Option<bool>,
) -> CommandResult<MemorySnapshot> {
    let snap = if compact.unwrap_or(true) {
        // Same compact image as scan events — R40–R42, I/Q/M head, diagnostics IR
        state.memory.snapshot_ui()
    } else {
        state.memory.snapshot()
    };
    CommandResult::ok(snap)
}

/// Runtime status for toolbar / SCADA diagnostics.
#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> CommandResult<SimStatus> {
    CommandResult::ok(current_status(&state))
}

/// Configure scan cycle (5–100 ms).
#[tauri::command]
pub fn set_cycle_ms(state: State<'_, AppState>, cycle_ms: u32) -> CommandResult<u32> {
    state.memory.set_cycle_ms(cycle_ms);
    let actual = state.memory.cycle_ms();
    state.audit.record(
        "operator",
        "SET_CYCLE_MS",
        format!("{actual}"),
        state.memory.program_hash(),
    );
    CommandResult::ok(actual)
}

/// Reset process image (I/O and registers).
#[tauri::command]
pub fn reset_memory(state: State<'_, AppState>) -> CommandResult<MemorySnapshot> {
    if state.engine.is_running() {
        return CommandResult::err("stop simulation before reset");
    }
    state.memory.reset_process_image();
    state.audit.record(
        "operator",
        "RESET_MEMORY",
        "process image cleared",
        state.memory.program_hash(),
    );
    CommandResult::ok(state.memory.snapshot_ui())
}

/// Active element IDs from last scan (for offline poll fallback).
#[tauri::command]
pub fn get_active_elements(state: State<'_, AppState>) -> CommandResult<Vec<String>> {
    CommandResult::ok(state.engine.last_active_elements())
}

// ─── Memory allocation ──────────────────────────────────────────────────────

#[tauri::command]
pub fn get_memory_config(
    state: State<'_, AppState>,
) -> CommandResult<crate::plc::memconfig::MemoryConfigInfo> {
    CommandResult::ok(state.mem_config.info())
}

#[tauri::command]
pub fn set_memory_config(
    state: State<'_, AppState>,
    config: crate::plc::memconfig::MemoryConfig,
) -> CommandResult<crate::plc::memconfig::MemoryConfigInfo> {
    match state.mem_config.set(config) {
        Ok(()) => {
            state.memory.show_allocated(
                config.inputs.max(config.outputs).max(config.markers),
                config.data16.max(config.internal16),
            );
            state.audit.record(
                "operator",
                "MEMORY_CONFIG_SET",
                format!(
                    "I={} Q={} M={} R16={} R32={} MR={} T={} C={}",
                    config.inputs,
                    config.outputs,
                    config.markers,
                    config.data16,
                    config.data32,
                    config.internal16,
                    config.timers,
                    config.counters
                ),
                state.memory.program_hash(),
            );
            CommandResult::ok(state.mem_config.info())
        }
        Err(e) => CommandResult::err(e),
    }
}
