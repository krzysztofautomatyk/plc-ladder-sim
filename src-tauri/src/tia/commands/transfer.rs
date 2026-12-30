//! Status, preview, transfer and import.

use super::*;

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
#[tauri::command(async)]
pub fn tia_check(state: State<'_, AppState>, project: Project) -> CommandResult<Vec<Finding>> {
    waiting(|| CommandResult::ok(state.tia.check(&project)))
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
    if let Err(e) = crate::files::allow_folder(&app, &target.folder).await {
        return CommandResult::err(e);
    }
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

pub(super) fn log_transfer<R: Runtime>(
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
