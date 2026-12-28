//! What the window asks the simulated CPU for.

use super::ir::{Note, Probe};
use super::plant::{Picture, Plan, Problem};
use super::sim::{Action, Live, Reading, Status};
use crate::commands::{AppState, CommandResult};
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime, State};

fn answer<T: serde::Serialize>(result: Result<T, String>) -> CommandResult<T> {
    match result {
        Ok(data) => CommandResult::ok(data),
        Err(e) => CommandResult::err(e),
    }
}

fn record(state: &AppState, action: &str, detail: &str) {
    let hash = state.memory.program_hash();
    state
        .audit
        .record("operator", action, detail.to_string(), &hash);
}

/// Makes the program of a CPU of an import ready to run.
#[tauri::command]
pub async fn s7_load<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    cpu: usize,
) -> CommandResult<Status> {
    let handle = app.clone();
    let task = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mirror = state
            .tia
            .mirrored(&id)
            .map_err(|e| format!("{}: {}", e.code, e.message))?;
        state.s7.load(&mirror, &id, cpu)
    });
    let result = match task.await {
        Ok(result) => answer(result),
        Err(e) => CommandResult::err(format!("INTERNAL: {e}")),
    };
    if let Some(status) = &result.data {
        let detail = format!(
            "cpu={} blocks={} notes={}",
            status.cpu, status.blocks, status.notes
        );
        record(&handle.state::<AppState>(), "S7_LOAD", &detail);
    }
    result
}

#[tauri::command]
pub fn s7_unload(state: State<'_, AppState>) -> CommandResult<()> {
    state.s7.unload();
    CommandResult::ok(())
}

#[tauri::command]
pub fn s7_status(state: State<'_, AppState>) -> CommandResult<Status> {
    CommandResult::ok(state.s7.status())
}

/// What the simulator leaves out or does differently.
#[tauri::command]
pub fn s7_notes(state: State<'_, AppState>) -> CommandResult<Vec<Note>> {
    CommandResult::ok(state.s7.notes())
}

#[tauri::command]
pub fn s7_control(state: State<'_, AppState>, action: Action) -> CommandResult<Status> {
    let result = state.s7.control(action);
    if result.is_ok() && action != Action::Step {
        record(&state, "S7_CONTROL", &format!("{action:?}"));
    }
    answer(result)
}

#[tauri::command]
pub fn s7_settings(state: State<'_, AppState>, cycle_ms: i64, speed: f64) -> CommandResult<Status> {
    answer(state.s7.settings(cycle_ms, speed))
}

#[tauri::command]
pub fn s7_read(
    state: State<'_, AppState>,
    names: Vec<String>,
) -> CommandResult<Vec<Option<Reading>>> {
    answer(state.s7.read(&names))
}

#[tauri::command]
pub fn s7_write(state: State<'_, AppState>, name: String, value: String) -> CommandResult<()> {
    let result = state.s7.write(&name, &value);
    if result.is_ok() {
        record(&state, "S7_WRITE", &format!("{name} := {value}"));
    }
    answer(result)
}

/// Holds a variable at a value; without one it is let go.
#[tauri::command]
pub fn s7_force(
    state: State<'_, AppState>,
    name: String,
    value: Option<String>,
) -> CommandResult<Status> {
    let result = state.s7.force(&name, value.as_deref());
    if result.is_ok() {
        let text = value.map_or_else(|| "released".into(), |v| format!(":= {v}"));
        record(&state, "S7_FORCE", &format!("{name} {text}"));
    }
    answer(result)
}

#[tauri::command]
pub fn s7_release_all(state: State<'_, AppState>) -> CommandResult<Status> {
    record(&state, "S7_FORCE", "all released");
    answer(state.s7.release_all())
}

#[tauri::command]
pub fn s7_probes(state: State<'_, AppState>, item: usize) -> CommandResult<Vec<Probe>> {
    answer(state.s7.probes(item))
}

#[tauri::command]
pub fn s7_live(state: State<'_, AppState>, item: Option<usize>, way: usize) -> CommandResult<Live> {
    answer(state.s7.live(item, way))
}

/// Machines around the CPU from a file; none takes them away.
#[tauri::command]
pub fn s7_plant(state: State<'_, AppState>, plan: Option<Plan>) -> CommandResult<Vec<Problem>> {
    let name = plan
        .as_ref()
        .map_or_else(|| "none".into(), |p| p.name.clone());
    let result = state.s7.plant(plan);
    if result.is_ok() {
        record(&state, "S7_PLANT", &name);
    }
    answer(result)
}

#[tauri::command]
pub fn s7_plant_picture(state: State<'_, AppState>) -> CommandResult<Option<Picture>> {
    answer(state.s7.picture())
}

#[tauri::command]
pub fn s7_plant_launch(state: State<'_, AppState>) -> CommandResult<()> {
    record(&state, "S7_PLANT", "start");
    answer(state.s7.launch())
}

#[tauri::command]
pub fn s7_plant_carry(
    state: State<'_, AppState>,
    carrier: usize,
    track: usize,
    at: f64,
) -> CommandResult<()> {
    answer(state.s7.carry(carrier, track, at))
}

#[tauri::command]
pub fn s7_plant_trip(state: State<'_, AppState>, drive: usize, on: bool) -> CommandResult<()> {
    answer(state.s7.trip(drive, on))
}

/// The simulator belongs to the window and ends with it.
pub fn new() -> Arc<super::sim::Simulator> {
    super::sim::Simulator::new()
}
