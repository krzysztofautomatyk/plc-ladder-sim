//! The application itself: version, links, closing.

use super::*;

// ─── Desktop: about, links, saved files ─────────────────────────────────────

#[tauri::command]
pub fn get_app_info<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> CommandResult<AppInfo> {
    CommandResult::ok(desktop::app_info(&app))
}

/// Draws the whole window larger or smaller, in per cent.
#[tauri::command]
pub fn set_zoom<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    percent: u32,
) -> CommandResult<()> {
    let factor = f64::from(percent.clamp(50, 300)) / 100.0;
    answer(window.set_zoom(factor).map_err(|e| e.to_string()))
}

/// The windows of the system for files speak as the window does.
#[tauri::command]
pub fn set_language(language: crate::files::Language) -> CommandResult<()> {
    crate::files::speak(language);
    CommandResult::ok(())
}

/// Opens a page of the project in the browser. The window names one of a fixed set
/// and never an address.
#[tauri::command]
pub fn open_project_link(link: ProjectLink) -> CommandResult<()> {
    answer(desktop::open_link(link))
}

/// Whether the window holds unsaved edits. Changes nothing in the simulator, so
/// there is no audit entry.
#[tauri::command]
pub fn set_unsaved_changes(guard: State<'_, CloseGuard>, unsaved: bool) -> CommandResult<()> {
    guard.set_unsaved(unsaved);
    CommandResult::ok(())
}

/// The user agreed to lose the unsaved edits: close without asking again.
#[tauri::command]
pub fn discard_and_close(window: tauri::Window, guard: State<'_, CloseGuard>) -> CommandResult<()> {
    guard.set_unsaved(false);
    match window.close() {
        Ok(()) => CommandResult::ok(()),
        Err(e) => CommandResult::err(e.to_string()),
    }
}
