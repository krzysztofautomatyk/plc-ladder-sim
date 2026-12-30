//! =============================================================================
//! Tauri Commands — IPC surface for the frontend.
//! update_program, start/stop_simulation, get_memory_snapshot, Modbus/IO helpers.
//! =============================================================================

mod audit;
mod logs;
mod mcp;
mod modbus;
mod plcopen;
mod program;
mod project_files;
mod simulation;
mod symbols;
mod updates;
mod values;
mod window;

pub use audit::*;
pub use logs::*;
pub use mcp::*;
pub use modbus::*;
pub use plcopen::*;
pub use program::*;
pub use project_files::*;
pub use simulation::*;
pub use symbols::*;
pub use updates::*;
pub use values::*;
pub use window::*;

use crate::audit::{AuditEntry, AuditReport, AuditStatus, AuditTrail};
use crate::close_guard::CloseGuard;
use crate::desktop::{self, AppInfo, LastSaved, ProjectLink, SavedFile};
use crate::fault::{Coded, Fault};
use crate::files::{self, Ask, Opened, Recent};
use crate::industrial_mcp::{
    Decision, McpCheck, McpController, McpNewClient, McpStatus, Proposal, Role,
};
use crate::plc::compiler::{
    compile, demo_program, export_bytecode, import_bytecode, is_intact, LadderProgram, MemArea,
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
use crate::storage;
use crate::updates::{UpdateInfo, Updates};
use crate::xlsx::Sheet;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, State};
use tracing::info;

/// For work that waits: for a disk, a thread or a lock. A command `(async)` runs on a worker of
/// the runtime, of which there are only as many as processors, and this gives the worker away
/// meanwhile. Commands that only change a value stay on the main thread: there they keep the
/// order in which the window has sent them.
pub(crate) fn waiting<T>(work: impl FnOnce() -> T) -> T {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current().map(|h| h.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(work),
        _ => work(),
    }
}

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
    /// What went wrong as a code with its values, where the error has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fault: Option<Fault>,
}
impl<T: Serialize> CommandResult<T> {
    pub(crate) fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
            fault: None,
        }
    }

    pub(crate) fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(msg.into()),
            fault: None,
        }
    }

    pub(crate) fn coded(e: &impl Coded) -> Self {
        Self {
            fault: Some(e.fault()),
            ..Self::err(e.to_string())
        }
    }
}

#[cfg(test)]
mod tests;
