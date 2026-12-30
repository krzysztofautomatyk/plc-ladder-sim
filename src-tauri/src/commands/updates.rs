//! Looking for, downloading and installing an update.

use super::*;

#[tauri::command]
pub async fn check_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<UpdateInfo>> {
    let updates = app.state::<Updates>();
    let exiting = app.clone();
    let before_exit = move || crate::on_exit(&exiting);
    answer(updates.check(&app, before_exit).await)
}

#[tauri::command]
pub async fn download_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<UpdateInfo> {
    let updates = app.state::<Updates>();
    answer(updates.download(&app).await)
}

/// Stops the simulation, installs the downloaded package and starts the new
/// version. Refused while there are unsaved edits or nothing is downloaded.
#[tauri::command]
pub async fn install_update<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> CommandResult<()> {
    let updates = app.state::<Updates>();
    let done = install_with(
        &app.state::<CloseGuard>(),
        &app.state::<AppState>(),
        &app.package_info().version.to_string(),
        updates.ready(),
        || updates.install(),
    );
    match done {
        // Windows does not come here: its installer has ended the process.
        Ok(()) => app.restart(),
        Err(e) => CommandResult::err(e),
    }
}

pub(super) fn install_with(
    guard: &CloseGuard,
    state: &AppState,
    from: &str,
    ready: Option<String>,
    install: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if guard.has_unsaved() {
        return Err("there are unsaved changes".into());
    }
    let to = ready.ok_or("the update is not downloaded yet")?;
    // Outputs off before anything else happens to the program.
    state.engine.stop();
    state.audit.record(
        "operator",
        "UPDATE_INSTALL",
        format!("from={from} to={to}"),
        state.memory.program_hash(),
    );
    install().inspect_err(|e| {
        state.audit.record(
            "system",
            "UPDATE_FAILED",
            e.clone(),
            state.memory.program_hash(),
        );
    })
}

pub(super) fn current_status(state: &AppState) -> SimStatus {
    let mb = state.modbus.status();
    SimStatus {
        running: state.engine.is_running(),
        run_state: state.memory.run_state(),
        cycle_ms: state.memory.cycle_ms(),
        scan_count: state.memory.scan_count(),
        last_scan_us: state.memory.last_scan_us(),
        program_hash: state.memory.program_hash(),
        program_version: state.memory.program_version(),
        modbus_port: mb.port,
        modbus_enabled: mb.enabled,
        modbus_running: mb.running,
        modbus_error: mb.last_error,
        fault_code: state.memory.fault_code(),
        fault_message: state.memory.snapshot().fault_message,
    }
}
