//! =============================================================================
//! Tauri Commands — IPC surface for the frontend.
//! update_program, start/stop_simulation, get_memory_snapshot, Modbus/IO helpers.
//! =============================================================================

use crate::audit::{AuditEntry, AuditReport, AuditStatus, AuditTrail};
use crate::close_guard::CloseGuard;
use crate::desktop::{self, AppInfo, LastSaved, ProjectLink, SavedFile};
use crate::files::{self, Ask, Opened, Recent};
use crate::industrial_mcp::{
    Decision, McpCheck, McpController, McpNewClient, McpStatus, Proposal, Role,
};
use crate::plc::compiler::{
    compile, demo_program, export_bytecode, import_bytecode, LadderProgram, MemArea,
};
use crate::plc::engine::PlcEngine;
use crate::plc::memory::{ForceRecord, MemorySnapshot, PlcMemory, PlcRunState};
use crate::plc::modbus::{ModbusController, ModbusStatus};
use crate::plc::modbus_map::ModbusMapSnapshot;
use crate::plc::symbols::{
    address_text, describe_changes, describe_tag, describe_tags, PlcSymbol, SymbolTable,
    SymbolTableSnapshot,
};
use crate::plc::trace::{TracePoint, TraceRead};
use crate::updates::{UpdateInfo, Updates};
use crate::xlsx::Sheet;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, State};
use tracing::info;

pub struct AppState {
    pub memory: Arc<PlcMemory>,
    pub engine: Arc<PlcEngine>,
    pub audit: Arc<AuditTrail>,
    pub modbus: Arc<ModbusController>,
    pub mcp: Arc<McpController>,
    pub symbols: Arc<SymbolTable>,
    pub mem_config: Arc<crate::plc::memconfig::MemoryConfigStore>,
    pub tia: Arc<crate::tia::service::TiaService>,
    /// The simulated CPU of Siemens.
    pub s7: Arc<crate::s7::sim::Simulator>,
}

#[derive(Debug, Serialize)]
pub struct CommandResult<T: Serialize> {
    pub ok: bool,
    pub data: Option<T>,
    pub error: Option<String>,
}

impl<T: Serialize> CommandResult<T> {
    pub(crate) fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }
    pub(crate) fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(msg.into()),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProgramInfo {
    pub name: String,
    pub version: String,
    pub hash: String,
    pub instruction_count: usize,
}

#[derive(Debug, Serialize)]
pub struct SimStatus {
    pub running: bool,
    pub run_state: PlcRunState,
    pub cycle_ms: u32,
    pub scan_count: u64,
    pub last_scan_us: u64,
    pub program_hash: String,
    pub program_version: String,
    pub modbus_port: u16,
    pub modbus_enabled: bool,
    pub modbus_running: bool,
    pub modbus_error: String,
    pub fault_code: u16,
    pub fault_message: String,
}

/// Compile and load ladder program JSON into the engine.
#[tauri::command]
pub fn update_program(
    state: State<'_, AppState>,
    program: LadderProgram,
) -> CommandResult<ProgramInfo> {
    match compile(program) {
        Ok(compiled) => {
            let info = ProgramInfo {
                name: compiled.name.clone(),
                version: compiled.version.clone(),
                hash: compiled.hash.clone(),
                instruction_count: compiled.instructions.len(),
            };
            state.audit.record(
                "operator",
                "UPDATE_PROGRAM",
                format!(
                    "name={} version={} hash={} instr={}",
                    info.name, info.version, info.hash, info.instruction_count
                ),
                &info.hash,
            );
            state.engine.load_program(compiled);
            info!(hash = %info.hash, "program updated");
            CommandResult::ok(info)
        }
        Err(e) => {
            state.audit.record(
                "operator",
                "UPDATE_PROGRAM_FAILED",
                e.to_string(),
                state.memory.program_hash(),
            );
            CommandResult::err(e.to_string())
        }
    }
}

/// Whether the program compiles, without loading it. Changes nothing, so there is
/// no audit entry.
#[tauri::command]
pub fn check_program(program: LadderProgram) -> CommandResult<()> {
    match compile(program) {
        Ok(_) => CommandResult::ok(()),
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Load built-in demo program.
#[tauri::command]
pub fn load_demo_program(state: State<'_, AppState>) -> CommandResult<ProgramInfo> {
    let program = demo_program();
    update_program(state, program)
}

/// Start PLC scan cycle simulation.
#[tauri::command]
pub fn start_simulation<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
) -> CommandResult<SimStatus> {
    if state.engine.is_running() {
        return CommandResult::err("simulation already running");
    }
    match state.engine.start(app) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "START_SIMULATION",
                format!("cycle_ms={}", state.memory.cycle_ms()),
                state.memory.program_hash(),
            );
            CommandResult::ok(current_status(&state))
        }
        Err(e) => {
            state.audit.record(
                "operator",
                "START_SIMULATION_FAILED",
                e.to_string(),
                state.memory.program_hash(),
            );
            CommandResult::err(e.to_string())
        }
    }
}

/// Stop PLC scan cycle.
#[tauri::command]
pub fn stop_simulation(state: State<'_, AppState>) -> CommandResult<SimStatus> {
    state.engine.stop();
    state.audit.record(
        "operator",
        "STOP_SIMULATION",
        format!("scan_count={}", state.memory.scan_count()),
        state.memory.program_hash(),
    );
    // Brief wait for thread to notice — non-blocking from UI perspective
    CommandResult::ok(current_status(&state))
}

/// Full or compact process image snapshot.
#[tauri::command]
pub fn get_memory_snapshot(
    state: State<'_, AppState>,
    compact: Option<bool>,
) -> CommandResult<MemorySnapshot> {
    let snap = if compact.unwrap_or(true) {
        // Same compact image as scan events — R40–R42, I/Q/M head, diagnostics IR
        state.memory.snapshot_ui()
    } else {
        state.memory.snapshot()
    };
    CommandResult::ok(snap)
}

/// Runtime status for toolbar / SCADA diagnostics.
#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> CommandResult<SimStatus> {
    CommandResult::ok(current_status(&state))
}

/// Configure scan cycle (5–100 ms).
#[tauri::command]
pub fn set_cycle_ms(state: State<'_, AppState>, cycle_ms: u32) -> CommandResult<u32> {
    state.memory.set_cycle_ms(cycle_ms);
    let actual = state.memory.cycle_ms();
    state.audit.record(
        "operator",
        "SET_CYCLE_MS",
        format!("{actual}"),
        state.memory.program_hash(),
    );
    CommandResult::ok(actual)
}

/// Force discrete input (simulated field sensor) from UI.
#[tauri::command]
pub fn set_discrete_input(
    state: State<'_, AppState>,
    address: u16,
    value: bool,
) -> CommandResult<bool> {
    match state.memory.set_discrete(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_DISCRETE",
                format!("{}={value}", address_text(MemArea::Discrete, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force coil (manual override / HMI).
#[tauri::command]
pub fn set_coil(state: State<'_, AppState>, address: u16, value: bool) -> CommandResult<bool> {
    match state.memory.set_coil(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_COIL",
                format!("{}={value}", address_text(MemArea::Coil, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Write holding register from UI.
#[tauri::command]
pub fn set_holding_register(
    state: State<'_, AppState>,
    address: u16,
    value: u16,
) -> CommandResult<u16> {
    match state.memory.set_holding(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_HOLDING",
                format!("{}={value}", address_text(MemArea::Holding, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force an internal marker bit (M) — ladder-only working memory.
#[tauri::command]
pub fn set_memory_bit(
    state: State<'_, AppState>,
    address: u16,
    value: bool,
) -> CommandResult<bool> {
    match state.memory.set_memory_bit(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_MEMORY_BIT",
                format!("{}={value}", address_text(MemArea::MemoryBit, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force an internal memory register (MR) — ladder-only working memory.
#[tauri::command]
pub fn set_memory_word(state: State<'_, AppState>, address: u16, value: u16) -> CommandResult<u16> {
    match state.memory.set_memory_word(address, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_MEMORY_WORD",
                format!("{}={value}", address_text(MemArea::MemoryWord, address)),
                state.memory.program_hash(),
            );
            CommandResult::ok(value)
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Force a point in Force Mode. It overrides reads (scan, UI, Modbus) until
/// released; the underlying value is kept.
#[tauri::command]
pub fn set_force_value(
    state: State<'_, AppState>,
    area: MemArea,
    index: u16,
    bit: Option<u8>,
    value: u16,
) -> CommandResult<ForceRecord> {
    match state.memory.set_force(area, index, bit, value) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "SET_FORCE",
                format!("{}={value}", force_text(area, index, bit)),
                state.memory.program_hash(),
            );
            CommandResult::ok(ForceRecord {
                area,
                index,
                bit,
                value,
            })
        }
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Release one active force.
#[tauri::command]
pub fn release_force_value(
    state: State<'_, AppState>,
    area: MemArea,
    index: u16,
    bit: Option<u8>,
) -> CommandResult<bool> {
    let released = state.memory.release_force(area, index, bit);
    if released {
        state.audit.record(
            "operator",
            "RELEASE_FORCE",
            force_text(area, index, bit),
            state.memory.program_hash(),
        );
    }
    CommandResult::ok(released)
}

/// Release every active force.
#[tauri::command]
pub fn release_all_forces(state: State<'_, AppState>) -> CommandResult<usize> {
    let removed = state.memory.release_all_forces();
    state.audit.record(
        "operator",
        "RELEASE_ALL_FORCES",
        format!("removed={removed}"),
        state.memory.program_hash(),
    );
    CommandResult::ok(removed)
}

/// Active forces, sorted by area and address.
#[tauri::command]
pub fn get_forces(state: State<'_, AppState>) -> CommandResult<Vec<ForceRecord>> {
    CommandResult::ok(state.memory.forces())
}

/// Choose the signals of the time chart; an empty list ends the recording. It
/// only reads the process image, so there is no audit entry.
#[tauri::command]
pub fn set_trace_points(state: State<'_, AppState>, points: Vec<TracePoint>) -> CommandResult<u64> {
    match state.engine.trace.choose(&state.memory, points) {
        Ok(id) => CommandResult::ok(id),
        Err(e) => CommandResult::err(e.to_string()),
    }
}

/// Samples of the time chart from number `from` on.
#[tauri::command]
pub fn read_trace(state: State<'_, AppState>, from: u64) -> CommandResult<TraceRead> {
    CommandResult::ok(state.engine.trace.read(from))
}

fn force_text(area: MemArea, index: u16, bit: Option<u8>) -> String {
    match bit {
        Some(b) => format!("{}.{b}", address_text(area, index)),
        None => address_text(area, index),
    }
}

/// Export program as JSON string.
#[tauri::command]
pub fn export_program_json(state: State<'_, AppState>) -> CommandResult<String> {
    match state.engine.program_snapshot() {
        Some(p) => match serde_json::to_string_pretty(&p.source) {
            Ok(s) => {
                state.audit.record(
                    "operator",
                    "EXPORT_JSON",
                    format!("bytes={}", s.len()),
                    p.hash,
                );
                CommandResult::ok(s)
            }
            Err(e) => CommandResult::err(e.to_string()),
        },
        None => CommandResult::err("no program loaded"),
    }
}

/// Import program from JSON string.
#[tauri::command]
pub fn import_program_json(state: State<'_, AppState>, json: String) -> CommandResult<ProgramInfo> {
    match serde_json::from_str::<LadderProgram>(&json) {
        Ok(program) => update_program(state, program),
        Err(e) => CommandResult::err(format!("invalid JSON: {e}")),
    }
}

/// Export compiled bytecode as base64.
#[tauri::command]
pub fn export_program_bytecode(state: State<'_, AppState>) -> CommandResult<String> {
    match state.engine.program_snapshot() {
        Some(p) => match export_bytecode(&p) {
            Ok(bytes) => {
                // Hex-encode the compiled bincode bytecode. Integrity is anchored
                // by the program's SHA-256 hash carried inside the package.
                let hex = hex::encode(&bytes);
                state.audit.record(
                    "operator",
                    "EXPORT_BYTECODE",
                    format!("len={}", bytes.len()),
                    p.hash,
                );
                CommandResult::ok(hex)
            }
            Err(e) => CommandResult::err(e.to_string()),
        },
        None => CommandResult::err("no program loaded"),
    }
}

/// Import bytecode from hex string.
#[tauri::command]
pub fn import_program_bytecode(
    state: State<'_, AppState>,
    hex_data: String,
) -> CommandResult<ProgramInfo> {
    match hex::decode(hex_data.trim()) {
        Ok(bytes) => match import_bytecode(&bytes) {
            Ok(compiled) => {
                // Re-compile from source for consistency of debug map
                match compile(compiled.source) {
                    Ok(c) => {
                        let info = ProgramInfo {
                            name: c.name.clone(),
                            version: c.version.clone(),
                            hash: c.hash.clone(),
                            instruction_count: c.instructions.len(),
                        };
                        state.engine.load_program(c);
                        state.audit.record(
                            "operator",
                            "IMPORT_BYTECODE",
                            format!("hash={}", info.hash),
                            &info.hash,
                        );
                        CommandResult::ok(info)
                    }
                    Err(e) => CommandResult::err(e.to_string()),
                }
            }
            Err(e) => CommandResult::err(e.to_string()),
        },
        Err(e) => CommandResult::err(format!("hex decode: {e}")),
    }
}

/// Reset process image (I/O and registers).
#[tauri::command]
pub fn reset_memory(state: State<'_, AppState>) -> CommandResult<MemorySnapshot> {
    if state.engine.is_running() {
        return CommandResult::err("stop simulation before reset");
    }
    state.memory.reset_process_image();
    state.audit.record(
        "operator",
        "RESET_MEMORY",
        "process image cleared",
        state.memory.program_hash(),
    );
    CommandResult::ok(state.memory.snapshot_ui())
}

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

/// Return currently loaded compiled program (source AST for editor).
#[tauri::command]
pub fn get_program(state: State<'_, AppState>) -> CommandResult<Option<LadderProgram>> {
    CommandResult::ok(state.engine.program_snapshot().map(|p| p.source))
}

/// Active element IDs from last scan (for offline poll fallback).
#[tauri::command]
pub fn get_active_elements(state: State<'_, AppState>) -> CommandResult<Vec<String>> {
    CommandResult::ok(state.engine.last_active_elements())
}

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

// ─── Modbus control & map ───────────────────────────────────────────────────

#[tauri::command]
pub fn get_modbus_status(state: State<'_, AppState>) -> CommandResult<ModbusStatus> {
    CommandResult::ok(state.modbus.status())
}

// The three lifecycle commands wait for the server thread, so they run off the
// main thread (`async`) and never freeze the window.
#[tauri::command(async)]
pub fn start_modbus(state: State<'_, AppState>) -> CommandResult<ModbusStatus> {
    // Inside, not after: the entry has to stand before the first write of a client.
    let started = state.modbus.start_and_record(|port| {
        state.audit.record(
            "operator",
            "MODBUS_START",
            format!("port={port}"),
            state.memory.program_hash(),
        );
    });
    match started {
        Ok(st) => CommandResult::ok(st),
        Err(e) => {
            state.audit.record(
                "operator",
                "MODBUS_START_FAILED",
                e.clone(),
                state.memory.program_hash(),
            );
            CommandResult::err(e)
        }
    }
}

#[tauri::command(async)]
pub fn stop_modbus(state: State<'_, AppState>) -> CommandResult<ModbusStatus> {
    let st = state.modbus.stop();
    state.audit.record(
        "operator",
        "MODBUS_STOP",
        format!("port={}", st.port),
        state.memory.program_hash(),
    );
    CommandResult::ok(st)
}

#[tauri::command(async)]
pub fn set_modbus_port(state: State<'_, AppState>, port: u16) -> CommandResult<ModbusStatus> {
    // Inside, not after, as in `start_modbus`.
    let changed = state.modbus.set_port_and_record(port, || {
        state.audit.record(
            "operator",
            "MODBUS_SET_PORT",
            format!("{port}"),
            state.memory.program_hash(),
        );
    });
    match changed {
        Ok(()) => CommandResult::ok(state.modbus.status()),
        Err(e) => {
            state.audit.record(
                "operator",
                "MODBUS_SET_PORT_FAILED",
                e.clone(),
                state.memory.program_hash(),
            );
            CommandResult::err(e)
        }
    }
}

#[tauri::command]
pub fn set_modbus_write_enabled(
    state: State<'_, AppState>,
    allow: bool,
) -> CommandResult<ModbusStatus> {
    state.modbus.set_write_enabled(allow, || {
        state.audit.record(
            "operator",
            "MODBUS_SET_WRITE_ENABLED",
            format!("{allow}"),
            state.memory.program_hash(),
        );
    });
    CommandResult::ok(state.modbus.status())
}

#[tauri::command]
pub fn get_modbus_map(state: State<'_, AppState>) -> CommandResult<ModbusMapSnapshot> {
    CommandResult::ok(state.modbus.map().snapshot())
}

#[tauri::command]
pub fn set_modbus_map(
    state: State<'_, AppState>,
    map: ModbusMapSnapshot,
) -> CommandResult<ModbusMapSnapshot> {
    let n = map.entries.len();
    let mode = map.write_protect_mode;
    if let Err(e) = state.modbus.map().set_all(map) {
        return CommandResult::err(e);
    }
    state.audit.record(
        "operator",
        "MODBUS_SET_MAP",
        format!("entries={n} write_protect_mode={mode:?}"),
        state.memory.program_hash(),
    );
    CommandResult::ok(state.modbus.map().snapshot())
}

// ─── MCP server ─────────────────────────────────────────────────────────────
// The controller writes the audit entries, because it alone knows whether the
// change took place and whether the server started again with it.

fn answer<T: Serialize>(result: Result<T, String>) -> CommandResult<T> {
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
    answer(state.mcp.start("operator"))
}

#[tauri::command(async)]
pub fn stop_mcp(state: State<'_, AppState>) -> CommandResult<McpStatus> {
    CommandResult::ok(state.mcp.stop())
}

#[tauri::command(async)]
pub fn set_mcp_port(state: State<'_, AppState>, port: u16) -> CommandResult<McpStatus> {
    answer(state.mcp.set_port(port))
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
    answer(state.mcp.add_client(id, role, tags, days))
}

#[tauri::command(async)]
pub fn remove_mcp_client(state: State<'_, AppState>, id: String) -> CommandResult<McpStatus> {
    answer(state.mcp.remove_client(&id))
}

#[tauri::command(async)]
pub fn test_mcp(state: State<'_, AppState>, token: Option<String>) -> CommandResult<Vec<McpCheck>> {
    CommandResult::ok(state.mcp.test(token.as_deref()))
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

// ─── Desktop: about, links, saved files ─────────────────────────────────────

#[tauri::command]
pub fn get_app_info<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> CommandResult<AppInfo> {
    CommandResult::ok(desktop::app_info(&app))
}

/// Opens a page of the project in the browser. The window names one of a fixed set
/// and never an address.
#[tauri::command]
pub fn open_project_link(link: ProjectLink) -> CommandResult<()> {
    answer(desktop::open_link(link))
}

/// Saves an export in the Downloads folder of the user and gives where it is.
#[tauri::command(async)]
pub fn save_text_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    name: String,
    content: String,
) -> CommandResult<SavedFile> {
    let folder = app.path().download_dir().map_err(|e| e.to_string());
    let saved = folder.and_then(|folder| desktop::save(&folder, &name, &content));
    if let Ok(saved) = &saved {
        app.state::<LastSaved>().set(&saved.path);
    }
    answer(saved)
}

/// Shows the file that was saved last in the file manager.
#[tauri::command]
pub fn show_saved_file(last: State<'_, LastSaved>) -> CommandResult<()> {
    answer(desktop::show(&last))
}

// ─── Project files ──────────────────────────────────────────────────────────

/// The project files and TIA Portal projects that were used last.
#[tauri::command(async)]
pub fn recent_files<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> CommandResult<Vec<Recent>> {
    answer(files::recent(&app))
}

#[tauri::command(async)]
pub fn forget_recent_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    path: PathBuf,
) -> CommandResult<Vec<Recent>> {
    answer(files::forget(&app, &path))
}

/// Shows the window of the system; `null` when the user gives up.
#[tauri::command]
pub async fn pick_tia_project<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<PathBuf>> {
    answer(files::pick_tia(&app).await)
}

/// Writes tables into an Excel workbook; a window of the system asks where.
#[tauri::command]
pub async fn save_workbook<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    name: String,
    sheets: Vec<Sheet>,
) -> CommandResult<Option<PathBuf>> {
    let saved = files::save_workbook(&app, &name, &sheets).await;
    if let Ok(Some(path)) = &saved {
        app.state::<LastSaved>().set(path);
    }
    answer(saved)
}

/// Opens a project file that the user chooses, or one of the recent ones.
#[tauri::command]
pub async fn open_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    path: Option<PathBuf>,
) -> CommandResult<Option<Opened>> {
    let tia = Arc::clone(&app.state::<AppState>().tia);
    let opened = files::open(&app, &tia, path).await;
    if let Ok(Some(file)) = &opened {
        let state = app.state::<AppState>();
        let detail = format!("path={}", file.path.display());
        let hash = state.memory.program_hash();
        state
            .audit
            .record("operator", "OPEN_PROJECT_FILE", detail, hash);
    }
    answer(opened)
}

/// Writes the project into its file; a window of the system asks where when there is none.
#[tauri::command]
pub async fn write_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    json: String,
    ask: Ask,
) -> CommandResult<Option<PathBuf>> {
    let tia = Arc::clone(&app.state::<AppState>().tia);
    let saved = files::save(&app, &tia, &json, ask).await;
    if let Ok(Some(path)) = &saved {
        let state = app.state::<AppState>();
        let detail = format!("path={}", path.display());
        let hash = state.memory.program_hash();
        state
            .audit
            .record("operator", "SAVE_PROJECT_FILE", detail, hash);
        app.state::<LastSaved>().set(path);
    }
    answer(saved)
}

/// Saves the whole project (program, tags, map, allocation, seeds, watch tables)
/// in the app data folder, so that it is restored on the next start.
#[tauri::command(async)]
pub fn save_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
    json: String,
) -> CommandResult<String> {
    let saved = desktop::save_project(&app, &json);
    if let Ok(path) = &saved {
        state.audit.record(
            "operator",
            "SAVE_PROJECT",
            format!("bytes={} path={path}", json.len()),
            state.memory.program_hash(),
        );
    }
    answer(saved)
}

/// Returns the project JSON saved in the app data folder, if there is one.
#[tauri::command(async)]
pub fn load_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<String>> {
    answer(desktop::load_project(&app))
}

/// Saves the whole workspace catalog (projects, favorites, last project).
#[tauri::command(async)]
pub fn save_workspace_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
    json: String,
) -> CommandResult<String> {
    let saved = desktop::save_workspace(&app, &json);
    if let Ok(path) = &saved {
        state.audit.record(
            "operator",
            "SAVE_WORKSPACE",
            format!("bytes={} path={path}", json.len()),
            state.memory.program_hash(),
        );
    }
    answer(saved)
}

/// Returns the saved workspace catalog, restoring its backup after damage.
#[tauri::command(async)]
pub fn load_workspace_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<String>> {
    answer(desktop::load_workspace(&app))
}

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

// ─── Memory allocation ──────────────────────────────────────────────────────

#[tauri::command]
pub fn get_memory_config(
    state: State<'_, AppState>,
) -> CommandResult<crate::plc::memconfig::MemoryConfigInfo> {
    CommandResult::ok(state.mem_config.info())
}

#[tauri::command]
pub fn set_memory_config(
    state: State<'_, AppState>,
    config: crate::plc::memconfig::MemoryConfig,
) -> CommandResult<crate::plc::memconfig::MemoryConfigInfo> {
    match state.mem_config.set(config) {
        Ok(()) => {
            state.audit.record(
                "operator",
                "MEMORY_CONFIG_SET",
                format!(
                    "I={} Q={} M={} R16={} R32={} MR={} T={} C={}",
                    config.inputs,
                    config.outputs,
                    config.markers,
                    config.data16,
                    config.data32,
                    config.internal16,
                    config.timers,
                    config.counters
                ),
                state.memory.program_hash(),
            );
            CommandResult::ok(state.mem_config.info())
        }
        Err(e) => CommandResult::err(e),
    }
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

#[tauri::command]
pub async fn check_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<UpdateInfo>> {
    let updates = app.state::<Updates>();
    answer(updates.check(&app).await)
}

#[tauri::command]
pub async fn download_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<UpdateInfo> {
    let updates = app.state::<Updates>();
    answer(updates.download(&app).await)
}

/// Stops the simulation, installs the downloaded package and starts the new
/// version. Refused while there are unsaved edits or nothing is downloaded.
#[tauri::command]
pub async fn install_update<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> CommandResult<()> {
    let updates = app.state::<Updates>();
    let done = install_with(
        &app.state::<CloseGuard>(),
        &app.state::<AppState>(),
        &app.package_info().version.to_string(),
        updates.ready(),
        || updates.install(),
    );
    match done {
        // Windows does not come here: its installer has ended the process.
        Ok(()) => app.restart(),
        Err(e) => CommandResult::err(e),
    }
}

fn install_with(
    guard: &CloseGuard,
    state: &AppState,
    from: &str,
    ready: Option<String>,
    install: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if guard.has_unsaved() {
        return Err("there are unsaved changes".into());
    }
    let to = ready.ok_or("the update is not downloaded yet")?;
    // Outputs off before anything else happens to the program.
    state.engine.stop();
    state.audit.record(
        "operator",
        "UPDATE_INSTALL",
        format!("from={from} to={to}"),
        state.memory.program_hash(),
    );
    install().inspect_err(|e| {
        state.audit.record(
            "system",
            "UPDATE_FAILED",
            e.clone(),
            state.memory.program_hash(),
        );
    })
}

fn current_status(state: &AppState) -> SimStatus {
    let mb = state.modbus.status();
    SimStatus {
        running: state.engine.is_running(),
        run_state: state.memory.run_state(),
        cycle_ms: state.memory.cycle_ms(),
        scan_count: state.memory.scan_count(),
        last_scan_us: state.memory.last_scan_us(),
        program_hash: state.memory.program_hash(),
        program_version: state.memory.program_version(),
        modbus_port: mb.port,
        modbus_enabled: mb.enabled,
        modbus_running: mb.running,
        modbus_error: mb.last_error,
        fault_code: state.memory.fault_code(),
        fault_message: state.memory.snapshot().fault_message,
    }
}

#[cfg(test)]
mod tests;
