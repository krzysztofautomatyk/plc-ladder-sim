//! Handshake, errors and the tools.

use super::*;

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
    let names: Vec<_> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| {
            assert_eq!(tool["inputSchema"]["type"], "object");
            assert!(tool["description"].is_string());
            tool["name"].as_str().unwrap()
        })
        .collect();
    assert_eq!(names, ["ui_eval", "window", "menu", "logs", "plc_state"]);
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

#[tokio::test]
async fn app_tools_reach_the_app_and_run_no_javascript() {
    let logs = |limit, level: &str| AppCall::Logs {
        limit,
        level: level.to_string(),
    };
    let cases = [
        ("window", json!({"action": "state"}), AppCall::WindowState),
        ("window", json!({"action": "close"}), AppCall::WindowClose),
        (
            "window",
            json!({"action": "minimize"}),
            AppCall::WindowMinimize,
        ),
        (
            "window",
            json!({"action": "restore"}),
            AppCall::WindowRestore,
        ),
        ("window", json!({"action": "focus"}), AppCall::WindowFocus),
        (
            "window",
            json!({"action": "resize", "width": 1024, "height": 700}),
            AppCall::WindowResize {
                width: 1024,
                height: 700,
            },
        ),
        ("menu", json!({"action": "list"}), AppCall::MenuList),
        ("menu", json!({"action": "quit"}), AppCall::MenuQuit),
        ("logs", json!({}), logs(50, "info")),
        (
            "logs",
            json!({"limit": 5, "level": "error"}),
            logs(5, "error"),
        ),
        ("plc_state", json!({}), AppCall::PlcState),
    ];
    for (name, arguments, expected) in cases {
        let f = fixture(Webview::Envelope(r#"{"value":1}"#));
        let answer = call(&f, name, arguments.clone()).await;
        assert_eq!(answer["result"]["isError"], false, "{name} {arguments}");
        assert_eq!(answer["result"]["content"][0]["text"], r#"{"done":true}"#);
        assert_eq!(*f.app_calls.lock().unwrap(), [expected]);
        assert_eq!(f.calls(), 0);
    }
}

#[tokio::test]
async fn tools_without_arguments_accept_none() {
    let f = fixture(Webview::Silent);
    let body = tool_call(json!({"name": "plc_state"}));
    let answer = send(&f.server, &post(&body)).await.json();
    assert_eq!(answer["result"]["isError"], false);
}

#[tokio::test]
async fn bad_app_tool_arguments_do_nothing() {
    let f = fixture(Webview::Envelope(r#"{"value":1}"#));
    let cases = [
        ("window", json!({})),
        ("window", json!({"action": "destroy"})),
        ("window", json!({"action": 1})),
        ("window", json!({"action": "resize"})),
        (
            "window",
            json!({"action": "resize", "width": 0, "height": 700}),
        ),
        (
            "window",
            json!({"action": "resize", "width": 1024, "height": 100_000}),
        ),
        (
            "window",
            json!({"action": "resize", "width": "1024", "height": 700}),
        ),
        ("menu", json!({})),
        ("menu", json!({"action": "File"})),
        ("logs", json!({"limit": 0})),
        ("logs", json!({"limit": -1})),
        ("logs", json!({"limit": 1000})),
        ("logs", json!({"level": "loud"})),
    ];
    for (name, arguments) in cases {
        let answer = call(&f, name, arguments.clone()).await;
        assert_eq!(answer["error"]["code"], -32602, "{name} {arguments}");
    }
    assert!(f.app_calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn app_failures_and_hangs_are_tool_errors() {
    let mut f = fixture(Webview::Silent);
    f.server.app = Arc::new(|_| Err("no window".to_string()));
    let answer = call(&f, "window", json!({"action": "close"})).await;
    assert_eq!(answer["result"]["isError"], true);
    assert_eq!(answer["result"]["content"][0]["text"], "no window");

    f.server.eval_timeout = Duration::from_millis(20);
    f.server.app = Arc::new(|_| {
        std::thread::sleep(Duration::from_millis(200));
        Ok(Value::Null)
    });
    let answer = call(&f, "window", json!({"action": "state"})).await;
    assert_eq!(answer["result"]["isError"], true);
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("timed out"), "{text}");
}

#[tokio::test]
async fn a_bad_token_never_reaches_the_app() {
    let f = fixture(Webview::Silent);
    let body = tool_call(json!({"name": "window", "arguments": {"action": "close"}}));
    let headers = [
        ("Host", "127.0.0.1:5030"),
        ("Authorization", "Bearer wrong"),
    ];
    assert_eq!(
        send(&f.server, &post_with(&headers, &body)).await.status,
        401
    );
    assert!(f.app_calls.lock().unwrap().is_empty());
}
