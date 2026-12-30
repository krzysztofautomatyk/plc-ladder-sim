//! The audit trail for the window.

use super::*;

/// Export audit report JSON.
#[tauri::command(async)]
pub fn export_audit_report(state: State<'_, AppState>) -> CommandResult<AuditReport> {
    waiting(|| {
        let report = state.audit.report();
        state.audit.record(
            "operator",
            "EXPORT_AUDIT",
            format!(
                "entries={} valid={}",
                report.entry_count, report.chain_valid
            ),
            state.memory.program_hash(),
        );
        CommandResult::ok(state.audit.report())
    })
}

/// List recent audit entries.
#[tauri::command(async)]
pub fn get_audit_entries(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> CommandResult<Vec<AuditEntry>> {
    waiting(|| CommandResult::ok(state.audit.recent(limit.unwrap_or(usize::MAX))))
}

/// Verify audit hash chain integrity.
#[tauri::command(async)]
pub fn verify_audit_chain(state: State<'_, AppState>) -> CommandResult<bool> {
    waiting(|| CommandResult::ok(state.audit.verify_chain()))
}

/// State of the audit log file. Read only and not logged: the window asks every
/// second.
#[tauri::command]
pub fn get_audit_status(state: State<'_, AppState>) -> CommandResult<AuditStatus> {
    CommandResult::ok(state.audit.status())
}
