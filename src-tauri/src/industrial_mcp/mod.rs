//! Read-only MCP server over the process image of the simulator.
//!
//! Security posture:
//! - Off until the user starts it in the window, or `PLC_INDUSTRIAL_MCP_CONFIG`
//!   names a valid file.
//! - Listens on 127.0.0.1 only, with no setting to change that.
//! - Every request needs a token; who it belongs to decides the tools and tags.
//! - No tool changes the simulator. Reads come from `PlcMemory`, so a call never
//!   causes a scan or a request to a device. An engineer can hand in a program, which
//!   stays a proposal until the user applies it in the window. The same goes for a
//!   transfer to or from TIA Portal.
//!
//! See docs/INDUSTRIAL_MCP.md.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod call_log;
mod config;
mod contract;
mod control;
mod http;
mod project;
mod service;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod bench;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod project_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;

pub use config::Role;
pub use control::{McpCheck, McpController, McpNewClient, McpStatus};
pub use project::{Decision, Proposal, Workshop};
use tauri::{AppHandle, Manager, Runtime};
use tracing::error;
use tracing_subscriber::filter::{filter_fn, FilterFn};

const CONFIG_VAR: &str = "PLC_INDUSTRIAL_MCP_CONFIG";

/// Keeps the messages of the SDK out of every log, whatever `RUST_LOG` says. They
/// quote what a client sent, at any length and with its line breaks, and the log
/// of the application is held in memory.
pub fn sdk_log_filter() -> FilterFn {
    filter_fn(|metadata| metadata.target().split("::").next() != Some("rmcp"))
}

/// Gets the configuration ready. The server starts now only if the environment
/// names a file; otherwise the user starts it in the window.
pub fn open<R: Runtime>(app: &AppHandle<R>, mcp: &McpController) {
    match std::env::var_os(CONFIG_VAR) {
        Some(file) => mcp.open_external(file.into()),
        None => match app.path().app_data_dir() {
            Ok(folder) => mcp.open(folder.join(control::FILE_NAME)),
            Err(e) => error!(error = %e, "MCP clients cannot be saved: no data folder"),
        },
    }
}
