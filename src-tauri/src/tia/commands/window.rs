//! Both windows side by side, and leaving Windows.

use super::*;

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

/// Restarts the computer or signs the user out, so that a new group counts. Refused
/// while there are unsaved edits.
#[tauri::command(async)]
pub fn leave_windows(
    state: State<'_, AppState>,
    guard: State<'_, CloseGuard>,
    how: Leave,
) -> CommandResult<()> {
    waiting(|| match leave_with(&state, &guard, how, access::leave) {
        Ok(()) => CommandResult::ok(()),
        Err(e) => CommandResult::err(e),
    })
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
