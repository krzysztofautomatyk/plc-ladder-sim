//! Dev-only MCP server with one tool, `ui_eval`, that runs JavaScript in the main
//! window.

use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};

const DEFAULT_PORT: u16 = 5030;
const READ_TIMEOUT: Duration = Duration::from_secs(10);
const EVAL_TIMEOUT: Duration = Duration::from_secs(10);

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
    #[error("PLC_MCP_TOKEN is too short")]
    TokenTooShort,
    #[error("PLC_MCP_PORT is not a port number")]
    InvalidPort,
}

fn config_from(_token: Option<&str>, _port: Option<&str>) -> Result<Option<Config>, ConfigError> {
    Ok(None)
}

async fn handle_connection<S: AsyncRead + AsyncWrite + Unpin>(_server: &Server, _stream: S) {}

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
