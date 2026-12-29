//! Tests of the commands: the real functions of `commands.rs` on a real
//! `AppState`. No test reaches the log file of the user: the app of a test never
//! calls `AuditTrail::open` unless it gives it a folder of its own.

mod application;
mod order;
mod programs;
mod registry;
mod running;
mod server;
mod set_values;
mod symbol_table;

use super::*;
use crate::industrial_mcp::Workshop;
use crate::plc::memconfig::MemoryConfig;
use crate::plc::modbus::tests::{assert_gate_order, connect, free_port, transact, write_r0};
use crate::plc::modbus_map::{ModbusMap, WriteProtectMode};
use crate::plc::symbols::DataType;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::test::{mock_app, MockRuntime};
use tauri::Manager;

/// The state as `lib.rs` builds it, without a loaded program.
fn app() -> tauri::App<MockRuntime> {
    let app = mock_app();
    let memory = PlcMemory::new().into_arc();
    let audit = AuditTrail::new();
    let symbols = SymbolTable::new();
    let engine = PlcEngine::new(Arc::clone(&memory));
    let modbus = ModbusController::new(Arc::clone(&memory), ModbusMap::new(), Arc::clone(&audit));
    let mem_config = crate::plc::memconfig::MemoryConfigStore::new();
    let workshop = Workshop::new(
        Arc::clone(&engine),
        Arc::clone(&symbols),
        modbus.map(),
        Arc::clone(&mem_config),
        Arc::clone(&memory),
    );
    app.manage(AppState {
        s7: Arc::clone(&workshop.s7),
        tia: crate::tia::service::TiaService::new(),
        engine,
        mcp: McpController::new(
            Arc::clone(&memory),
            Arc::clone(&symbols),
            Arc::clone(&audit),
            workshop,
        ),
        modbus,
        audit,
        symbols,
        mem_config,
        memory,
    });
    app.manage(CloseGuard::default());
    app
}

/// Actor, action and detail of every audit entry.
fn entries(state: &AppState) -> Vec<(String, String, String)> {
    state
        .audit
        .entries()
        .into_iter()
        .map(|e| (e.actor, e.action, e.detail))
        .collect()
}

/// Everything that a command can change, as one value. The audit trail is not in
/// it: `entries` is the check of that.
fn fingerprint(state: &AppState) -> serde_json::Value {
    serde_json::json!({
        "memory": state.memory.snapshot(),
        "program": state.engine.program_snapshot().map(|p| p.source),
        "symbols": state.symbols.snapshot(),
        "modbus": state.modbus.status(),
        "map": state.modbus.map().snapshot(),
        "allocation": state.mem_config.info(),
    })
}

/// An entry that `entries` gives for something done in the window.
fn operator(action: &str, detail: &str) -> (String, String, String) {
    ("operator".into(), action.into(), detail.into())
}

/// A folder of its own for one test, removed even when the test fails.
struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("plc_command_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A refused call says why, changes nothing and leaves no entry.
fn assert_refused<T: Serialize + std::fmt::Debug>(
    call: impl FnOnce(State<'_, AppState>) -> CommandResult<T>,
    error: &str,
) {
    let app = app();
    let state = app.state::<AppState>();
    let before = fingerprint(&state);

    let answer = call(app.state());

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    assert_eq!(answer.error.as_deref(), Some(error));
    assert_eq!(entries(&state), []);
    assert_eq!(fingerprint(&state), before);
}

/// Loads the demo program past the commands, so that the trail stays empty.
fn load_demo(state: &AppState) {
    state.engine.load_program(compile(demo_program()).unwrap());
}
