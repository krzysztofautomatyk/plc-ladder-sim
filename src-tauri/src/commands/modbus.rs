//! The Modbus server and its map.

use super::*;

// ─── Modbus control & map ───────────────────────────────────────────────────

#[tauri::command]
pub fn get_modbus_status(state: State<'_, AppState>) -> CommandResult<ModbusStatus> {
    CommandResult::ok(state.modbus.status())
}

// The three lifecycle commands wait for the server thread, so they run off the
// main thread (`async`) and never freeze the window.
#[tauri::command(async)]
pub fn start_modbus(state: State<'_, AppState>) -> CommandResult<ModbusStatus> {
    waiting(|| {
        // Inside, not after: the entry has to stand before the first write of a client.
        let started = state.modbus.start_and_record(|port| {
            state.audit.record(
                "operator",
                "MODBUS_START",
                format!("port={port}"),
                state.memory.program_hash(),
            );
        });
        match started {
            Ok(st) => CommandResult::ok(st),
            Err(e) => {
                state.audit.record(
                    "operator",
                    "MODBUS_START_FAILED",
                    e.clone(),
                    state.memory.program_hash(),
                );
                CommandResult::err(e)
            }
        }
    })
}

#[tauri::command(async)]
pub fn stop_modbus(state: State<'_, AppState>) -> CommandResult<ModbusStatus> {
    waiting(|| {
        let st = state.modbus.stop();
        state.audit.record(
            "operator",
            "MODBUS_STOP",
            format!("port={}", st.port),
            state.memory.program_hash(),
        );
        CommandResult::ok(st)
    })
}

#[tauri::command(async)]
pub fn set_modbus_port(state: State<'_, AppState>, port: u16) -> CommandResult<ModbusStatus> {
    waiting(|| {
        let before = state.modbus.status();
        // Inside, not after, as in `start_modbus`.
        let changed = state.modbus.set_port_and_record(port, || {
            state.audit.record(
                "operator",
                "MODBUS_SET_PORT",
                format!("{port}"),
                state.memory.program_hash(),
            );
        });
        match changed {
            Ok(()) => CommandResult::ok(state.modbus.status()),
            Err(e) => {
                if before.running && !state.modbus.status().running {
                    state.audit.record(
                        "operator",
                        "MODBUS_STOP",
                        format!("port={}", before.port),
                        state.memory.program_hash(),
                    );
                }
                state.audit.record(
                    "operator",
                    "MODBUS_SET_PORT_FAILED",
                    e.clone(),
                    state.memory.program_hash(),
                );
                CommandResult::err(e)
            }
        }
    })
}

#[tauri::command]
pub fn set_modbus_write_enabled(
    state: State<'_, AppState>,
    allow: bool,
) -> CommandResult<ModbusStatus> {
    let switched = state.modbus.set_write_enabled(allow, || {
        state.audit.record(
            "operator",
            "MODBUS_SET_WRITE_ENABLED",
            format!("{allow}"),
            state.memory.program_hash(),
        );
    });
    match switched {
        Ok(()) => CommandResult::ok(state.modbus.status()),
        Err(e) => CommandResult::err(e),
    }
}

#[tauri::command]
pub fn get_modbus_map(state: State<'_, AppState>) -> CommandResult<ModbusMapSnapshot> {
    CommandResult::ok(state.modbus.map().snapshot())
}

#[tauri::command]
pub fn set_modbus_map(
    state: State<'_, AppState>,
    map: ModbusMapSnapshot,
) -> CommandResult<ModbusMapSnapshot> {
    let n = map.entries.len();
    let identity = map.identity_fallback;
    if let Err(e) = state.modbus.map().set_all(map) {
        return CommandResult::err(e);
    }
    state.audit.record(
        "operator",
        "MODBUS_SET_MAP",
        format!("entries={n} identity_fallback={identity}"),
        state.memory.program_hash(),
    );
    CommandResult::ok(state.modbus.map().snapshot())
}
