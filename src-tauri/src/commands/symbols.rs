//! Names of the addresses.

use super::*;

// ─── Symbol table ───────────────────────────────────────────────────────────

#[tauri::command]
pub fn get_symbols(state: State<'_, AppState>) -> CommandResult<SymbolTableSnapshot> {
    CommandResult::ok(state.symbols.snapshot())
}

#[tauri::command]
pub fn set_symbols(
    state: State<'_, AppState>,
    symbols: Vec<PlcSymbol>,
) -> CommandResult<SymbolTableSnapshot> {
    let old = state.symbols.replace(symbols.clone());
    state.audit.record(
        "operator",
        "SET_SYMBOLS",
        describe_changes(&old, &symbols),
        state.memory.program_hash(),
    );
    CommandResult::ok(state.symbols.snapshot())
}

#[tauri::command]
pub fn upsert_symbol(
    state: State<'_, AppState>,
    symbol: PlcSymbol,
) -> CommandResult<SymbolTableSnapshot> {
    let detail = describe_tag(&symbol);
    state.symbols.upsert(symbol);
    state.audit.record(
        "operator",
        "UPSERT_SYMBOL",
        detail,
        state.memory.program_hash(),
    );
    CommandResult::ok(state.symbols.snapshot())
}

#[tauri::command]
pub fn remove_symbol(state: State<'_, AppState>, id: String) -> CommandResult<SymbolTableSnapshot> {
    let removed = state.symbols.remove(&id);
    if removed.is_empty() {
        return CommandResult::err(format!("no tag with id \"{id}\""));
    }
    state.audit.record(
        "operator",
        "REMOVE_SYMBOL",
        describe_tags(&removed),
        state.memory.program_hash(),
    );
    CommandResult::ok(state.symbols.snapshot())
}
