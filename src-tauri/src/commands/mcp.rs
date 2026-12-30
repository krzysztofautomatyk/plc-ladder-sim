//! The MCP server and its proposals.

use super::*;

// ─── MCP server ─────────────────────────────────────────────────────────────
// The controller writes the audit entries, because it alone knows whether the
// change took place and whether the server started again with it.

pub(super) fn answer<T: Serialize>(result: Result<T, String>) -> CommandResult<T> {
    match result {
        Ok(data) => CommandResult::ok(data),
        Err(e) => CommandResult::err(e),
    }
}

#[tauri::command]
pub fn get_mcp_status(state: State<'_, AppState>) -> CommandResult<McpStatus> {
    CommandResult::ok(state.mcp.status())
}

#[tauri::command(async)]
pub fn start_mcp(state: State<'_, AppState>) -> CommandResult<McpStatus> {
    waiting(|| answer(state.mcp.start("operator")))
}

#[tauri::command(async)]
pub fn stop_mcp(state: State<'_, AppState>) -> CommandResult<McpStatus> {
    waiting(|| CommandResult::ok(state.mcp.stop()))
}

#[tauri::command(async)]
pub fn set_mcp_port(state: State<'_, AppState>, port: u16) -> CommandResult<McpStatus> {
    waiting(|| answer(state.mcp.set_port(port)))
}

/// The answer holds the token of the new client, which is not kept anywhere.
#[tauri::command(async)]
pub fn add_mcp_client(
    state: State<'_, AppState>,
    id: String,
    role: Role,
    tags: Vec<String>,
    days: i64,
) -> CommandResult<McpNewClient> {
    waiting(|| answer(state.mcp.add_client(id, role, tags, days)))
}

#[tauri::command(async)]
pub fn remove_mcp_client(state: State<'_, AppState>, id: String) -> CommandResult<McpStatus> {
    waiting(|| answer(state.mcp.remove_client(&id)))
}

#[tauri::command(async)]
pub fn test_mcp(state: State<'_, AppState>, token: Option<String>) -> CommandResult<Vec<McpCheck>> {
    waiting(|| CommandResult::ok(state.mcp.test(token.as_deref())))
}

#[tauri::command]
pub fn get_mcp_proposals(state: State<'_, AppState>) -> CommandResult<Vec<Proposal>> {
    CommandResult::ok(state.mcp.proposals())
}

/// The window loads a proposal by the same commands as a program of the user, and
/// says here when it begins, how it ended, or that the user rejects it.
#[tauri::command]
pub fn decide_mcp_proposal(
    state: State<'_, AppState>,
    id: String,
    step: Decision,
    note: String,
) -> CommandResult<Vec<Proposal>> {
    answer(state.mcp.decide(&id, step, &note))
}
