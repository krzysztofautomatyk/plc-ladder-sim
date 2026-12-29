//! The audit trail for the window.

use super::*;

/// Export audit report JSON.
#[tauri::command]
pub fn export_audit_report(state: State<'_, AppState>) -> CommandResult<AuditReport> {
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
}

/// List recent audit entries.
#[tauri::command]
pub fn get_audit_entries(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> CommandResult<Vec<AuditEntry>> {
    let mut entries = state.audit.entries();
    if let Some(n) = limit {
        let skip = entries.len().saturating_sub(n);
        entries = entries.into_iter().skip(skip).collect();
    }
    CommandResult::ok(entries)
}

/// Verify audit hash chain integrity.
#[tauri::command]
pub fn verify_audit_chain(state: State<'_, AppState>) -> CommandResult<bool> {
    CommandResult::ok(state.audit.verify_chain())
}

/// State of the audit log file. Read only and not logged: the window asks every
/// second.
#[tauri::command]
pub fn get_audit_status(state: State<'_, AppState>) -> CommandResult<AuditStatus> {
    CommandResult::ok(state.audit.status())
}
