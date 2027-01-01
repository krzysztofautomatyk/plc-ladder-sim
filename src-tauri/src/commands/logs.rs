//! Logs of the application.

use super::updates::current_status;
use super::*;
use crate::autostart::{self, Autostart};
use crate::retain::Retention;
use crate::support::{self, StartNotices};

// ─── Diagnostics / logs ─────────────────────────────────────────────────────

#[tauri::command]
pub fn get_logs(
    limit: Option<usize>,
    level: Option<String>,
) -> CommandResult<Vec<crate::logbuf::LogEntry>> {
    let limit = limit.unwrap_or(500).min(5_000);
    let level = level.unwrap_or_else(|| "trace".to_string());
    CommandResult::ok(crate::logbuf::snapshot(limit, &level))
}

#[tauri::command]
pub fn clear_logs(state: State<'_, AppState>) -> CommandResult<usize> {
    let removed = crate::logbuf::clear();
    // After the clearing: `record` logs the entry, so the emptied log says
    // that it was cleared.
    state.audit.record(
        "operator",
        "CLEAR_LOGS",
        format!("removed={removed}"),
        state.memory.program_hash(),
    );
    CommandResult::ok(removed)
}

/// What the user should hear about at the start; each notice is given once.
#[tauri::command(async)]
pub fn get_start_notices() -> CommandResult<StartNotices> {
    waiting(|| CommandResult::ok(support::start_notices()))
}

/// The project that this start was told to run on its own, or nothing: see `autostart.rs`.
#[tauri::command(async)]
pub fn get_autostart(state: State<'_, AppState>) -> CommandResult<Option<Autostart>> {
    waiting(|| {
        let found = autostart::from_environment(|name| std::env::var_os(name));
        let (action, detail) = match &found {
            Ok(None) => return CommandResult::ok(None),
            Ok(Some(start)) => ("AUTOSTART", start.path.display().to_string()),
            Err(e) => ("AUTOSTART_FAILED", e.clone()),
        };
        let hash = state.memory.program_hash();
        state.audit.record("system", action, detail, hash);
        answer(found)
    })
}

/// What happened to the retained memory: an answer, never an error that could stop the start.
#[derive(Debug, Serialize)]
pub struct RetainedStart {
    pub restored: bool,
    pub detail: String,
}

/// Puts back what the last run had, before RUN, and keeps it from now on. Nothing unless the
/// environment names a file: see `retain.rs`.
#[tauri::command(async)]
pub fn restore_retained(
    state: State<'_, AppState>,
    retention: State<'_, Retention>,
) -> CommandResult<Option<RetainedStart>> {
    waiting(|| {
        if state.engine.is_running() {
            return CommandResult::err("stop simulation before the retained memory is restored");
        }
        let start = match autostart::from_environment(|name| std::env::var_os(name)) {
            Ok(Some(start)) => start,
            Ok(None) => return CommandResult::ok(None),
            Err(e) => return CommandResult::err(e),
        };
        let Some(path) = &start.retain else {
            return CommandResult::ok(None);
        };
        let result = retention.begin(&start.text, path, &state.memory);
        let restored = result.is_ok();
        let detail = result.unwrap_or_else(|reason| reason);
        let action = if restored {
            "RETAIN_RESTORED"
        } else {
            "RETAIN_NOT_RESTORED"
        };
        let hash = state.memory.program_hash();
        state.audit.record("system", action, detail.clone(), hash);
        CommandResult::ok(Some(RetainedStart { restored, detail }))
    })
}

/// An error in the code of the window, which has no log of its own.
#[tauri::command]
pub fn log_window_error(message: String) {
    let message: String = message.chars().take(2_000).collect();
    tracing::error!(target: "window", "{message}");
}

/// The log, the crashes and the facts about this installation in one ZIP file; a window of the
/// system asks where.
#[tauri::command]
pub async fn save_diagnostics<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<PathBuf>> {
    let facts = {
        let state = app.state::<AppState>();
        serde_json::json!({
            "application": desktop::app_info(&app),
            "simulator": current_status(&state),
            "audit": state.audit.status(),
            "policy": format!("{:?}", crate::policy::current()),
        })
    };
    let home = app.path().home_dir().ok();
    let saved = match support::package(&format!("{facts:#}"), home.as_deref()) {
        Ok(data) => files::save_archive(&app, "diagnostyka-plc-ladder-simulator", &data).await,
        Err(e) => Err(e),
    };
    if let Ok(Some(path)) = &saved {
        app.state::<LastSaved>().set(path);
        let state = app.state::<AppState>();
        let hash = state.memory.program_hash();
        state
            .audit
            .record("operator", "SAVE_DIAGNOSTICS", String::new(), hash);
    }
    answer(saved)
}
