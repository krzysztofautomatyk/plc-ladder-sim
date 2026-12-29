//! What the window asks the simulated CPU for.

use super::effects::{self, Effects};
use super::ir::{Note, Probe};
use super::plant::{Picture, Plan, Problem};
use super::scene::{self, Texts};
use super::signals::{self, Mapped, Signal};
use super::sim::{Action, Live, Reading, Said, Status};
use crate::commands::{AppState, CommandResult};
use crate::tia::service::Offered;
use crate::tia::trace::{self, Origin};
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

#[tauri::command(async)]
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

/// What conditions say, for the drawing and the list of signals; `why` adds what is missing.
#[tauri::command(async)]
pub fn s7_ask(
    state: State<'_, AppState>,
    conditions: Vec<String>,
    why: bool,
) -> CommandResult<Vec<Said>> {
    answer(state.s7.ask(&conditions, why))
}

/// The scene of an MCP client that waits for this project, if there is one.
#[tauri::command]
pub fn s7_scene_offered(
    state: State<'_, AppState>,
    project: String,
    plant: String,
    hmi: String,
) -> CommandResult<Option<Offered>> {
    let mine = Texts { plant, hmi };
    CommandResult::ok(state.tia.offered_scene(&project, &mine))
}

/// The window has taken up the scene of a client, or the user does not want it.
#[tauri::command]
pub fn s7_scene_close(
    state: State<'_, AppState>,
    project: String,
    to: String,
    taken: bool,
) -> CommandResult<bool> {
    let known = state.tia.close_scene(&project, &to, taken);
    if known {
        let action = if taken {
            "S7_SCENE_TAKEN"
        } else {
            "S7_SCENE_REJECTED"
        };
        record(&state, action, &to);
    }
    CommandResult::ok(known)
}

/// Whether the scene of a file can be used at all; asked before it takes the place of another.
#[tauri::command]
pub fn s7_scene_check(plant: String, hmi: String) -> CommandResult<()> {
    answer(scene::verify(&Texts { plant, hmi }).map(drop))
}

/// The user has taken up the scene of a file.
#[tauri::command]
pub fn s7_scene_imported(
    state: State<'_, AppState>,
    file: String,
    plant: String,
    hmi: String,
) -> CommandResult<()> {
    let texts = Texts { plant, hmi };
    let plan = match scene::verify(&texts) {
        Ok(plan) => plan.unwrap_or_default(),
        Err(e) => return CommandResult::err(e),
    };
    let (all, safety) = plan.assumed();
    let file: String = file.chars().filter(|c| !c.is_control()).take(200).collect();
    let detail = format!(
        "file={file} revision={} assumed={all} safety={safety}",
        texts.revision()
    );
    record(&state, "S7_SCENE_IMPORT", &detail);
    CommandResult::ok(())
}

/// Where the program sets a variable, for the question why nothing moves.
#[tauri::command]
pub async fn s7_origins<R: Runtime>(app: AppHandle<R>, name: String) -> CommandResult<Origin> {
    let task = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let status = state.s7.status();
        if status.mirror.is_empty() {
            return Err("S7_NOT_LOADED: no program is loaded".to_string());
        }
        let mirror = state
            .tia
            .mirrored(&status.mirror)
            .map_err(|e| format!("{}: {}", e.code, e.message))?;
        let cpu = mirror.cpus.iter().find(|c| c.name == status.cpu);
        let cpu = cpu.or(mirror.cpus.first());
        Ok(trace::origins(cpu.ok_or("S7_NO_CPU")?, &name))
    });
    match task.await {
        Ok(result) => answer(result),
        Err(e) => CommandResult::err(format!("INTERNAL: {e}")),
    }
}

/// Work on the import apart from the window, which may take a moment.
async fn beside<R: Runtime, T: Send + 'static>(
    app: AppHandle<R>,
    work: impl FnOnce(&AppState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let task = tauri::async_runtime::spawn_blocking(move || work(&app.state::<AppState>()));
    task.await.map_err(|e| format!("INTERNAL: {e}"))?
}

/// Every input and output of the program, with its module and what is known about safety.
#[tauri::command]
pub async fn s7_signals<R: Runtime>(app: AppHandle<R>, id: String) -> CommandResult<Vec<Signal>> {
    let work = move |state: &AppState| {
        let mirror = state.tia.mirrored(&id);
        let mirror = mirror.map_err(|e| format!("{}: {}", e.code, e.message))?;
        Ok(signals::inventory(&mirror, 0))
    };
    answer(beside(app, work).await)
}

/// The drawing with all signals on their map; the window saves it if the user wants it.
#[tauri::command]
pub async fn s7_signal_map<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    hmi: String,
) -> CommandResult<Mapped> {
    let work = move |state: &AppState| {
        let mirror = state.tia.mirrored(&id);
        let mirror = mirror.map_err(|e| format!("{}: {}", e.code, e.message))?;
        let all = signals::inventory(&mirror, 0);
        let plant = String::new();
        signals::map(&mirror, &all, &Texts { plant, hmi })
    };
    answer(beside(app, work).await)
}

/// Which drives lose their torque with every contact of the safety circuit, on a copy.
#[tauri::command]
pub async fn s7_effects<R: Runtime>(app: AppHandle<R>) -> CommandResult<Effects> {
    let work = |state: &AppState| effects::effects(state.s7.twin()?);
    answer(beside(app, work).await)
}

/// The user says of a signal that it is about safety, or takes that back.
#[tauri::command]
pub fn s7_signal_confirmed(
    state: State<'_, AppState>,
    names: Vec<String>,
    yes: bool,
) -> CommandResult<()> {
    let clean = |n: &String| n.chars().filter(|c| !c.is_control()).take(200).collect();
    let text: Vec<String> = names.iter().take(20).map(clean).collect();
    let detail = format!("{} confirmed={yes}", text.join(", "));
    record(&state, "S7_SAFETY_SIGNAL", &detail);
    CommandResult::ok(())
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
