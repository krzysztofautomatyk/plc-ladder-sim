//! Dev-only MCP server, so an agent can drive and read the real app: `ui_eval`
//! runs JavaScript in the main window; `window`, `menu`, `logs` and `plc_state`
//! reach what a page cannot.
//!
//! Security posture:
//! - Compiled only with the `dev-mcp` feature and `debug_assertions`.
//! - Starts only when `PLC_MCP_TOKEN` (32+ characters) is set.
//! - Listens on 127.0.0.1 only, with no setting to change that.
//! - Refuses any `Origin` header and any `Host` other than loopback, so a web
//!   page (CSRF, DNS rebinding) cannot reach it.
//! - Requires a bearer token, checked before the request body is read.
//! - Never logs the token or the submitted JavaScript.
//!
//! Whoever holds the token can do anything the UI can, including IPC commands.

mod app;
mod config;
mod http;
mod rpc;

use app::*;
use config::*;
use http::*;
use rpc::*;

use crate::commands::AppState;
use crate::{close_guard, logbuf};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use tauri::menu::MenuItemKind;
use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow, Wry};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tracing::{error, info, warn};

const TOKEN_VAR: &str = "PLC_MCP_TOKEN";

const PORT_VAR: &str = "PLC_MCP_PORT";

const MIN_TOKEN_LEN: usize = 32;

const DEFAULT_PORT: u16 = 5030;

const MOST_CONNECTIONS: usize = 16;

const MAX_HEADER_BYTES: usize = 16 * 1024;

const MAX_BODY_BYTES: usize = 256 * 1024;

const READ_TIMEOUT: Duration = Duration::from_secs(10);

const EVAL_TIMEOUT: Duration = Duration::from_secs(10);

/// How long to swallow unread input after the reply, so that closing the socket
/// does not reset the connection before the client has read the answer.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

const ACCEPT_BACKOFF: Duration = Duration::from_millis(200);

const PROTOCOL_VERSION: &str = "2025-06-18";

const MAX_WINDOW_SIDE: u64 = 10_000;

const DEFAULT_LOG_LINES: u64 = 50;

const MAX_LOG_LINES: u64 = 500;

const LOG_LEVELS: [&str; 5] = ["error", "warn", "info", "debug", "trace"];

const EVAL_DESCRIPTION: &str = "Run JavaScript in the main window of the running app. \
`js` is the body of a synchronous function: use `return` to give back a value, which must \
be JSON-serializable. Promises are not awaited.";

const WINDOW_DESCRIPTION: &str = "Read or control the main window. `close` is a close request, \
the same as a click on the close button: with unsaved edits the app asks first, without them it \
exits and this server with it. `resize` takes the inner size in logical pixels.";

const MENU_DESCRIPTION: &str = "`list` returns the native menu. `quit` runs what the app's own \
Quit item runs; it does not press the item or its shortcut.";

const LOGS_DESCRIPTION: &str = "The latest lines of the in-app log, oldest first.";

const STATE_DESCRIPTION: &str = "The engine and Modbus state read from the backend, whatever the \
window shows: run state, fault, scan count, program hash, the outputs Q that are on.";

type EvalCallback = Box<dyn Fn(String) + Send>;

type EvalFn = Arc<dyn Fn(String, EvalCallback) -> Result<(), String> + Send + Sync>;

/// Carries out one `AppCall`. It may block, so it never runs on an async worker.
type AppFn = Arc<dyn Fn(AppCall) -> Result<Value, String> + Send + Sync>;

struct Server {
    token: String,
    eval: EvalFn,
    app: AppFn,
    read_timeout: Duration,
    eval_timeout: Duration,
}

/// Start the server if the environment asks for it. Failures are logged and the
/// app keeps running without the server.
pub fn start_from_env(app: AppHandle) {
    if let Err(e) = crate::policy::allow(|p| p.mcp && p.mcp_operator) {
        info!("dev MCP server disabled: {e}");
        return;
    }
    let read = |name| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
    let config = match config_from(read(TOKEN_VAR).as_deref(), read(PORT_VAR).as_deref()) {
        Ok(Some(config)) => config,
        Ok(None) => {
            info!("dev MCP server disabled: {TOKEN_VAR} is not set");
            return;
        }
        Err(e) => {
            error!("dev MCP server not started: {e}");
            return;
        }
    };
    let server = Arc::new(Server {
        token: config.token,
        eval: webview_eval(app.clone()),
        app: app_control(app),
        read_timeout: READ_TIMEOUT,
        eval_timeout: EVAL_TIMEOUT,
    });
    tauri::async_runtime::spawn(serve(server, config.port));
}

#[cfg(test)]
mod tests;
