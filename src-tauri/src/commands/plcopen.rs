//! Projects as PLCopen XML. The window puts what was read into the editor, so nothing here changes the PLC.

use super::*;
use crate::plcopen;
use crate::tia::model::Project;

#[tauri::command(async)]
pub fn export_plcopen(
    state: State<'_, AppState>,
    project: Project,
) -> CommandResult<plcopen::Exported> {
    waiting(|| {
        let now = crate::stamp::Stamp::now().to_rfc3339();
        // The scheme takes a time without fractions.
        let out = plcopen::write(&project, now.get(..19).unwrap_or(&now));
        state.audit.record(
            "operator",
            "EXPORT_PLCOPEN",
            format!("networks={} bytes={}", out.networks, out.xml.len()),
            state.memory.program_hash(),
        );
        CommandResult::ok(out)
    })
}

#[tauri::command(async)]
pub fn import_plcopen(text: String) -> CommandResult<plcopen::Imported> {
    waiting(|| answer(plcopen::read(&text)))
}
