//! What a client asks for.

use super::*;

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
