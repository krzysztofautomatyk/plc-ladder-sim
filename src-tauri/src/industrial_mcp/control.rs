//! The server as the window sees it: its clients, start and stop, and a test of
//! the connection. The configuration is a file in the data folder of the app; the
//! server never starts by itself unless `PLC_INDUSTRIAL_MCP_CONFIG` names a file,
//! and then the window only shows it.

mod clients;
mod selftest;

use super::call_log::{Activity, CallLog};
use super::config::{Config, RawConfig, RawPrincipal, Role, MAX_CONFIG_BYTES};
use super::contract;
use super::http::{Door, Limits, PATH};
use super::project::{Decision, Proposal, Workshop};
use super::service::TagServer;
use crate::audit::AuditTrail;
use crate::plc::memory::PlcMemory;
use crate::plc::symbols::SymbolTable;
use crate::stamp::Stamp;
use crate::tia::service::Successor;
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::Duration;
use tracing::{error, warn};

/// Name of the configuration in the data folder of the app.
pub const FILE_NAME: &str = "mcp_config.json";

const STOP_LIMIT: Duration = Duration::from_secs(2);

/// How long closing the application waits for a change of the server.
const EXIT_LOCK_LIMIT: Duration = Duration::from_millis(500);

const TEST_LIMIT: Duration = Duration::from_secs(5);

const MAX_VALID_DAYS: i64 = 366;

#[derive(Debug, Serialize)]
pub struct McpClient {
    id: String,
    role: Role,
    /// Ids of tags, or `*` for all.
    tags: Vec<String>,
    expires_at: Stamp,
    expired: bool,
}

#[derive(Debug, Serialize)]
pub struct McpStatus {
    pub running: bool,
    pub port: u16,
    pub url: String,
    pub last_error: String,
    /// The configuration comes from `PLC_INDUSTRIAL_MCP_CONFIG`, so the window
    /// cannot change it.
    pub read_only: bool,
    pub config_path: Option<String>,
    pub clients: Vec<McpClient>,
    /// Latest calls and refusals, newest first.
    pub recent: Vec<Activity>,
    pub calls: u64,
    pub refusals: u64,
    /// Proposals that wait for the user.
    pub waiting: usize,
    /// Changes with every change of the proposals.
    pub revision: u32,
    /// A client has changed the imported project; the window asks the user about it.
    pub import: Option<Successor>,
    /// The import whose program is in the simulated S7 CPU; empty without one.
    pub simulated: String,
    /// Projects whose scene a client has changed, and its revision.
    pub scenes: Vec<(String, String)>,
}

/// The token is given out here and nowhere else; only its digest is kept.
#[derive(Debug, Serialize)]
pub struct McpNewClient {
    pub token: String,
    pub status: McpStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Ok,
    Warn,
    Fail,
    Skipped,
}

/// One step of the connection test. The window has the words for each `id`.
#[derive(Debug, Serialize)]
pub struct McpCheck {
    pub id: &'static str,
    pub state: CheckState,
    pub detail: String,
}

/// The server has a thread and a runtime of its own. The commands of the window
/// run on the workers of the application; a server that shares those could not end
/// while one of them waits for its end.
struct Server {
    log: Arc<CallLog>,
    stop: tokio::sync::oneshot::Sender<()>,
    /// Disconnects once the thread, and with it the listener, is gone.
    ended: mpsc::Receiver<()>,
}

struct Inner {
    raw: RawConfig,
    file: Option<PathBuf>,
    read_only: bool,
    /// Why the file cannot be used. Then it is left alone, so that a mistake in
    /// it does not cost the user the clients it lists.
    broken: Option<String>,
    last_error: String,
    server: Option<Server>,
}

pub struct McpController {
    memory: Arc<PlcMemory>,
    symbols: Arc<SymbolTable>,
    audit: Arc<AuditTrail>,
    workshop: Arc<Workshop>,
    inner: Mutex<Inner>,
}
impl McpController {
    pub fn new(
        memory: Arc<PlcMemory>,
        symbols: Arc<SymbolTable>,
        audit: Arc<AuditTrail>,
        workshop: Arc<Workshop>,
    ) -> Arc<Self> {
        Arc::new(Self {
            memory,
            symbols,
            audit,
            workshop,
            inner: Mutex::new(Inner {
                raw: RawConfig::default(),
                file: None,
                read_only: false,
                broken: None,
                last_error: String::new(),
                server: None,
            }),
        })
    }

    /// Reads the configuration that the window keeps. No file is no mistake.
    pub fn open(&self, file: PathBuf) {
        let mut inner = self.inner.lock();
        match RawConfig::load(&file) {
            Ok(raw) => inner.raw = raw,
            Err(e) if e.is_missing_file() => {}
            Err(e) => {
                let reason = format!("{}: {e}", file.display());
                error!("MCP configuration not used: {reason}");
                inner.last_error = reason.clone();
                inner.broken = Some(reason);
            }
        }
        inner.file = Some(file);
    }

    /// Uses a file that somebody else keeps, and starts the server at once.
    pub fn open_external(&self, file: PathBuf) {
        {
            let mut inner = self.inner.lock();
            inner.read_only = true;
            inner.file = Some(file);
        }
        let _ = self.start("system");
    }

    /// Read again at every start, so that a stop and a start take over what was
    /// changed in the file.
    fn read_external(inner: &mut Inner) {
        let Some(file) = &inner.file else {
            return;
        };
        match RawConfig::load(file) {
            Ok(raw) => {
                inner.raw = raw;
                inner.broken = None;
            }
            Err(e) => inner.broken = Some(e.to_string()),
        }
    }

    fn record(&self, actor: &str, action: &str, detail: impl Into<String>) {
        self.audit
            .record(actor, action, detail, self.memory.program_hash());
    }

    pub fn status(&self) -> McpStatus {
        self.status_of(&self.inner.lock())
    }

    pub fn proposals(&self) -> Vec<Proposal> {
        self.workshop.proposals()
    }

    /// A step of the window with a proposal; a decision is recorded.
    pub fn decide(&self, id: &str, step: Decision, note: &str) -> Result<Vec<Proposal>, String> {
        if let Some(detail) = self.workshop.decide(id, step, note)? {
            let action = match step {
                Decision::Applied => "MCP_PROPOSAL_APPLIED",
                _ => "MCP_PROPOSAL_REJECTED",
            };
            self.record("operator", action, detail);
        }
        Ok(self.proposals())
    }

    fn status_of(&self, inner: &Inner) -> McpStatus {
        let now = Stamp::now();
        let (recent, calls, refusals) = match &inner.server {
            Some(server) => server.log.activity(),
            None => (Vec::new(), 0, 0),
        };
        McpStatus {
            running: inner.server.is_some(),
            port: inner.raw.port,
            url: format!("http://127.0.0.1:{}{PATH}", inner.raw.port),
            last_error: inner.last_error.clone(),
            read_only: inner.read_only,
            config_path: inner.file.as_ref().map(|f| f.display().to_string()),
            clients: inner
                .raw
                .principals
                .iter()
                .map(|p| McpClient {
                    id: p.id.clone(),
                    role: p.role,
                    tags: p.tags.clone(),
                    expires_at: p.expires_at_utc,
                    expired: now >= p.expires_at_utc,
                })
                .collect(),
            recent,
            calls,
            refusals,
            waiting: self.workshop.waiting(),
            revision: self.workshop.revision(),
            import: self.workshop.tia.offered_import(),
            simulated: self.workshop.s7.mirror(),
            scenes: self.workshop.tia.waiting_scenes(),
        }
    }

    pub fn start(&self, actor: &str) -> Result<McpStatus, String> {
        let mut inner = self.inner.lock();
        if inner.server.is_some() {
            return Ok(self.status_of(&inner));
        }
        if inner.read_only {
            Self::read_external(&mut inner);
        }
        match self.launch(&mut inner) {
            Ok(detail) => {
                self.record(actor, "MCP_START", detail);
                Ok(self.status_of(&inner))
            }
            Err(reason) => {
                error!("MCP server not started: {reason}");
                self.record(actor, "MCP_START_FAILED", reason.clone());
                Err(reason)
            }
        }
    }

    /// Gives what the audit entry of the start says.
    fn launch(&self, inner: &mut Inner) -> Result<String, String> {
        let launched = self.try_launch(inner);
        inner.last_error = launched.as_ref().err().cloned().unwrap_or_default();
        launched
    }

    fn try_launch(&self, inner: &mut Inner) -> Result<String, String> {
        crate::policy::allow(|p| p.mcp)?;
        if let Some(reason) = &inner.broken {
            return Err(reason.clone());
        }
        if inner.raw.principals.is_empty() {
            return Err("add a client first: without one nobody can connect".into());
        }
        let mut raw = inner.raw.clone();
        if crate::policy::allow(|p| p.mcp_operator).is_err() {
            raw.without_operators();
        }
        let config = Config::from_raw(&raw).map_err(|e| e.to_string())?;
        let port = config.port;
        let cannot = |e: std::io::Error| format!("cannot listen on 127.0.0.1:{port}: {e}");
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(cannot)?;
        listener.set_nonblocking(true).map_err(cannot)?;

        let log = Arc::new(CallLog::new(
            config.principals.clone(),
            Arc::clone(&self.audit),
            Arc::clone(&self.memory),
        ));
        let server = TagServer {
            memory: Arc::clone(&self.memory),
            symbols: Arc::clone(&self.symbols),
            log: Arc::clone(&log),
            workshop: Arc::clone(&self.workshop),
        };
        let detail = format!(
            "127.0.0.1:{port} principals={} policy={}",
            config.principals.len(),
            config.revision
        );
        let door = Door::new(config, Limits::default(), server);
        let cannot = |e: std::io::Error| format!("cannot start the server thread: {e}");
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("mcp-server")
            .enable_all()
            .build()
            .map_err(cannot)?;
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let (alive, ended) = mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("mcp-server".into())
            .spawn(move || {
                // Dropped at the end of the thread, however it ends.
                let _alive = alive;
                runtime.block_on(async {
                    match tokio::net::TcpListener::from_std(listener) {
                        Ok(listener) => tokio::select! {
                            () = door.serve(listener) => {}
                            _ = stopped => {}
                        },
                        Err(e) => error!(error = %e, "MCP listener not taken over"),
                    }
                });
                runtime.shutdown_timeout(STOP_LIMIT / 2);
            })
            .map_err(cannot)?;
        inner.server = Some(Server { log, stop, ended });
        warn!("MCP server listening on 127.0.0.1:{port}");
        Ok(detail)
    }

    /// Ends the server and every connection, and records the counts that wait.
    fn halt(inner: &mut Inner) -> bool {
        let Some(server) = inner.server.take() else {
            return false;
        };
        server.log.close();
        let _ = server.stop.send(());
        // The port is free only when the thread is gone.
        if server.ended.recv_timeout(STOP_LIMIT) == Err(mpsc::RecvTimeoutError::Timeout) {
            error!("MCP server did not end in time");
        }
        true
    }

    pub fn stop(&self) -> McpStatus {
        let mut inner = self.inner.lock();
        if Self::halt(&mut inner) {
            self.record("operator", "MCP_STOP", format!("port={}", inner.raw.port));
        }
        inner.last_error = inner.broken.clone().unwrap_or_default();
        self.status_of(&inner)
    }

    /// Ends the server because the application closes; the counts are recorded. A command that
    /// holds the server for seconds is not waited for.
    pub fn shut_down(&self) {
        match self.inner.try_lock_for(EXIT_LOCK_LIMIT) {
            Some(mut inner) => drop(Self::halt(&mut inner)),
            None => warn!("the MCP server was busy while the application closed"),
        }
    }
}

/// Written next to the file first, so that a crash cannot leave half of it.
fn save(file: &std::path::Path, raw: &RawConfig) -> std::io::Result<()> {
    let text = serde_json::to_vec_pretty(raw)?;
    if text.len() > MAX_CONFIG_BYTES {
        // It could not be read again at the next start.
        return Err(std::io::Error::other("the clients list too many tags"));
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    crate::storage::replace(file, &text, false).map_err(std::io::Error::other)?;
    // It says who may do what and holds no token, only digests. On Windows the folder of the
    // user is closed to others already.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
