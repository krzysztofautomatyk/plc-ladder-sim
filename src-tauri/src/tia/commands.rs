//! What the window asks for. An error starts with its code: `AUTH_DENIED: ...`.

use super::access::{self, Access, Leave};
use super::bridge::TiaError;
use super::document::{self, Document, Wanted};
use super::find::{Hit, Problem};
use super::mirror::{Draft, Item, Mirror, Table};
use super::model::{Finding, Project};
use super::pictures::{GsdFacts, Picture};
use super::refs::{Call, Use};
use super::service::{
    Archived, CpuRef, Differences, Interface, NewTiaProject, Origin, Preview, Request, Scope,
    TiaService, ToolsDone,
};
use super::sync::Side;
use crate::close_guard::CloseGuard;
use crate::commands::{AppState, CommandResult};
use crate::desktop;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

/// Tells the window what the worker is doing.
pub const STAGE_EVENT: &str = "tia://stage";

/// Runs a step off the threads of the window: TIA Portal can take minutes, or wait
/// for an answer of the user.
async fn run<R: Runtime, T: Serialize + Send + 'static>(
    app: AppHandle<R>,
    work: impl FnOnce(&TiaService, &dyn Fn(&str)) -> Result<T, TiaError> + Send + 'static,
) -> CommandResult<T> {
    let service = Arc::clone(&app.state::<AppState>().tia);
    let task = tauri::async_runtime::spawn_blocking(move || {
        work(&service, &|stage| {
            // A window that is gone needs no progress.
            let _ = app.emit(STAGE_EVENT, stage);
        })
    });
    match task.await {
        Ok(Ok(data)) => CommandResult::ok(data),
        Ok(Err(e)) => CommandResult::err(format!("{}: {}", e.code, e.message)),
        Err(e) => CommandResult::err(format!("INTERNAL: {e}")),
    }
}

fn record(state: &AppState, action: &str, detail: String) {
    let hash = state.memory.program_hash();
    state.audit.record("operator", action, detail, &hash);
}

/// Installed versions and running portals.
#[tauri::command]
pub async fn tia_status<R: Runtime>(app: AppHandle<R>) -> CommandResult<Value> {
    run(app, |tia, _| tia.status()).await
}

#[tauri::command]
pub async fn tia_inspect<R: Runtime>(
    app: AppHandle<R>,
    process_id: u32,
    version: u32,
) -> CommandResult<Value> {
    run(app, move |tia, stage| {
        tia.inspect(process_id, version, stage)
    })
    .await
}

/// The project in the window, for the MCP server; none if it is not for Siemens.
#[tauri::command]
pub fn tia_set_project(state: State<'_, AppState>, project: Option<Project>) -> CommandResult<()> {
    state.tia.set_project(project);
    CommandResult::ok(())
}

/// What would stop a transfer, without TIA Portal.
#[tauri::command]
pub fn tia_check(state: State<'_, AppState>, project: Project) -> CommandResult<Vec<Finding>> {
    CommandResult::ok(state.tia.check(&project))
}

#[tauri::command]
pub async fn tia_preview<R: Runtime>(
    app: AppHandle<R>,
    project: Project,
    target: CpuRef,
) -> CommandResult<Preview> {
    run(app, move |tia, stage| tia.preview(&project, &target, stage)).await
}

/// Writes the project into the open project of TIA Portal, as the preview with
/// this hash has shown it.
#[tauri::command]
pub async fn tia_export<R: Runtime>(
    app: AppHandle<R>,
    project: Project,
    target: CpuRef,
    hash: String,
    save: bool,
    keep_old: bool,
) -> CommandResult<Value> {
    let handle = app.clone();
    let what = format!(
        "project={} cpu={} backup={keep_old} plan={hash}",
        project.name, target.cpu
    );
    let work = move |tia: &TiaService, stage: &dyn Fn(&str)| {
        tia.apply(&project, &target, &hash, save, keep_old, stage)
    };
    let result = run(app, work).await;
    log_transfer(&handle, "TIA_EXPORT", &what, &result);
    result
}

#[tauri::command]
pub async fn tia_create<R: Runtime>(
    app: AppHandle<R>,
    project: Project,
    target: NewTiaProject,
) -> CommandResult<Value> {
    let handle = app.clone();
    let what = format!(
        "project={} new={} cpu={}",
        project.name, target.name, target.order
    );
    let work = move |tia: &TiaService, stage: &dyn Fn(&str)| tia.create(&project, &target, stage);
    let result = run(app, work).await;
    log_transfer(&handle, "TIA_CREATE", &what, &result);
    result
}

fn log_transfer<R: Runtime>(
    app: &AppHandle<R>,
    action: &str,
    what: &str,
    result: &CommandResult<Value>,
) {
    let state = app.state::<AppState>();
    let count = |key: &str| {
        let value = result.data.as_ref().and_then(|d| d.get(key));
        value.and_then(Value::as_u64).unwrap_or_default()
    };
    match &result.error {
        None => record(
            &state,
            action,
            format!(
                "{what} errors={} warnings={}",
                count("errors"),
                count("warnings")
            ),
        ),
        Some(e) => record(&state, &format!("{action}_FAILED"), format!("{what} {e}")),
    }
}

/// Reads the whole program of a CPU. The window decides what to do with it.
#[tauri::command]
pub async fn tia_import<R: Runtime>(
    app: AppHandle<R>,
    target: CpuRef,
    compile: bool,
) -> CommandResult<Value> {
    let handle = app.clone();
    let what = format!("cpu={} compile={compile}", target.cpu);
    let work = move |tia: &TiaService, stage: &dyn Fn(&str)| {
        let found = tia.pull(&target, compile, stage)?;
        Ok(json!({
            "project": found.project, "findings": found.findings.0, "networks": found.networks,
            "kept": found.kept, "uncompiled": found.uncompiled,
        }))
    };
    let result = run(app, work).await;
    log_transfer(&handle, "TIA_IMPORT", &what, &result);
    result
}

/// Reads a whole project: devices, networks and the blocks of all languages.
#[tauri::command]
pub async fn tia_mirror<R: Runtime>(
    app: AppHandle<R>,
    origin: Origin,
    scope: Scope,
) -> CommandResult<Archived> {
    let handle = app.clone();
    let result = run(app, move |tia, stage| tia.mirror(&origin, &scope, stage)).await;
    let state = handle.state::<AppState>();
    match (&result.data, &result.error) {
        (Some(found), _) => {
            let items: usize = found.mirror.cpus.iter().map(|c| c.items.len()).sum();
            let detail = format!(
                "project={} items={items} id={}",
                found.mirror.name, found.id
            );
            record(&state, "TIA_MIRROR", detail);
        }
        (_, error) => record(
            &state,
            "TIA_MIRROR_FAILED",
            error.clone().unwrap_or_default(),
        ),
    }
    result
}

#[tauri::command]
pub async fn tia_mirror_index<R: Runtime>(app: AppHandle<R>, id: String) -> CommandResult<Mirror> {
    run(app, move |tia, _| tia.mirror_index(&id)).await
}

#[tauri::command]
pub async fn tia_mirror_item<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    item: usize,
) -> CommandResult<Item> {
    run(app, move |tia, _| tia.mirror_item(&id, item)).await
}

/// An edited import, and what the simulator thinks of the block.
#[derive(Debug, Serialize)]
pub struct Edited {
    pub archived: Archived,
    pub item: usize,
    pub notes: Vec<crate::s7::ir::Note>,
}

fn edited(tia: &TiaService, (archived, item): (Archived, usize)) -> Result<Edited, TiaError> {
    let mirror = tia.mirrored(&archived.id)?;
    let cpu = mirror
        .cpus
        .iter()
        .find(|c| c.items.iter().any(|i| i.id == item));
    let notes = cpu.map(|cpu| crate::s7::build::build(&mirror, cpu).notes);
    let notes = notes
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.item == item);
    Ok(Edited {
        notes: notes.collect(),
        archived,
        item,
    })
}

/// Takes over a block from the editor. The project in TIA Portal stays as it is.
#[tauri::command]
pub async fn tia_edit<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    draft: Draft,
) -> CommandResult<Edited> {
    let name = draft.name.clone();
    let handle = app.clone();
    let result = run(app, move |tia, _| edited(tia, tia.edit(&id, draft)?)).await;
    if result.ok {
        record(&handle.state::<AppState>(), "TIA_EDIT_BLOCK", name);
    }
    result
}

/// Goes back to the block as TIA Portal has it, or removes one that was made here.
#[tauri::command]
pub async fn tia_revert<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    item: usize,
) -> CommandResult<Edited> {
    let handle = app.clone();
    let result = run(app, move |tia, _| edited(tia, tia.revert(&id, item)?)).await;
    if result.ok {
        record(
            &handle.state::<AppState>(),
            "TIA_REVERT_BLOCK",
            format!("item={item}"),
        );
    }
    result
}

/// The program as one text for an AI chat: that of the editor, and the import beside it.
#[tauri::command]
pub async fn export_for_ai<R: Runtime>(
    app: AppHandle<R>,
    project: Project,
    siemens: bool,
    mirror: Option<String>,
    wanted: Wanted,
) -> CommandResult<Document> {
    let map = app.state::<AppState>().modbus.map().snapshot();
    let handle = app.clone();
    let result = run(app, move |tia, _| {
        let mirror = mirror.map(|id| tia.mirrored(&id)).transpose()?;
        document::write(&project, siemens, &map, mirror.as_deref(), &wanted)
            .map_err(|e| TiaError::new("NO_BLOCK", e))
    })
    .await;
    if let Some(document) = &result.data {
        let detail = format!("blocks={} bytes={}", document.blocks, document.text.len());
        record(&handle.state::<AppState>(), "EXPORT_FOR_AI", detail);
    }
    result
}

/// Asks a reading of a whole project to stop.
#[tauri::command]
pub fn tia_mirror_cancel(state: State<'_, AppState>) -> CommandResult<bool> {
    CommandResult::ok(state.tia.cancel())
}

#[tauri::command]
pub async fn tia_mirror_search<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    wanted: String,
    language: String,
) -> CommandResult<Vec<Hit>> {
    run(app, move |tia, _| tia.search(&id, &wanted, &language)).await
}

/// What looks wrong in the program of an import.
#[tauri::command]
pub async fn tia_mirror_problems<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> CommandResult<Vec<Problem>> {
    run(app, move |tia, _| tia.problems(&id)).await
}

#[tauri::command]
pub async fn tia_mirror_tags<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> CommandResult<Vec<Item>> {
    run(app, move |tia, _| tia.plc_tags(&id)).await
}

/// Tags and screens of the panels that show an operand of the program.
#[tauri::command]
pub async fn tia_mirror_panels<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    operand: String,
) -> CommandResult<Vec<Hit>> {
    run(app, move |tia, _| tia.on_panels(&id, &operand)).await
}

/// Adds the alarms of a panel from a workbook that the user chooses.
#[tauri::command]
pub async fn tia_mirror_alarms<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    panel: String,
) -> CommandResult<Option<Archived>> {
    let data = match crate::files::pick_workbook(&app).await {
        Ok(Some(data)) => data,
        Ok(None) => return CommandResult::ok(None),
        Err(e) => return CommandResult::err(e),
    };
    run(app, move |tia, _| {
        tia.add_alarms(&id, &panel, &data).map(Some)
    })
    .await
}

/// Lets TIA Portal read or write several things. Files need a folder, which is asked for.
#[tauri::command]
pub async fn tia_tools<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    origin: Origin,
    what: Vec<String>,
    language: String,
) -> CommandResult<Option<ToolsDone>> {
    const FILES: [&str; 3] = ["aml", "texts", "archive"];
    let out = if what.iter().any(|w| FILES.contains(&w.as_str())) {
        match crate::files::pick_folder(&app, "Folder na pliki z TIA Portal").await {
            Ok(Some(folder)) => Some(folder),
            Ok(None) => return CommandResult::ok(None),
            Err(e) => return CommandResult::err(e),
        }
    } else {
        None
    };
    run(app, move |tia, stage| {
        tia.tools(&origin, &id, &what, &language, out.as_deref(), stage)
            .map(Some)
    })
    .await
}

#[tauri::command]
pub async fn tia_mirror_table<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    key: String,
) -> CommandResult<Table> {
    run(app, move |tia, _| tia.table(&id, &key)).await
}

/// The present state becomes the one to compare with, for example after an acceptance.
#[tauri::command]
pub async fn tia_mirror_base<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    key: String,
) -> CommandResult<Archived> {
    run(app, move |tia, _| tia.set_base(&id, &key)).await
}

/// Takes devices (AML) or texts (Excel) into the open project of TIA Portal, unsaved.
#[tauri::command]
pub async fn tia_take<R: Runtime>(
    app: AppHandle<R>,
    origin: Origin,
    what: String,
) -> CommandResult<Option<Value>> {
    let ending = if what == "aml" { "aml" } else { "xlsx" };
    let file = match crate::files::pick_file(&app, "Plik do TIA Portal", ending).await {
        Ok(Some(file)) => file,
        Ok(None) => return CommandResult::ok(None),
        Err(e) => return CommandResult::err(e),
    };
    let handle = app.clone();
    let about = format!("what={what} file={}", file.display());
    let result = run(app, move |tia, stage| {
        tia.take(&origin, &what, &file, stage).map(Some)
    })
    .await;
    let outcome = if result.ok { "ok" } else { "refused" };
    let state = handle.state::<AppState>();
    record(&state, "TIA_TAKE", format!("{about} result={outcome}"));
    result
}

#[tauri::command]
pub async fn tia_interfaces<R: Runtime>(
    app: AppHandle<R>,
    origin: Origin,
) -> CommandResult<Vec<Interface>> {
    run(app, move |tia, stage| tia.interfaces(&origin, stage)).await
}

/// Goes online to a real PLC, reads its program and compares it.
#[tauri::command]
pub async fn tia_compare_online<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    origin: Origin,
    way: Interface,
) -> CommandResult<ToolsDone> {
    let handle = app.clone();
    let about = format!("cpu={} interface={}", way.cpu, way.pc);
    let result = run(app, move |tia, stage| {
        tia.compare_online(&origin, &id, &way, stage)
    })
    .await;
    let outcome = if result.ok { "ok" } else { "refused" };
    let state = handle.state::<AppState>();
    record(
        &state,
        "TIA_COMPARE_ONLINE",
        format!("{about} result={outcome}"),
    );
    result
}

/// Which block calls which, for the way through the hierarchy.
#[tauri::command]
pub async fn tia_mirror_calls<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> CommandResult<Vec<Call>> {
    run(app, move |tia, _| tia.mirror_calls(&id)).await
}

/// Every place where an operand of an imported project is used.
#[tauri::command]
pub async fn tia_mirror_uses<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    operand: String,
    inside: Option<usize>,
) -> CommandResult<Vec<Use>> {
    run(app, move |tia, _| tia.mirror_uses(&id, &operand, inside)).await
}

/// Drawings of the devices, from the TIA Portal of the user and from GSD files.
#[tauri::command]
pub async fn tia_pictures<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    models: Vec<String>,
) -> CommandResult<BTreeMap<String, Picture>> {
    run(app, move |tia, _| tia.pictures(&id, &models)).await
}

#[tauri::command]
pub async fn tia_gsd<R: Runtime>(app: AppHandle<R>, id: String) -> CommandResult<Vec<GsdFacts>> {
    run(app, move |tia, _| tia.gsd_facts(&id)).await
}

/// Writes the GSD files of an import into a folder that the user chooses.
#[tauri::command]
pub async fn tia_save_gsd<R: Runtime>(app: AppHandle<R>, id: String) -> CommandResult<Value> {
    let found = run(app.clone(), move |tia, _| tia.gsd_contents(&id)).await;
    let Some(contents) = found.data else {
        return CommandResult::err(found.error.unwrap_or_default());
    };
    match crate::files::save_gsd(&app, contents).await {
        Ok(folder) => CommandResult::ok(json!(folder)),
        Err(e) => CommandResult::err(e),
    }
}

#[tauri::command]
pub async fn tia_compare<R: Runtime>(
    app: AppHandle<R>,
    project: Project,
    target: CpuRef,
    compile: bool,
) -> CommandResult<Differences> {
    run(app, move |tia, stage| {
        tia.differences(&project, &target, compile, stage)
    })
    .await
}

/// Gives the program out of both sides. Changes neither; the window puts it in, and
/// `tia_export` sends it.
#[tauri::command]
pub async fn tia_merge<R: Runtime>(
    app: AppHandle<R>,
    project: Project,
    target: CpuRef,
    tia: String,
    choices: BTreeMap<String, Side>,
) -> CommandResult<Project> {
    run(app, move |service, stage| {
        service.merge(&project, &target, &tia, &choices, stage)
    })
    .await
}

/// Opens the project that was made last, as a double click does.
#[tauri::command]
pub fn tia_open_created(state: State<'_, AppState>, folder: bool) -> CommandResult<()> {
    let opened = state.tia.created().and_then(|path| match folder {
        true => desktop::show_path(&path),
        false => desktop::open_path(&path),
    });
    match opened {
        Ok(()) => CommandResult::ok(()),
        Err(e) => CommandResult::err(e),
    }
}

/// Puts the window of the application on the left half of its screen and TIA Portal on
/// the right one. Without `session` it opens the project that was made last.
#[tauri::command]
pub async fn tia_side_by_side<R: Runtime>(
    app: AppHandle<R>,
    session: Option<CpuRef>,
) -> CommandResult<()> {
    let failed = |e: String| CommandResult::err(format!("NO_WINDOW: {e}"));
    if session.is_none() {
        let opened = app.state::<AppState>().tia.created();
        if let Err(e) = opened.and_then(|path| desktop::open_path(&path)) {
            return failed(e);
        }
    }
    let place = match halve_screen(&app) {
        Ok(place) => place,
        Err(e) => return failed(e),
    };
    run(app, move |tia, stage| {
        tia.arrange(session.map(|s| (s.process_id, s.version)), place, stage)
    })
    .await
}

/// Moves the main window to the left and gives what is left of the screen.
fn halve_screen<R: Runtime>(app: &AppHandle<R>) -> Result<[i32; 4], String> {
    let text = |e: tauri::Error| e.to_string();
    let window = app.get_webview_window("main").ok_or("there is no window")?;
    let monitor = window.current_monitor().map_err(text)?;
    let monitor = monitor.ok_or("the window is on no screen")?;
    let area = monitor.work_area();
    let [x, y] = [area.position.x, area.position.y];
    let [width, height] = [area.size.width, area.size.height];
    // Not below the least width of the window, but never more than two thirds.
    let least = (1024.0 * monitor.scale_factor()) as u32;
    let own = (width / 2).max(least).min(width / 3 * 2);
    window.unmaximize().map_err(text)?;
    window
        .set_position(tauri::PhysicalPosition::new(x, y))
        .map_err(text)?;
    // The frame does not count into the size that is set.
    let outer = window.outer_size().map_err(text)?;
    let inner = window.inner_size().map_err(text)?;
    let [side, top] = [
        outer.width.saturating_sub(inner.width),
        outer.height.saturating_sub(inner.height),
    ];
    window
        .set_size(tauri::PhysicalSize::new(
            own.saturating_sub(side),
            height.saturating_sub(top),
        ))
        .map_err(text)?;
    let whole = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    Ok([
        x.saturating_add(whole(own)),
        y,
        whole(width.saturating_sub(own)),
        whole(height),
    ])
}

/// Where TIA Portal itself keeps projects.
#[tauri::command]
pub fn tia_default_folder<R: Runtime>(app: AppHandle<R>) -> CommandResult<String> {
    match app.path().document_dir() {
        Ok(folder) => CommandResult::ok(folder.join("Automation").display().to_string()),
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Whether Windows lets this user reach TIA Portal.
#[tauri::command]
pub async fn tia_access<R: Runtime>(app: AppHandle<R>) -> CommandResult<Access> {
    run(app, |_, _| access::look()).await
}

/// Adds this user to the group; Windows asks for the consent of an administrator.
#[tauri::command]
pub async fn tia_add_access<R: Runtime>(app: AppHandle<R>) -> CommandResult<Access> {
    let handle = app.clone();
    let result = run(app, |_, _| access::add()).await;
    let state = handle.state::<AppState>();
    match (&result.data, &result.error) {
        (Some(access), _) => record(
            &state,
            "TIA_ACCESS_ADDED",
            format!("{} in {}", access.user, access::GROUP),
        ),
        (_, error) => record(
            &state,
            "TIA_ACCESS_FAILED",
            error.clone().unwrap_or_default(),
        ),
    }
    result
}

/// Restarts the computer or signs the user out, so that a new group counts. Refused
/// while there are unsaved edits.
#[tauri::command]
pub fn leave_windows(
    state: State<'_, AppState>,
    guard: State<'_, CloseGuard>,
    how: Leave,
) -> CommandResult<()> {
    match leave_with(&state, &guard, how, access::leave) {
        Ok(()) => CommandResult::ok(()),
        Err(e) => CommandResult::err(e),
    }
}

pub(crate) fn leave_with(
    state: &AppState,
    guard: &CloseGuard,
    how: Leave,
    leave: impl FnOnce(Leave) -> Result<(), String>,
) -> Result<(), String> {
    if guard.has_unsaved() {
        return Err("UNSAVED: there are unsaved changes".into());
    }
    // Outputs off before anything else happens to the program.
    state.engine.stop();
    record(state, "LEAVE_WINDOWS", format!("{how:?}"));
    leave(how).inspect_err(|e| record(state, "LEAVE_WINDOWS_FAILED", e.clone()))
}

#[tauri::command]
pub fn tia_requests(state: State<'_, AppState>) -> CommandResult<Vec<Request>> {
    CommandResult::ok(state.tia.requests())
}

/// The user has done, or refuses, what an AI client asked for.
#[tauri::command]
pub fn tia_decide(
    state: State<'_, AppState>,
    id: String,
    done: bool,
    note: String,
) -> CommandResult<Vec<Request>> {
    match state.tia.decide(&id, done, &note) {
        Ok(()) => {
            let action = if done {
                "TIA_REQUEST_DONE"
            } else {
                "TIA_REQUEST_REJECTED"
            };
            record(&state, action, id);
            CommandResult::ok(state.tia.requests())
        }
        Err(e) => CommandResult::err(e),
    }
}
