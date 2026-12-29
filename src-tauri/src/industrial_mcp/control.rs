//! The server as the window sees it: its clients, start and stop, and a test of
//! the connection. The configuration is a file in the data folder of the app; the
//! server never starts by itself unless `PLC_INDUSTRIAL_MCP_CONFIG` names a file,
//! and then the window only shows it.

use super::call_log::{Activity, CallLog};
use super::config::{Config, RawConfig, RawPrincipal, Role, MAX_CONFIG_BYTES};
use super::contract;
use super::http::{Door, Limits, PATH};
use super::project::{Decision, Proposal, Workshop};
use super::service::TagServer;
use crate::audit::AuditTrail;
use crate::plc::memory::PlcMemory;
use crate::plc::symbols::SymbolTable;
use crate::tia::service::Successor;
use chrono::{DateTime, Duration as Days, Utc};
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
const TEST_LIMIT: Duration = Duration::from_secs(5);
const MAX_VALID_DAYS: i64 = 3650;

#[derive(Debug, Serialize)]
pub struct McpClient {
    id: String,
    role: Role,
    /// Ids of tags, or `*` for all.
    tags: Vec<String>,
    expires_at: DateTime<Utc>,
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
    /// A client has changed the imported project; the window takes the new import up.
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
        let now = Utc::now();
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
            import: self.workshop.tia.successor(),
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
        if let Some(reason) = &inner.broken {
            return Err(reason.clone());
        }
        if inner.raw.principals.is_empty() {
            return Err("add a client first: without one nobody can connect".into());
        }
        let config = Config::from_raw(&inner.raw).map_err(|e| e.to_string())?;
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

    /// The process ends right after this.
    pub fn shut_down(&self) {
        if let Some(server) = &self.inner.lock().server {
            server.log.close();
        }
    }

    pub fn set_port(&self, port: u16) -> Result<McpStatus, String> {
        if port == 0 {
            return Err("port must be 1 to 65535".into());
        }
        self.change(|raw| {
            raw.port = port;
            Ok(())
        })?;
        self.record("operator", "MCP_SET_PORT", port.to_string());
        self.apply()
    }

    /// Makes a client with a new random token, valid for `days`.
    pub fn add_client(
        &self,
        id: String,
        role: Role,
        tags: Vec<String>,
        days: i64,
    ) -> Result<McpNewClient, String> {
        if !(1..=MAX_VALID_DAYS).contains(&days) {
            return Err(format!("validity must be 1 to {MAX_VALID_DAYS} days"));
        }
        if role == Role::Viewer && tags.is_empty() {
            return Err("choose at least one tag".into());
        }
        // Two random UUIDs: 244 bits from the generator of the system.
        let token = format!(
            "plc_{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let expires_at_utc = Utc::now() + Days::days(days);
        let scope = match tags.iter().any(|t| t == "*")
            || matches!(role, Role::Engineer | Role::Operator)
        {
            true => "all".to_string(),
            false => tags.len().to_string(),
        };
        let detail = format!(
            "id={id} role={role:?} tags={scope} expires={}",
            expires_at_utc.format("%Y-%m-%d")
        );
        self.change(|raw| {
            raw.principals.push(RawPrincipal {
                id,
                role,
                token_sha256: hex::encode(Sha256::digest(token.as_bytes())),
                tags,
                expires_at_utc,
            });
            Ok(())
        })?;
        self.record("operator", "MCP_ADD_CLIENT", detail);
        let status = self.apply()?;
        Ok(McpNewClient { token, status })
    }

    /// Takes the access away at once, also from open connections.
    pub fn remove_client(&self, id: &str) -> Result<McpStatus, String> {
        self.change(|raw| {
            let before = raw.principals.len();
            raw.principals.retain(|p| p.id != id);
            if raw.principals.len() == before {
                return Err("there is no such client".into());
            }
            Ok(())
        })?;
        self.record("operator", "MCP_REMOVE_CLIENT", format!("id={id}"));
        self.apply()
    }

    /// Changes the configuration if the result is valid and can be saved.
    fn change(
        &self,
        edit: impl FnOnce(&mut RawConfig) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut inner = self.inner.lock();
        if inner.read_only {
            return Err(
                "the configuration comes from PLC_INDUSTRIAL_MCP_CONFIG; edit that file".into(),
            );
        }
        if let Some(reason) = &inner.broken {
            return Err(reason.clone());
        }
        let mut raw = inner.raw.clone();
        edit(&mut raw)?;
        if !raw.principals.is_empty() {
            Config::from_raw(&raw).map_err(|e| e.to_string())?;
        }
        let file = inner
            .file
            .as_ref()
            .ok_or("there is no data folder to save to")?;
        save(file, &raw).map_err(|e| format!("cannot save {}: {e}", file.display()))?;
        inner.raw = raw;
        Ok(())
    }

    /// A running server starts again with the changed configuration, which also
    /// ends the connections of the clients. With no client left it stays off.
    fn apply(&self) -> Result<McpStatus, String> {
        let mut inner = self.inner.lock();
        if Self::halt(&mut inner) {
            if inner.raw.principals.is_empty() {
                self.record("operator", "MCP_STOP", "no clients left");
            } else if let Err(reason) = self.launch(&mut inner) {
                self.record("operator", "MCP_START_FAILED", reason);
            }
        }
        Ok(self.status_of(&inner))
    }

    /// Tries the way a client goes, over the real port. With a token it also logs
    /// in and reads the state of the simulator.
    pub fn test(&self, token: Option<&str>) -> Vec<McpCheck> {
        let status = self.status();
        self.record("operator", "MCP_TEST", format!("port={}", status.port));
        let mut checks = Vec::new();
        let mut add = |id, state, detail: String| checks.push(McpCheck { id, state, detail });

        let valid = status.clients.iter().filter(|c| !c.expired).count();
        let of = format!("{valid}/{}", status.clients.len());
        let state = if valid > 0 {
            CheckState::Ok
        } else {
            CheckState::Fail
        };
        add("clients", state, of);

        let tags = self
            .symbols
            .inspect(|table| table.iter().filter(|t| contract::is_tag_id(&t.id)).count());
        let state = if tags > 0 {
            CheckState::Ok
        } else {
            CheckState::Warn
        };
        add("tags", state, tags.to_string());

        let run_state = self.memory.run_state();
        let running = run_state == crate::plc::memory::PlcRunState::Run;
        let state = if running {
            CheckState::Ok
        } else {
            CheckState::Warn
        };
        add("engine", state, format!("{run_state:?}").to_uppercase());

        if !status.running {
            add("server", CheckState::Fail, status.last_error);
            for id in ["door", "login", "tools", "read"] {
                add(id, CheckState::Skipped, String::new());
            }
            return checks;
        }
        add("server", CheckState::Ok, status.url);

        match ask(status.port, None, "tools/list", json!({})) {
            Ok((401, _)) => add("door", CheckState::Ok, "401".into()),
            Ok((code, _)) => add("door", CheckState::Fail, code.to_string()),
            Err(e) => add("door", CheckState::Fail, e),
        }
        let Some(token) = token else {
            for id in ["login", "tools", "read"] {
                add(id, CheckState::Skipped, String::new());
            }
            return checks;
        };
        let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "plc-ladder-sim-test", "version": env!("CARGO_PKG_VERSION")}});
        let health = json!({"name": contract::GET_DATA_HEALTH,
            "arguments": {"assetId": contract::ASSET_ID}});
        type Detail = fn(&Value) -> Option<String>;
        let steps: [(&'static str, &str, Value, Detail); 3] = [
            ("login", "initialize", hello, |r| {
                Some(r.get("protocolVersion")?.as_str()?.to_string())
            }),
            ("tools", "tools/list", json!({}), |r| {
                Some(r.get("tools")?.as_array()?.len().to_string())
            }),
            ("read", "tools/call", health, |r| {
                let data = r.get("structuredContent")?;
                Some(data.get("sourceStatus")?.as_str()?.to_string())
            }),
        ];
        for (id, method, params, detail) in steps {
            match ask(status.port, Some(token), method, params) {
                Ok((200, body)) => match body.get("result").and_then(detail) {
                    Some(text) => add(id, CheckState::Ok, text),
                    None => add(id, CheckState::Fail, "unexpected answer".into()),
                },
                Ok((code, _)) => add(id, CheckState::Fail, code.to_string()),
                Err(e) => add(id, CheckState::Fail, e),
            }
        }
        checks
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
    let new = file.with_extension("json.new");
    let mut out = std::fs::File::create(&new)?;
    out.write_all(&text)?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(&new, file)
}

/// One request as a client sends it: the status and the JSON of the reply.
fn ask(
    port: u16,
    token: Option<&str>,
    method: &str,
    params: Value,
) -> Result<(u16, Value), String> {
    let text = |e: std::io::Error| e.to_string();
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, TEST_LIMIT).map_err(text)?;
    stream.set_read_timeout(Some(TEST_LIMIT)).map_err(text)?;
    stream.set_write_timeout(Some(TEST_LIMIT)).map_err(text)?;
    let login = match token {
        // It goes into a header, so it must not bring a line of its own.
        Some(token) if token.bytes().all(|b| b.is_ascii_graphic()) => {
            format!("Authorization: Bearer {token}\r\n")
        }
        Some(_) => return Err("the token has characters that no token has".into()),
        None => String::new(),
    };
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let request = format!(
        "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{login}\
         Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
         MCP-Protocol-Version: 2025-11-25\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).map_err(text)?;
    let mut reply = Vec::new();
    // The server may close with input unread, which ends in an error here.
    let ended = stream.take(1024 * 1024).read_to_end(&mut reply);
    let reply = String::from_utf8_lossy(&reply);
    let code = reply.split(' ').nth(1).and_then(|code| code.parse().ok());
    match (code, ended) {
        (Some(code), _) => {
            let body = reply.split_once("\r\n\r\n").map_or("", |(_, body)| body);
            Ok((code, serde_json::from_str(body).unwrap_or(Value::Null)))
        }
        (None, Err(e)) => Err(e.to_string()),
        (None, Ok(_)) => Err("no answer".into()),
    }
}
