//! Tests over a real loopback socket with hand-written HTTP, so that they check
//! what is on the wire and not what a client library makes of it.

mod audit_entries;
mod contract_rules;
mod controller;
mod limits;
mod protocol;
mod security;
mod settings_file;
mod values;

use super::call_log::CallLog;
use super::config::{AuthError, Config, ConfigError, Role};
use super::contract::{self, TOOLS};
use super::control::{CheckState, McpCheck, McpController};
use super::http::{Door, Limits};
use super::project::Workshop;
use super::project_tests::workshop;
use super::service::TagServer;
use crate::audit::AuditTrail;
use crate::plc::compiler::{compile, Address, LadderElement, LadderProgram, MathOp, MemArea, Rung};
use crate::plc::engine::{PlcEngine, ScanEvents, ScanTickEvent};
use crate::plc::memconfig::MemoryConfigStore;
use crate::plc::memory::{MemorySnapshot, PlcMemory, PlcRunState, PointValue};
use crate::plc::modbus::ModbusController;
use crate::plc::modbus_map::ModbusMap;
use crate::plc::symbols::{DataType, PlcSymbol, SymbolTable};
use chrono::{TimeZone, Utc};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const VIEWER: &str = "viewer-token-0123456789-0123456789-abcdef";

pub const LIMITED: &str = "limited-token-0123456789-0123456789-abcde";

pub const ENGINEER: &str = "engineer-token-0123456789-0123456789-abcd";

const HEALTH: &str = "health-token-0123456789-0123456789-abcdef";

const EXPIRED: &str = "expired-token-0123456789-0123456789-abcde";

const WAIT: Duration = Duration::from_secs(10);

const LEGACY: &str = "2025-11-25";

const MODERN: &str = "2026-07-28";

pub struct Quiet;

impl ScanEvents for Quiet {
    fn scan_tick(&self, _: &ScanTickEvent) {}
    fn memory(&self, _: &MemorySnapshot) {}
    fn fault(&self, _: &ScanTickEvent) {}
}

pub const OPERATOR: &str = "operator-token-0123456789-0123456789";

pub fn digest(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn principal(id: &str, token: &str, role: &str, tags: &[&str]) -> Value {
    json!({"id": id, "role": role, "tokenSha256": digest(token), "tags": tags,
        "expiresAtUtc": "2099-01-01T00:00:00Z"})
}

fn config() -> Value {
    let mut expired = principal("gone", EXPIRED, "viewer", &["*"]);
    expired["expiresAtUtc"] = json!("2020-01-01T00:00:00Z");
    json!({"principals": [
        principal("viewer", VIEWER, "viewer", &["*"]),
        principal("limited", LIMITED, "viewer", &["s_q0", "not_in_table"]),
        principal("health", HEALTH, "health", &["*"]),
        principal("engineer", ENGINEER, "engineer", &[]),
        principal("operator", OPERATOR, "operator", &[]),
        expired,
    ]})
}

fn parse(config: &Value) -> Result<Config, ConfigError> {
    Config::parse(config.to_string().as_bytes())
}

pub fn tag(id: &str, area: MemArea, index: u16, data_type: DataType) -> PlcSymbol {
    PlcSymbol {
        id: id.into(),
        name: format!("name of {id}"),
        area,
        index,
        data_type,
        comment: String::new(),
        address_display: String::new(),
        siemens: None,
    }
}

pub struct Lab {
    port: u16,
    pub engine: Arc<PlcEngine>,
    pub workshop: Arc<Workshop>,
    memory: Arc<PlcMemory>,
    symbols: Arc<SymbolTable>,
    audit: Arc<AuditTrail>,
    log: Arc<CallLog>,
}
impl Lab {
    pub async fn new() -> Self {
        Self::with(Limits::default()).await
    }

    async fn with(limits: Limits) -> Self {
        let config = parse(&config()).unwrap();
        let memory = PlcMemory::new().into_arc();
        let symbols = SymbolTable::new();
        let audit = AuditTrail::new();
        let log = Arc::new(CallLog::new(
            config.principals.clone(),
            Arc::clone(&audit),
            Arc::clone(&memory),
        ));
        let engine = PlcEngine::new(Arc::clone(&memory));
        let workshop = Workshop::new(
            Arc::clone(&engine),
            Arc::clone(&symbols),
            ModbusMap::new(),
            MemoryConfigStore::new(),
            Arc::clone(&memory),
        );
        let ladder = Arc::clone(&engine);
        let _ = workshop.desk.set(super::desk::Desk {
            modbus: ModbusController::new(
                Arc::clone(&memory),
                ModbusMap::new(),
                Arc::clone(&audit),
            ),
            start: Box::new(move || ladder.start(Quiet).map_err(|e| e.to_string())),
            show: Box::new(|| {}),
        });
        let server = TagServer {
            memory: Arc::clone(&memory),
            symbols: Arc::clone(&symbols),
            log: Arc::clone(&log),
            workshop: Arc::clone(&workshop),
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(Door::new(config, limits, server).serve(listener));
        Self {
            port,
            engine,
            workshop,
            memory,
            symbols,
            audit,
            log,
        }
    }

    /// One finished scan of a running engine, without the engine.
    pub fn scanned(&self) {
        self.memory.set_run_state(PlcRunState::Run);
        self.memory.increment_scan(10);
    }

    pub fn workshop_symbols(&self, tags: Vec<PlcSymbol>) {
        self.symbols.replace(tags);
    }

    /// Actor, action and detail of every audit entry.
    pub fn entries(&self) -> Vec<(String, String, String)> {
        let entries = self.audit.entries().into_iter();
        entries.map(|e| (e.actor, e.action, e.detail)).collect()
    }

    async fn raw(&self, request: &[u8]) -> Reply {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        // The server may answer, and close, before it has taken everything.
        let _ = stream.write_all(request).await;
        read_reply(&mut stream).await
    }

    async fn send(&self, headers: &[(&str, &str)], body: &str) -> Reply {
        self.raw(&http_request("POST", "/mcp", headers, body)).await
    }

    /// A JSON-RPC request in the 2025-11-25 form.
    pub async fn rpc(&self, token: &str, method: &str, params: Value) -> Reply {
        let auth = format!("Bearer {token}");
        let headers = [
            ("Authorization", auth.as_str()),
            ("MCP-Protocol-Version", LEGACY),
        ];
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        self.send(&headers, &body.to_string()).await
    }

    /// The same in the 2026-07-28 form: no handshake, everything per request.
    async fn modern(&self, method: &str, mut params: Value) -> Reply {
        let auth = format!("Bearer {VIEWER}");
        let name = params["name"].as_str().unwrap_or_default().to_string();
        let mut headers = vec![
            ("Authorization", auth.as_str()),
            ("MCP-Protocol-Version", MODERN),
            ("Mcp-Method", method),
        ];
        if !name.is_empty() {
            headers.push(("Mcp-Name", &name));
        }
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": MODERN,
            "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        self.send(&headers, &body.to_string()).await
    }

    pub async fn call(&self, token: &str, tool: &str, arguments: Value) -> Reply {
        self.rpc(
            token,
            "tools/call",
            json!({"name": tool, "arguments": arguments}),
        )
        .await
    }

    async fn read(&self, ids: &[&str]) -> Vec<Value> {
        let arguments = json!({"assetId": "plc-sim", "tagIds": ids});
        let reply = self.call(VIEWER, "read_tag_values", arguments).await;
        reply.data()["values"].as_array().unwrap().clone()
    }
}

#[derive(Debug)]
pub struct Reply {
    status: u16,
    head: String,
    pub body: Value,
    bytes: usize,
}
impl Reply {
    /// The structured result, checked to be the same as the text next to it.
    pub fn data(&self) -> &Value {
        assert_eq!(self.status, 200, "{self:?}");
        let result = &self.body["result"];
        assert_ne!(result["isError"], json!(true), "{self:?}");
        let data = &result["structuredContent"];
        let text = result["content"][0]["text"].as_str().unwrap();
        assert_eq!(&serde_json::from_str::<Value>(text).unwrap(), data);
        data
    }

    /// The code of a tool error.
    pub fn error(&self) -> String {
        let result = &self.body["result"];
        assert_eq!(result["isError"], json!(true), "{self:?}");
        assert!(result.get("structuredContent").is_none());
        let text = result["content"][0]["text"].as_str().unwrap();
        let error: Value = serde_json::from_str(text).unwrap();
        error["code"].as_str().unwrap().to_string()
    }
}

fn http_request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Vec<u8> {
    let mut text = format!("{method} {path} HTTP/1.1\r\n");
    let has = |name: &str| headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
    if !has("host") {
        text.push_str("Host: 127.0.0.1\r\n");
    }
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str("Accept: application/json, text/event-stream\r\n");
    text.push_str("Content-Type: application/json\r\nConnection: close\r\n");
    text.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    text.into_bytes()
}

async fn read_reply(stream: &mut TcpStream) -> Reply {
    let mut received = Vec::new();
    // An error here means that the server closed with input unread.
    let _ = tokio::time::timeout(WAIT, stream.read_to_end(&mut received))
        .await
        .expect("a reply or the end of the connection");
    let text = String::from_utf8(received).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head.split(' ').nth(1).and_then(|s| s.parse().ok());
    Reply {
        status: status.unwrap_or(0),
        head: head.to_ascii_lowercase(),
        body: serde_json::from_str(body).unwrap_or(Value::Null),
        bytes: body.len(),
    }
}

/// The part of JSON Schema that the tools use.
fn conforms(value: &Value, schema: &Value) -> Result<(), String> {
    let fail = |why: &str| Err(format!("{why}: {value} against {schema}"));
    if let Some(allowed) = schema["enum"].as_array() {
        return if allowed.contains(value) {
            Ok(())
        } else {
            fail("enum")
        };
    }
    let is = |name: &str| match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        other => panic!("type {other}"),
    };
    let ok = match &schema["type"] {
        Value::String(name) => is(name),
        Value::Array(names) => names.iter().any(|n| is(n.as_str().unwrap())),
        _ => panic!("schema without a type: {schema}"),
    };
    if !ok {
        return fail("type");
    }
    if let (Some(text), Some(max)) = (value.as_str(), schema["maxLength"].as_u64()) {
        if text.chars().count() as u64 > max {
            return fail("maxLength");
        }
    }
    if let Some(items) = value.as_array() {
        if items.len() as u64 > schema["maxItems"].as_u64().unwrap_or(u64::MAX) {
            return fail("maxItems");
        }
        items
            .iter()
            .try_for_each(|i| conforms(i, &schema["items"]))?;
    }
    if let Some(fields) = value.as_object() {
        // Fields with names of the client all have the one schema.
        if schema["additionalProperties"].is_object() {
            let each = &schema["additionalProperties"];
            return fields.values().try_for_each(|field| conforms(field, each));
        }
        assert_eq!(schema["additionalProperties"], json!(false));
        for name in schema["required"].as_array().unwrap() {
            if !fields.contains_key(name.as_str().unwrap()) {
                return fail("required");
            }
        }
        for (name, field) in fields {
            match schema["properties"].get(name) {
                Some(schema) => conforms(field, schema)?,
                None => return fail("additionalProperties"),
            }
        }
    }
    Ok(())
}

pub fn assert_conforms(tool: &str, data: &Value) {
    let tool = TOOLS.iter().find(|t| t.name == tool).unwrap();
    let schema = Value::Object((**tool.output_schema.as_ref().unwrap()).clone());
    conforms(data, &schema).unwrap();
}

fn wait_until(ready: impl Fn() -> bool) {
    let end = Instant::now() + WAIT;
    while !ready() {
        assert!(Instant::now() < end, "not reached in time");
        std::thread::sleep(Duration::from_millis(1));
    }
}

// ---------------------------------------------------------------------------
// Security
// ---------------------------------------------------------------------------

const LIST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;

fn keep_alive_request() -> String {
    let auth = format!("Bearer {VIEWER}");
    let request = http_request("POST", "/mcp", &[("Authorization", &auth)], LIST);
    String::from_utf8(request)
        .unwrap()
        .replace("Connection: close\r\n", "")
}

/// A controller without the application, and the folder of its file.
struct Desk {
    mcp: Arc<McpController>,
    memory: Arc<PlcMemory>,
    audit: Arc<AuditTrail>,
    dir: std::path::PathBuf,
}
impl Desk {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("plc-mcp-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let memory = PlcMemory::new().into_arc();
        let audit = AuditTrail::new();
        let symbols = SymbolTable::new();
        let shop = workshop(&memory, &symbols);
        let mcp = McpController::new(Arc::clone(&memory), symbols, Arc::clone(&audit), shop);
        Self {
            mcp,
            memory,
            audit,
            dir,
        }
    }

    /// With the file of the window and a port that is free.
    fn open() -> Self {
        let desk = Self::new();
        desk.mcp.open(desk.file());
        desk.mcp.set_port(free_port()).unwrap();
        desk
    }

    fn file(&self) -> std::path::PathBuf {
        self.dir.join("mcp_config.json")
    }

    fn add(&self, id: &str) -> String {
        let all = vec!["*".to_string()];
        let added = self.mcp.add_client(id.into(), Role::Viewer, all, 30);
        added.unwrap().token
    }

    fn list_with(&self, token: &str) -> u16 {
        list_assets_status(self.mcp.status().port, token)
    }

    fn actions(&self) -> Vec<(String, String)> {
        let entries = self.audit.entries().into_iter();
        entries.map(|e| (e.action, e.detail)).collect()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.mcp.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn list_assets_status(port: u16, token: &str) -> u16 {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let auth = format!("Bearer {token}");
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "list_assets", "arguments": {}}});
    let headers = [("Authorization", auth.as_str())];
    let request = http_request("POST", "/mcp", &headers, &body.to_string());
    stream.write_all(&request).unwrap();
    let mut reply = Vec::new();
    let _ = stream.read_to_end(&mut reply);
    String::from_utf8_lossy(&reply[9..12]).parse().unwrap()
}

pub fn fingerprint(lab: &Lab) -> Value {
    json!({"memory": lab.memory.snapshot(), "symbols": lab.symbols.snapshot(),
        "writes": lab.memory.allow_modbus_write(),
        "program": lab.engine.program_snapshot().map(|p| p.hash)})
}
