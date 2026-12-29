//! Logs of the application.

use super::*;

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
