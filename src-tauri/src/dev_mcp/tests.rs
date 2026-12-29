//! Tests of `dev_mcp`.

mod door;
mod protocol;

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
    app_calls: Arc<Mutex<Vec<AppCall>>>,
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
    let app_calls = Arc::new(Mutex::new(Vec::new()));
    let seen_app_calls = Arc::clone(&app_calls);
    let app: AppFn = Arc::new(move |call| {
        seen_app_calls.lock().unwrap().push(call);
        Ok(json!({"done": true}))
    });
    Fixture {
        server: Server {
            token: TOKEN.to_string(),
            eval,
            app,
            read_timeout: Duration::from_millis(200),
            eval_timeout: Duration::from_millis(200),
        },
        calls,
        scripts,
        app_calls,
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

async fn call(f: &Fixture, name: &str, arguments: Value) -> Value {
    let body = tool_call(json!({"name": name, "arguments": arguments}));
    send(&f.server, &post(&body)).await.json()
}
