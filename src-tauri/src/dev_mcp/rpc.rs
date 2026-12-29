//! JSON-RPC and the tools of the server.

use super::*;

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

pub(super) async fn handle_rpc(server: &Server, body: &[u8]) -> Response {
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
        "tools/list" => Ok(json!({"tools": tools()})),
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

pub(super) fn tools() -> Value {
    let tool = |name: &str, description: &str, properties: Value, required: Value| {
        json!({
            "name": name,
            "description": description,
            "inputSchema": {"type": "object", "properties": properties, "required": required},
        })
    };
    let side = json!({"type": "integer", "minimum": 1, "maximum": MAX_WINDOW_SIDE});
    json!([
        tool(
            "ui_eval",
            EVAL_DESCRIPTION,
            json!({"js": {"type": "string", "description": "Function body"}}),
            json!(["js"]),
        ),
        tool(
            "window",
            WINDOW_DESCRIPTION,
            json!({
                "action": {"enum": ["state", "close", "minimize", "restore", "focus", "resize"]},
                "width": side,
                "height": side,
            }),
            json!(["action"]),
        ),
        tool(
            "menu",
            MENU_DESCRIPTION,
            json!({"action": {"enum": ["list", "quit"]}}),
            json!(["action"]),
        ),
        tool(
            "logs",
            LOGS_DESCRIPTION,
            json!({
                "limit": {"type": "integer", "minimum": 1, "maximum": MAX_LOG_LINES,
                    "default": DEFAULT_LOG_LINES},
                "level": {"enum": LOG_LEVELS, "default": "info"},
            }),
            json!([]),
        ),
        tool("plc_state", STATE_DESCRIPTION, json!({}), json!([])),
    ])
}

/// `None` for a tool that is not an app tool.
fn parse_app_call(name: &str, arguments: &Value) -> Option<Result<AppCall, (i32, &'static str)>> {
    let action = arguments.get("action").and_then(Value::as_str);
    let side = |key| {
        arguments
            .get(key)
            .and_then(Value::as_u64)
            .filter(|side| (1..=MAX_WINDOW_SIDE).contains(side))
            .and_then(|side| u32::try_from(side).ok())
    };
    let call = match name {
        "window" => match action {
            Some("state") => Ok(AppCall::WindowState),
            Some("close") => Ok(AppCall::WindowClose),
            Some("minimize") => Ok(AppCall::WindowMinimize),
            Some("restore") => Ok(AppCall::WindowRestore),
            Some("focus") => Ok(AppCall::WindowFocus),
            Some("resize") => match (side("width"), side("height")) {
                (Some(width), Some(height)) => Ok(AppCall::WindowResize { width, height }),
                _ => Err("`width` and `height` must be integers from 1 to 10000"),
            },
            _ => Err("unknown `action` of `window`"),
        },
        "menu" => match action {
            Some("list") => Ok(AppCall::MenuList),
            Some("quit") => Ok(AppCall::MenuQuit),
            _ => Err("unknown `action` of `menu`"),
        },
        "logs" => parse_logs(arguments),
        "plc_state" => Ok(AppCall::PlcState),
        _ => return None,
    };
    Some(call.map_err(|message| (-32602, message)))
}

fn parse_logs(arguments: &Value) -> Result<AppCall, &'static str> {
    let limit = arguments
        .get("limit")
        .map_or(Some(DEFAULT_LOG_LINES), Value::as_u64)
        .filter(|limit| (1..=MAX_LOG_LINES).contains(limit))
        .and_then(|limit| usize::try_from(limit).ok())
        .ok_or("`limit` must be an integer from 1 to 500")?;
    let level = arguments
        .get("level")
        .map_or(Some("info"), Value::as_str)
        .filter(|level| LOG_LEVELS.contains(level))
        .ok_or("`level` must be error, warn, info, debug or trace")?
        .to_string();
    Ok(AppCall::Logs { limit, level })
}

async fn call_tool(server: &Server, params: Option<&Value>) -> Result<Value, (i32, &'static str)> {
    let param = |key| params.and_then(|p| p.get(key)).unwrap_or(&Value::Null);
    let name = param("name").as_str().unwrap_or_default();
    let arguments = param("arguments");
    let outcome = if name == "ui_eval" {
        let js = arguments
            .get("js")
            .and_then(Value::as_str)
            .ok_or((-32602, "`js` must be a string"))?;
        run_js(server, js).await
    } else {
        let call = parse_app_call(name, arguments).ok_or((-32602, "unknown tool"))??;
        run_app_call(server, call).await
    };
    let (text, is_error) = match outcome {
        Ok(value) => (value, false),
        Err(message) => (message, true),
    };
    Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
}

/// Reading a window waits for the main thread, hence a blocking thread and a limit.
async fn run_app_call(server: &Server, call: AppCall) -> Result<String, String> {
    let app = Arc::clone(&server.app);
    let work = tokio::task::spawn_blocking(move || app(call));
    match tokio::time::timeout(server.eval_timeout, work).await {
        Ok(Ok(result)) => result.map(|value| value.to_string()),
        Ok(Err(e)) => Err(format!("the call failed: {e}")),
        Err(_) => Err("timed out waiting for the app; the call may still be carried out".into()),
    }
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
