//! Dev-only MCP server with one tool, `ui_eval`, that runs JavaScript in the main
//! window, so an agent can click and read the real app.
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

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tracing::{error, info, warn};

const TOKEN_VAR: &str = "PLC_MCP_TOKEN";
const PORT_VAR: &str = "PLC_MCP_PORT";
const MIN_TOKEN_LEN: usize = 32;
const DEFAULT_PORT: u16 = 5030;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 256 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(10);
const EVAL_TIMEOUT: Duration = Duration::from_secs(10);
/// How long to swallow unread input after the reply, so that closing the socket
/// does not reset the connection before the client has read the answer.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);
const ACCEPT_BACKOFF: Duration = Duration::from_millis(200);
const PROTOCOL_VERSION: &str = "2025-06-18";
const TOOL_NAME: &str = "ui_eval";
const TOOL_DESCRIPTION: &str = "Run JavaScript in the main window of the running app. \
`js` is the body of a synchronous function: use `return` to give back a value, which must \
be JSON-serializable. Promises are not awaited.";

type EvalCallback = Box<dyn Fn(String) + Send>;
type EvalFn = Arc<dyn Fn(String, EvalCallback) -> Result<(), String> + Send + Sync>;

struct Server {
    token: String,
    eval: EvalFn,
    read_timeout: Duration,
    eval_timeout: Duration,
}

struct Config {
    token: String,
    port: u16,
}

#[derive(Debug, thiserror::Error)]
enum ConfigError {
    #[error("PLC_MCP_TOKEN must be at least {MIN_TOKEN_LEN} characters")]
    TokenTooShort,
    #[error("PLC_MCP_PORT must be a port number from 1 to 65535")]
    InvalidPort,
}

/// No token means the server is disabled.
fn config_from(token: Option<&str>, port: Option<&str>) -> Result<Option<Config>, ConfigError> {
    let Some(token) = token else {
        return Ok(None);
    };
    if token.chars().count() < MIN_TOKEN_LEN {
        return Err(ConfigError::TokenTooShort);
    }
    let port = match port {
        None => DEFAULT_PORT,
        Some(text) => match text.parse::<u16>() {
            Ok(port) if port != 0 => port,
            _ => return Err(ConfigError::InvalidPort),
        },
    };
    Ok(Some(Config {
        token: token.to_string(),
        port,
    }))
}

/// Start the server if the environment asks for it. Failures are logged and the
/// app keeps running without the server.
pub fn start_from_env(app: AppHandle) {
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
        eval: webview_eval(app),
        read_timeout: READ_TIMEOUT,
        eval_timeout: EVAL_TIMEOUT,
    });
    tauri::async_runtime::spawn(serve(server, config.port));
}

/// The window is looked up on every call, so a closed window is an error reply.
fn webview_eval(app: AppHandle) -> EvalFn {
    Arc::new(move |script, callback| {
        let window = app
            .get_webview_window("main")
            .ok_or_else(|| "the main window is not available".to_string())?;
        window
            .eval_with_callback(script, callback)
            .map_err(|e| e.to_string())
    })
}

async fn serve(server: Arc<Server>, port: u16) {
    let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
        Ok(listener) => listener,
        Err(e) => {
            error!("dev MCP server not started: cannot bind 127.0.0.1:{port}: {e}");
            return;
        }
    };
    warn!("dev MCP server listening on 127.0.0.1:{port}; the token holder can drive the UI");
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let server = Arc::clone(&server);
                tokio::spawn(async move { handle_connection(&server, stream).await });
            }
            Err(e) => {
                error!("dev MCP server accept failed: {e}");
                tokio::time::sleep(ACCEPT_BACKOFF).await;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// HTTP: one request per connection
// ---------------------------------------------------------------------------

struct Response {
    status: u16,
    body: Option<Value>,
}

impl Response {
    fn error(status: u16, message: &str) -> Self {
        Self {
            status,
            body: Some(json!({ "error": message })),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let reason = match self.status {
            200 => "OK",
            202 => "Accepted",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            405 => "Method Not Allowed",
            408 => "Request Timeout",
            411 => "Length Required",
            413 => "Content Too Large",
            431 => "Request Header Fields Too Large",
            _ => "Error",
        };
        let body = self.body.as_ref().map(Value::to_string).unwrap_or_default();
        let mut head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.status,
            body.len()
        );
        if self.body.is_some() {
            head.push_str("Content-Type: application/json\r\n");
        }
        match self.status {
            401 => head.push_str("WWW-Authenticate: Bearer\r\n"),
            405 => head.push_str("Allow: POST\r\n"),
            _ => {}
        }
        head.push_str("\r\n");
        head.push_str(&body);
        head.into_bytes()
    }
}

async fn handle_connection<S: AsyncRead + AsyncWrite + Unpin>(server: &Server, mut stream: S) {
    let read = read_request(server, &mut stream);
    let response = match tokio::time::timeout(server.read_timeout, read).await {
        Ok(Ok(body)) => handle_rpc(server, &body).await,
        Ok(Err(Some(refusal))) => refusal,
        // The client went away without sending anything.
        Ok(Err(None)) => return,
        Err(_) => Response::error(408, "request not received in time"),
    };
    // A failed write means the client is gone; there is nobody left to tell.
    if stream.write_all(&response.encode()).await.is_err() || stream.shutdown().await.is_err() {
        return;
    }
    let mut unread = (&mut stream).take((MAX_HEADER_BYTES + MAX_BODY_BYTES) as u64);
    let _ = tokio::time::timeout(
        DRAIN_TIMEOUT,
        tokio::io::copy(&mut unread, &mut tokio::io::sink()),
    )
    .await;
}

/// Read and vet one request, returning its body. `Err(None)` closes without a
/// reply.
async fn read_request<S: AsyncRead + Unpin>(
    server: &Server,
    stream: &mut S,
) -> Result<Vec<u8>, Option<Response>> {
    let mut received = Vec::new();
    let head_len = loop {
        if let Some(at) = received.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if received.len() >= MAX_HEADER_BYTES {
            break MAX_HEADER_BYTES;
        }
        if read_more(stream, &mut received).await? == 0 {
            return Err((!received.is_empty()).then(|| Response::error(400, "incomplete request")));
        }
    };
    let body_start = head_len + 4;
    if body_start > MAX_HEADER_BYTES {
        return Err(Some(Response::error(431, "header block too large")));
    }
    let length = received
        .get(..head_len)
        .ok_or_else(|| Response::error(400, "incomplete request"))
        .and_then(|head| vet_head(&server.token, head))?;

    let end = body_start + length;
    while received.len() < end {
        if read_more(stream, &mut received).await? == 0 {
            return Err(Some(Response::error(400, "incomplete body")));
        }
    }
    received
        .get(body_start..end)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| Some(Response::error(400, "incomplete body")))
}

async fn read_more<S: AsyncRead + Unpin>(
    stream: &mut S,
    received: &mut Vec<u8>,
) -> Result<usize, Option<Response>> {
    let mut chunk = [0u8; 4096];
    let count = stream.read(&mut chunk).await.map_err(|_| None)?;
    received.extend_from_slice(chunk.get(..count).unwrap_or_default());
    Ok(count)
}

/// Check the request line and headers, returning the body length. The order is
/// fixed: Host and Origin, token, path and method, body length.
fn vet_head(token: &str, head: &[u8]) -> Result<usize, Response> {
    let bad = |message| Response::error(400, message);
    let head = std::str::from_utf8(head).map_err(|_| bad("headers are not UTF-8"))?;
    let mut lines = head.split("\r\n");

    let mut request_line = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(path), Some(version), None) = (
        request_line.next(),
        request_line.next(),
        request_line.next(),
        request_line.next(),
    ) else {
        return Err(bad("bad request line"));
    };
    if method.is_empty() || !version.starts_with("HTTP/1.") {
        return Err(bad("bad request line"));
    }

    let (mut host, mut authorization, mut length) = (None, None, None);
    let (mut has_origin, mut has_transfer_encoding) = (false, false);
    for line in lines {
        let (name, value) = line.split_once(':').ok_or_else(|| bad("bad header"))?;
        if name.is_empty() || name.contains(char::is_whitespace) || line.contains(['\r', '\n']) {
            return Err(bad("bad header"));
        }
        let value = value.trim_matches([' ', '\t']);
        let slot = if name.eq_ignore_ascii_case("host") {
            &mut host
        } else if name.eq_ignore_ascii_case("authorization") {
            &mut authorization
        } else if name.eq_ignore_ascii_case("content-length") {
            &mut length
        } else {
            has_origin |= name.eq_ignore_ascii_case("origin");
            has_transfer_encoding |= name.eq_ignore_ascii_case("transfer-encoding");
            continue;
        };
        if slot.replace(value).is_some() {
            return Err(bad("duplicate header"));
        }
    }

    if has_origin || !host.is_some_and(is_loopback_host) {
        return Err(Response::error(403, "forbidden"));
    }
    if !authorization.is_some_and(|value| token_matches(token, value)) {
        return Err(Response::error(401, "missing or wrong token"));
    }
    if path != "/mcp" {
        return Err(Response::error(404, "not found"));
    }
    if method != "POST" {
        return Err(Response::error(405, "method not allowed"));
    }
    if has_transfer_encoding {
        return Err(bad("Transfer-Encoding is not supported"));
    }
    let length = length.ok_or_else(|| Response::error(411, "Content-Length is required"))?;
    if length.is_empty() || !length.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad("bad Content-Length"));
    }
    match length.parse::<usize>() {
        Ok(length) if length <= MAX_BODY_BYTES => Ok(length),
        _ => Err(Response::error(413, "body too large")),
    }
}

fn is_loopback_host(host: &str) -> bool {
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    matches!(name, "127.0.0.1" | "localhost")
        && port.map_or(true, |p| {
            !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Digests are compared, so timing does not reveal how much of the token matched.
fn token_matches(expected: &str, authorization: &str) -> bool {
    authorization
        .split_once(' ')
        .is_some_and(|(scheme, received)| {
            scheme.eq_ignore_ascii_case("Bearer")
                && Sha256::digest(received.trim().as_bytes()) == Sha256::digest(expected.as_bytes())
        })
}

// ---------------------------------------------------------------------------
// JSON-RPC
// ---------------------------------------------------------------------------

fn rpc_error(status: u16, id: Value, code: i32, message: &str) -> Response {
    Response {
        status,
        body: Some(
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
        ),
    }
}

async fn handle_rpc(server: &Server, body: &[u8]) -> Response {
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return rpc_error(400, Value::Null, -32700, "parse error");
    };
    let invalid = || rpc_error(400, Value::Null, -32600, "invalid request");
    // `get` returns None for anything but an object, batch arrays included.
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return invalid();
    }
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return invalid();
    };
    let id = match message.get("id") {
        // A notification is acknowledged and never runs anything.
        None => {
            return Response {
                status: 202,
                body: None,
            }
        }
        Some(id) if id.is_string() || id.is_number() => id.clone(),
        Some(_) => return invalid(),
    };

    let outcome = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "plc-ladder-sim-dev", "version": env!("CARGO_PKG_VERSION")},
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": [{
            "name": TOOL_NAME,
            "description": TOOL_DESCRIPTION,
            "inputSchema": {
                "type": "object",
                "properties": {"js": {"type": "string", "description": "Function body"}},
                "required": ["js"],
            },
        }]})),
        "tools/call" => call_tool(server, message.get("params")).await,
        _ => Err((-32601, "method not found")),
    };
    match outcome {
        Ok(result) => Response {
            status: 200,
            body: Some(json!({"jsonrpc": "2.0", "id": id, "result": result})),
        },
        Err((code, text)) => rpc_error(200, id, code, text),
    }
}

async fn call_tool(server: &Server, params: Option<&Value>) -> Result<Value, (i32, &'static str)> {
    let param = |key| params.and_then(|p| p.get(key));
    if param("name").and_then(Value::as_str) != Some(TOOL_NAME) {
        return Err((-32602, "unknown tool"));
    }
    let js = param("arguments")
        .and_then(|a| a.get("js"))
        .and_then(Value::as_str)
        .ok_or((-32602, "`js` must be a string"))?;
    let (text, is_error) = match run_js(server, js).await {
        Ok(value) => (value, false),
        Err(message) => (message, true),
    };
    Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
}

// ---------------------------------------------------------------------------
// Evaluation in the webview
// ---------------------------------------------------------------------------

/// Splice `js` into a script that always evaluates to one JSON string: the
/// webview must never have to serialize an arbitrary value. The page CSP forbids
/// `eval`, so the code is part of the script source. The newlines keep a trailing
/// line comment in `js` from swallowing the closing brace.
fn wrap(js: &str) -> String {
    format!(
        r#"(function () {{
  try {{
    var value = (function () {{
{js}
    }})();
    if (value !== null && (typeof value === "object" || typeof value === "function")
        && typeof value.then === "function") {{
      return JSON.stringify({{ error: "the script returned a promise; promises are not awaited" }});
    }}
    var text = JSON.stringify(value === undefined ? null : value);
    if (text === undefined) {{
      return JSON.stringify({{ error: "the returned value cannot be serialized to JSON" }});
    }}
    return '{{"value":' + text + '}}';
  }} catch (e) {{
    var message = "the script threw a value that cannot be printed";
    try {{ message = String(e); }} catch (ignored) {{}}
    return JSON.stringify({{ error: message }});
  }}
}})()"#
    )
}

/// Run `js` and return its value as JSON text.
async fn run_js(server: &Server, js: &str) -> Result<String, String> {
    let (sender, mut receiver) = tokio::sync::mpsc::channel::<String>(1);
    let callback: EvalCallback = Box::new(move |output| {
        // Only the first answer counts, and this runs on the main thread, so
        // it must not block.
        let _ = sender.try_send(output);
    });
    (server.eval)(wrap(js), callback)?;
    match tokio::time::timeout(server.eval_timeout, receiver.recv()).await {
        Ok(Some(output)) => decode(&output),
        Ok(None) => Err(
            "the webview dropped the script without answering; the page may still be loading"
                .to_string(),
        ),
        Err(_) => Err("timed out waiting for the webview; the script may still be running".into()),
    }
}

/// The callback text is a JSON string that itself holds the envelope.
fn decode(output: &str) -> Result<String, String> {
    if output.is_empty() {
        return Err("no result from the webview; the JS probably has a syntax error".to_string());
    }
    let unexpected = || "unexpected result from the webview".to_string();
    let inner: String = serde_json::from_str(output).map_err(|_| unexpected())?;
    let envelope: Value = serde_json::from_str(&inner).map_err(|_| unexpected())?;
    if let Some(message) = envelope.get("error").and_then(Value::as_str) {
        return Err(message.to_string());
    }
    envelope
        .get("value")
        .map(Value::to_string)
        .ok_or_else(unexpected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    /// What the fake webview does with a script.
    #[derive(Clone)]
    enum Webview {
        /// Calls back with this envelope, encoded as the webview encodes a string.
        Envelope(&'static str),
        /// Calls back with this raw text.
        Raw(&'static str),
        DropCallback,
        Fail,
        Silent,
    }

    struct Fixture {
        server: Server,
        calls: Arc<AtomicUsize>,
        scripts: Arc<Mutex<Vec<String>>>,
    }

    fn fixture(behavior: Webview) -> Fixture {
        let calls = Arc::new(AtomicUsize::new(0));
        let scripts = Arc::new(Mutex::new(Vec::new()));
        let kept: Arc<Mutex<Vec<EvalCallback>>> = Arc::new(Mutex::new(Vec::new()));
        let (seen_calls, seen_scripts) = (Arc::clone(&calls), Arc::clone(&scripts));
        let eval: EvalFn = Arc::new(move |script, callback| {
            seen_calls.fetch_add(1, Ordering::SeqCst);
            seen_scripts.lock().unwrap().push(script);
            match behavior {
                Webview::Envelope(envelope) => callback(serde_json::to_string(envelope).unwrap()),
                Webview::Raw(text) => callback(text.to_string()),
                Webview::DropCallback => drop(callback),
                Webview::Fail => return Err("no window".to_string()),
                Webview::Silent => kept.lock().unwrap().push(callback),
            }
            Ok(())
        });
        Fixture {
            server: Server {
                token: TOKEN.to_string(),
                eval,
                read_timeout: Duration::from_millis(200),
                eval_timeout: Duration::from_millis(20),
            },
            calls,
            scripts,
        }
    }

    impl Fixture {
        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    struct Reply {
        status: u16,
        head: String,
        body: String,
    }

    impl Reply {
        fn json(&self) -> Value {
            serde_json::from_str(&self.body).unwrap()
        }
    }

    /// Feed raw bytes to the handler and collect the reply. With `close` the
    /// client ends its side after writing; without it the connection stays open.
    async fn exchange(server: &Server, raw: &[u8], close: bool) -> Option<Reply> {
        let (mut client, served) = tokio::io::duplex(1 << 20);
        let talk = async {
            client.write_all(raw).await.unwrap();
            if close {
                client.shutdown().await.unwrap();
            }
            let mut out = Vec::new();
            client.read_to_end(&mut out).await.unwrap();
            out
        };
        let (out, ()) = tokio::join!(talk, handle_connection(server, served));
        if out.is_empty() {
            return None;
        }
        let text = String::from_utf8(out).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        Some(Reply {
            status,
            head: head.to_string(),
            body: body.to_string(),
        })
    }

    async fn send(server: &Server, raw: &[u8]) -> Reply {
        exchange(server, raw, true).await.expect("no reply")
    }

    fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Vec<u8> {
        let mut out = format!("{method} {path} HTTP/1.1\r\n");
        for (name, value) in headers {
            out.push_str(&format!("{name}: {value}\r\n"));
        }
        out.push_str("\r\n");
        out.push_str(body);
        out.into_bytes()
    }

    fn post_with(headers: &[(&str, &str)], body: &str) -> Vec<u8> {
        let length = body.len().to_string();
        let mut all = headers.to_vec();
        all.push(("Content-Length", &length));
        request("POST", "/mcp", &all, body)
    }

    fn post(body: &str) -> Vec<u8> {
        let auth = format!("Bearer {TOKEN}");
        post_with(
            &[("Host", "127.0.0.1:5030"), ("Authorization", &auth)],
            body,
        )
    }

    fn eval_call() -> String {
        tool_call(json!({"name": "ui_eval", "arguments": {"js": "return 1 // one"}}))
    }

    fn tool_call(params: Value) -> String {
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": params}).to_string()
    }

    #[tokio::test]
    async fn bad_token_is_rejected_before_eval() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let wrong = format!("Bearer {}", "f".repeat(32));
        let basic = format!("Basic {TOKEN}");
        let prefix = format!("Bearer {}", &TOKEN[..31]);
        for auth in [None, Some(wrong), Some(basic), Some(prefix)] {
            let mut headers = vec![("Host", "127.0.0.1:5030")];
            if let Some(value) = auth.as_deref() {
                headers.push(("Authorization", value));
            }
            let reply = send(&f.server, &post_with(&headers, &eval_call())).await;
            assert_eq!(reply.status, 401, "{auth:?}");
        }
        assert_eq!(f.calls(), 0);
    }

    #[tokio::test]
    async fn any_origin_is_forbidden() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let auth = format!("Bearer {TOKEN}");
        for origin in ["http://localhost:1500", "null", ""] {
            let headers = [
                ("Host", "127.0.0.1:5030"),
                ("Authorization", auth.as_str()),
                ("oRiGiN", origin),
            ];
            let reply = send(&f.server, &post_with(&headers, &eval_call())).await;
            assert_eq!(reply.status, 403, "{origin:?}");
        }
        assert_eq!(f.calls(), 0);
    }

    #[tokio::test]
    async fn only_loopback_hosts_are_accepted() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let auth = format!("Bearer {TOKEN}");
        for host in [
            None,
            Some("evil.example"),
            Some("127.0.0.1.evil.example"),
            Some("localhost.evil.example:5030"),
            Some("127.0.0.1:"),
            Some("127.0.0.1:5030x"),
        ] {
            let mut headers = vec![("Authorization", auth.as_str())];
            if let Some(value) = host {
                headers.push(("Host", value));
            }
            let reply = send(&f.server, &post_with(&headers, &eval_call())).await;
            assert_eq!(reply.status, 403, "{host:?}");
        }
        assert_eq!(f.calls(), 0);

        for host in ["127.0.0.1:5030", "localhost:5030", "127.0.0.1", "localhost"] {
            let headers = [("host", host), ("authorization", auth.as_str())];
            let reply = send(&f.server, &post_with(&headers, &eval_call())).await;
            assert_eq!(reply.status, 200, "{host}");
        }
        assert_eq!(f.calls(), 4);
    }

    #[tokio::test]
    async fn malformed_requests_get_an_error_or_a_clean_close() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let auth = format!("Bearer {TOKEN}");
        let base = format!("POST /mcp HTTP/1.1\r\nHost: localhost\r\nAuthorization: {auth}\r\n");
        let body = eval_call();
        let length = body.len();

        let mut cases: Vec<(&str, Vec<u8>)> = vec![
            ("garbage request line", b"nonsense\r\n\r\n".to_vec()),
            ("empty head", b"\r\n\r\n".to_vec()),
            (
                "non-UTF-8 header",
                b"POST /mcp HTTP/1.1\r\nX: \xff\xfe\r\n\r\n".to_vec(),
            ),
            (
                "header without colon",
                format!("{base}broken\r\n\r\n").into_bytes(),
            ),
            (
                "space before colon",
                format!("{base}X : 1\r\n\r\n").into_bytes(),
            ),
            (
                "bare newline in head",
                format!("{base}X: 1\nOrigin: a\r\n\r\n").into_bytes(),
            ),
            ("missing length", format!("{base}\r\n{body}").into_bytes()),
            (
                "duplicate length",
                format!("{base}Content-Length: {length}\r\ncontent-length: {length}\r\n\r\n{body}")
                    .into_bytes(),
            ),
            (
                "duplicate host",
                format!("{base}Host: localhost\r\nContent-Length: {length}\r\n\r\n{body}")
                    .into_bytes(),
            ),
            (
                "duplicate authorization",
                format!("{base}Authorization: {auth}\r\nContent-Length: {length}\r\n\r\n{body}")
                    .into_bytes(),
            ),
            (
                "transfer encoding",
                format!(
                    "{base}Transfer-Encoding: chunked\r\nContent-Length: {length}\r\n\r\n{body}"
                )
                .into_bytes(),
            ),
            ("eof in head", b"POST /mcp HTTP/1.1\r\nHost: local".to_vec()),
            (
                "eof in body",
                format!("{base}Content-Length: {}\r\n\r\n{body}", length + 1).into_bytes(),
            ),
        ];
        for bad in ["abc", "-1", "+5", "", "1 1", "0x10"] {
            cases.push((
                "bad length",
                format!("{base}Content-Length: {bad}\r\n\r\n{body}").into_bytes(),
            ));
        }
        for (name, raw) in cases {
            if let Some(reply) = exchange(&f.server, &raw, true).await {
                assert!((400..500).contains(&reply.status), "{name}: {}", reply.head);
            }
        }
        assert!(exchange(&f.server, b"", true).await.is_none());
        assert_eq!(f.calls(), 0);
    }

    #[tokio::test]
    async fn oversized_and_stalled_requests_are_refused() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let auth = format!("Bearer {TOKEN}");

        let huge = format!("POST /mcp HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(17 * 1024));
        assert_eq!(send(&f.server, huge.as_bytes()).await.status, 431);
        let endless = vec![b'a'; 64 * 1024];
        assert_eq!(send(&f.server, &endless).await.status, 431);

        for length in ["262145", "99999999999999999999999999"] {
            let headers = [
                ("Host", "localhost"),
                ("Authorization", auth.as_str()),
                ("Content-Length", length),
            ];
            let raw = request("POST", "/mcp", &headers, "{}");
            assert_eq!(send(&f.server, &raw).await.status, 413, "{length}");
        }

        let stalled = exchange(&f.server, b"POST /mcp HTTP/1.1\r\n", false).await;
        assert_eq!(stalled.expect("no reply").status, 408);
        assert_eq!(f.calls(), 0);
    }

    #[tokio::test]
    async fn other_paths_and_methods() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let auth = format!("Bearer {TOKEN}");
        let headers = [("Host", "localhost"), ("Authorization", auth.as_str())];
        for path in ["/", "/mcp/", "/mcp?x=1", "/other"] {
            let reply = send(&f.server, &request("POST", path, &headers, "")).await;
            assert_eq!(reply.status, 404, "{path}");
        }
        for method in ["GET", "DELETE"] {
            let reply = send(&f.server, &request(method, "/mcp", &headers, "")).await;
            assert_eq!(reply.status, 405, "{method}");
        }
        assert_eq!(f.calls(), 0);
    }

    #[tokio::test]
    async fn handshake_methods() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));

        let init = json!({"jsonrpc": "2.0", "id": "a", "method": "initialize",
            "params": {"protocolVersion": "2024-11-05"}});
        let reply = send(&f.server, &post(&init.to_string())).await;
        assert_eq!(reply.status, 200);
        assert!(reply.head.contains("Content-Type: application/json"));
        assert!(reply.head.contains("Connection: close"));
        assert!(reply
            .head
            .contains(&format!("Content-Length: {}", reply.body.len())));
        let answer = reply.json();
        assert_eq!(answer["id"], "a");
        assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");
        assert!(answer["result"]["capabilities"]["tools"].is_object());
        assert!(answer["result"]["serverInfo"]["name"].is_string());
        assert_eq!(
            answer["result"]["serverInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );

        let ping = r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#;
        assert_eq!(
            send(&f.server, &post(ping)).await.json()["result"],
            json!({})
        );

        let list = r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#;
        let tools = send(&f.server, &post(list)).await.json()["result"]["tools"].clone();
        assert_eq!(tools.as_array().map(Vec::len), Some(1));
        assert_eq!(tools[0]["name"], "ui_eval");
        assert_eq!(tools[0]["inputSchema"]["required"], json!(["js"]));
        assert_eq!(
            tools[0]["inputSchema"]["properties"]["js"]["type"],
            "string"
        );

        let done = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        let reply = send(&f.server, &post(done)).await;
        assert_eq!((reply.status, reply.body.as_str()), (202, ""));
        assert!(reply.head.contains("Content-Length: 0"));
    }

    #[tokio::test]
    async fn notification_never_runs_a_tool() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let call = json!({"jsonrpc": "2.0", "method": "tools/call",
            "params": {"name": "ui_eval", "arguments": {"js": "return 1"}}});
        let reply = send(&f.server, &post(&call.to_string())).await;
        assert_eq!((reply.status, reply.body.as_str()), (202, ""));
        assert_eq!(f.calls(), 0);
    }

    #[tokio::test]
    async fn json_rpc_errors() {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let cases = [
            ("{".to_string(), 400, -32700),
            (String::new(), 400, -32700),
            (format!("[{}]", eval_call()), 400, -32600),
            ("3".to_string(), 400, -32600),
            (
                r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#.to_string(),
                400,
                -32600,
            ),
            (r#"{"id":1,"method":"ping"}"#.to_string(), 400, -32600),
            (r#"{"jsonrpc":"2.0","id":1}"#.to_string(), 400, -32600),
            (
                r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#.to_string(),
                400,
                -32600,
            ),
            (
                r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#.to_string(),
                400,
                -32600,
            ),
            (
                r#"{"jsonrpc":"2.0","id":1,"method":"nope"}"#.to_string(),
                200,
                -32601,
            ),
            (
                tool_call(json!({"name": "other", "arguments": {"js": "1"}})),
                200,
                -32602,
            ),
            (tool_call(json!({"name": "ui_eval"})), 200, -32602),
            (
                tool_call(json!({"name": "ui_eval", "arguments": {}})),
                200,
                -32602,
            ),
            (
                tool_call(json!({"name": "ui_eval", "arguments": {"js": 5}})),
                200,
                -32602,
            ),
            (
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call"}"#.to_string(),
                200,
                -32602,
            ),
        ];
        for (body, status, code) in cases {
            let reply = send(&f.server, &post(&body)).await;
            assert_eq!(reply.status, status, "{body}");
            assert_eq!(reply.json()["error"]["code"], code, "{body}");
        }
        assert_eq!(f.calls(), 0);
    }

    async fn tool_result(f: &Fixture) -> (bool, String) {
        let reply = send(&f.server, &post(&eval_call())).await;
        assert_eq!(reply.status, 200);
        let answer = reply.json();
        assert_eq!(answer["id"], 7);
        let result = &answer["result"];
        (
            result["isError"].as_bool().unwrap(),
            result["content"][0]["text"].as_str().unwrap().to_string(),
        )
    }

    #[tokio::test]
    async fn ui_eval_returns_the_value() {
        let f = fixture(Webview::Envelope(r#"{"value":{"a":[1,"b",null]}}"#));
        let (is_error, text) = tool_result(&f).await;
        assert!(!is_error, "{text}");
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            json!({"a": [1, "b", null]})
        );
        let scripts = f.scripts.lock().unwrap();
        // The closing brace sits on its own line, after the trailing comment.
        assert!(scripts[0].contains("\nreturn 1 // one\n"), "{}", scripts[0]);
    }

    #[tokio::test]
    async fn ui_eval_failures_are_tool_errors() {
        let cases = [
            (Webview::Envelope(r#"{"error":"Error: boom"}"#), "boom"),
            (Webview::Raw(""), "syntax error"),
            (Webview::Raw("12"), "unexpected"),
            (Webview::Envelope("not json"), "unexpected"),
            (Webview::Envelope("{}"), "unexpected"),
            (Webview::DropCallback, "dropped"),
            (Webview::Fail, "no window"),
            (Webview::Silent, "may still be running"),
        ];
        for (behavior, needle) in cases {
            let f = fixture(behavior);
            let (is_error, text) = tool_result(&f).await;
            assert!(is_error, "{needle}: {text}");
            assert!(text.contains(needle), "{needle}: {text}");
        }
    }

    #[test]
    fn configuration() {
        assert!(matches!(config_from(None, None), Ok(None)));
        assert!(matches!(config_from(None, Some("abc")), Ok(None)));
        let short = "a".repeat(31);
        for token in ["", short.as_str()] {
            assert!(matches!(
                config_from(Some(token), None),
                Err(ConfigError::TokenTooShort)
            ));
        }
        for port in ["0", "abc", "", "65536", "-1"] {
            assert!(
                matches!(
                    config_from(Some(TOKEN), Some(port)),
                    Err(ConfigError::InvalidPort)
                ),
                "{port:?}"
            );
        }
        assert!(matches!(
            config_from(Some(TOKEN), None),
            Ok(Some(Config { port: DEFAULT_PORT, ref token })) if token == TOKEN
        ));
        assert_eq!(DEFAULT_PORT, 5030);
        assert!(matches!(
            config_from(Some(TOKEN), Some("6000")),
            Ok(Some(Config { port: 6000, .. }))
        ));
    }
}
