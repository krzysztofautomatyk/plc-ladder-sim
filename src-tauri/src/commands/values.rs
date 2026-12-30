//! Writing and forcing values, and the trace.

use super::*;

/// Force discrete input (simulated field sensor) from UI.
#[tauri::command]
pub fn set_discrete_input(
    state: State<'_, AppState>,
    address: u16,
    value: bool,
) -> CommandResult<bool> {
    match state.memory.set_discrete(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_DISCRETE",
                format!("{}={value}", address_text(MemArea::Discrete, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force coil (manual override / HMI).
#[tauri::command]
pub fn set_coil(state: State<'_, AppState>, address: u16, value: bool) -> CommandResult<bool> {
    match state.memory.set_coil(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_COIL",
                format!("{}={value}", address_text(MemArea::Coil, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Write holding register from UI.
#[tauri::command]
pub fn set_holding_register(
    state: State<'_, AppState>,
    address: u16,
    value: u16,
) -> CommandResult<u16> {
    match state.memory.set_holding(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_HOLDING",
                format!("{}={value}", address_text(MemArea::Holding, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force an internal marker bit (M) — ladder-only working memory.
#[tauri::command]
pub fn set_memory_bit(
    state: State<'_, AppState>,
    address: u16,
    value: bool,
) -> CommandResult<bool> {
    match state.memory.set_memory_bit(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_MEMORY_BIT",
                format!("{}={value}", address_text(MemArea::MemoryBit, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force an internal memory register (MR) — ladder-only working memory.
#[tauri::command]
pub fn set_memory_word(state: State<'_, AppState>, address: u16, value: u16) -> CommandResult<u16> {
    match state.memory.set_memory_word(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_MEMORY_WORD",
                format!("{}={value}", address_text(MemArea::MemoryWord, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force a point in Force Mode. It overrides reads (scan, UI, Modbus) until
/// released; the underlying value is kept.
#[tauri::command]
pub fn set_force_value(
    state: State<'_, AppState>,
    area: MemArea,
    index: u16,
    bit: Option<u8>,
    value: u16,
) -> CommandResult<ForceRecord> {
    match state.memory.set_force(area, index, bit, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_FORCE",
                format!("{}={value}", force_text(area, index, bit)),
                state.memory.program_hash(),
            );
            CommandResult::ok(ForceRecord {
                area,
                index,
                bit,
                value,
            })
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Release one active force.
#[tauri::command]
pub fn release_force_value(
    state: State<'_, AppState>,
    area: MemArea,
    index: u16,
    bit: Option<u8>,
) -> CommandResult<bool> {
    let released = state.memory.release_force(area, index, bit);
    if released {
        state.audit.record(
            "operator",
            "RELEASE_FORCE",
            force_text(area, index, bit),
            state.memory.program_hash(),
        );
    }
    CommandResult::ok(released)
}

/// Release every active force.
#[tauri::command]
pub fn release_all_forces(state: State<'_, AppState>) -> CommandResult<usize> {
    let removed = state.memory.release_all_forces();
    state.audit.record(
        "operator",
        "RELEASE_ALL_FORCES",
        format!("removed={removed}"),
        state.memory.program_hash(),
    );
    CommandResult::ok(removed)
}

/// Active forces, sorted by area and address.
#[tauri::command]
pub fn get_forces(state: State<'_, AppState>) -> CommandResult<Vec<ForceRecord>> {
    CommandResult::ok(state.memory.forces())
}

/// Choose the signals of the time chart; an empty list ends the recording. It
/// only reads the process image, so there is no audit entry.
#[tauri::command]
pub fn set_trace_points(state: State<'_, AppState>, points: Vec<TracePoint>) -> CommandResult<u64> {
    match state.engine.trace.choose(&state.memory, points) {
        Ok(id) => CommandResult::ok(id),
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Samples of the time chart from number `from` on.
#[tauri::command]
pub fn read_trace(state: State<'_, AppState>, from: u64) -> CommandResult<TraceRead> {
    CommandResult::ok(state.engine.trace.read(from))
}

/// The forces that the end of a run has released, for the audit trail.
pub(crate) fn forces_text(forces: &[ForceRecord]) -> String {
    let all: Vec<String> = forces
        .iter()
        .map(|f| format!("{}={}", force_text(f.area, f.index, f.bit), f.value))
        .collect();
    format!("{} (RUN ended)", all.join(" "))
}

fn force_text(area: MemArea, index: u16, bit: Option<u8>) -> String {
    match bit {
        Some(b) => format!("{}.{b}", address_text(area, index)),
        None => address_text(area, index),
    }
}
