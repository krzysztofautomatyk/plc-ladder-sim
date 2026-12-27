//! Read-only MCP server over the process image of the simulator.
//!
//! Security posture:
//! - Compiled only with the `industrial-mcp` feature.
//! - Starts only when `PLC_INDUSTRIAL_MCP_CONFIG` names a valid file.
//! - Listens on 127.0.0.1 only, with no setting to change that.
//! - Every request needs a token; who it belongs to decides the tools and tags.
//! - No tool writes, and none takes an address. Reads come from `PlcMemory`, so a
//!   call never causes a scan or a request to a device.
//!
//! See docs/INDUSTRIAL_MCP.md.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod call_log;
mod config;
mod contract;
mod http;
mod service;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod bench;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;

use crate::commands::AppState;
use call_log::CallLog;
use config::Config;
use http::{Door, Limits};
use service::TagServer;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime};
use tracing::{error, info, warn};
use tracing_subscriber::filter::{filter_fn, FilterFn};

const CONFIG_VAR: &str = "PLC_INDUSTRIAL_MCP_CONFIG";

/// Keeps the messages of the SDK out of every log, whatever `RUST_LOG` says. They
/// quote what a client sent, at any length and with its line breaks, and the log
/// of the application is held in memory.
pub fn sdk_log_filter() -> FilterFn {
    filter_fn(|metadata| metadata.target().split("::").next() != Some("rmcp"))
}

struct Running {
    log: Arc<CallLog>,
}

/// Starts the server if the environment names a configuration file. A failure is
/// logged and audited, and the application runs on without the server.
pub fn start_from_env<R: Runtime>(app: &AppHandle<R>) {
    match std::env::var_os(CONFIG_VAR) {
        Some(path) => start(app, Path::new(&path)),
        None => info!("industrial MCP server disabled: {CONFIG_VAR} is not set"),
    }
}

fn start<R: Runtime>(app: &AppHandle<R>, path: &Path) {
    let state = app.state::<AppState>();
    let config = match Config::load(path) {
        Ok(config) => config,
        Err(e) => return report_failure(&state, &e.to_string()),
    };
    let log = Arc::new(CallLog::new(
        config.principals.clone(),
        Arc::clone(&state.audit),
        Arc::clone(&state.memory),
    ));
    app.manage(Running {
        log: Arc::clone(&log),
    });
    let server = TagServer {
        memory: Arc::clone(&state.memory),
        symbols: Arc::clone(&state.symbols),
        log,
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let port = config.port;
        let state = app.state::<AppState>();
        let listener = match tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
            Ok(listener) => listener,
            Err(e) => {
                return report_failure(&state, &format!("cannot listen on 127.0.0.1:{port}: {e}"))
            }
        };
        warn!("industrial MCP server listening on 127.0.0.1:{port} (read-only)");
        state.audit.record(
            "system",
            "MCP_START",
            format!(
                "127.0.0.1:{port} principals={} policy={}",
                config.principals.len(),
                config.revision
            ),
            state.memory.program_hash(),
        );
        Door::new(config, Limits::default(), server)
            .serve(listener)
            .await;
    });
}

fn report_failure(state: &AppState, reason: &str) {
    error!("industrial MCP server not started: {reason}");
    state.audit.record(
        "system",
        "MCP_START_FAILED",
        reason,
        state.memory.program_hash(),
    );
}

/// The process ends right after this, so the counts that wait are recorded now.
pub fn shut_down<R: Runtime>(app: &AppHandle<R>) {
    if let Some(running) = app.try_state::<Running>() {
        running.log.close();
    }
}
