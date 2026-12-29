//! Both versions of the protocol.

use super::*;

// ---------------------------------------------------------------------------
// Protocol
// ---------------------------------------------------------------------------

#[tokio::test]
async fn protocol_2025_11_25_from_handshake_to_refusal() {
    let lab = Lab::new().await;
    lab.scanned();
    lab.memory.set_coil(0, true).unwrap();
    let client = json!({"protocolVersion": LEGACY, "capabilities": {},
        "clientInfo": {"name": "test", "version": "1"}});
    let init = lab.rpc(VIEWER, "initialize", client).await;
    assert_eq!(init.body["result"]["protocolVersion"], LEGACY);
    assert_eq!(init.body["result"]["serverInfo"]["name"], "plc-ladder-sim");
    assert_eq!(init.body["result"]["capabilities"], json!({"tools": {}}));
    assert!(!init.head.contains("mcp-session-id"));

    let auth = format!("Bearer {VIEWER}");
    let ready = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let ready = lab.send(&[("Authorization", &auth)], ready).await;
    assert_eq!(ready.status, 202);

    let list = lab.rpc(VIEWER, "tools/list", json!({})).await;
    assert_eq!(list.body["result"]["tools"].as_array().unwrap().len(), 4);
    assert!(list.body["result"].get("ttlMs").is_none());

    assert_eq!(lab.read(&["s_q0"]).await[0]["value"], json!(true));
    let refused = json!({"assetId": "plc-sim", "tagIds": ["nope"]});
    let refused = lab.call(VIEWER, "read_tag_values", refused).await;
    assert_eq!(refused.error(), "ACCESS_DENIED");
}

#[tokio::test]
async fn protocol_2026_07_28_without_handshake() {
    let lab = Lab::new().await;
    lab.scanned();
    let discover = lab.modern("server/discover", json!({})).await;
    let versions = &discover.body["result"]["supportedVersions"];
    assert_eq!(
        versions,
        &json!(["2025-06-18", LEGACY, MODERN]),
        "{discover:?}"
    );

    let list = lab.modern("tools/list", json!({})).await;
    let result = &list.body["result"];
    assert_eq!(result["tools"].as_array().unwrap().len(), 4, "{list:?}");
    // Nobody may keep the list for somebody else.
    assert_eq!(result["ttlMs"], 0);
    assert_eq!(result["cacheScope"], "private");
    assert_eq!(result["resultType"], "complete");

    let read = |id: &str| {
        json!({"name": "read_tag_values",
            "arguments": {"assetId": "plc-sim", "tagIds": [id]}})
    };
    let good = lab.modern("tools/call", read("s_q0")).await;
    assert_eq!(good.data()["values"][0]["quality"], "good");
    let refused = lab.modern("tools/call", read("nope")).await;
    assert_eq!(refused.error(), "ACCESS_DENIED");
}

#[tokio::test]
async fn protocol_unknown_revision_is_refused_or_negotiated() {
    let lab = Lab::new().await;
    let auth = format!("Bearer {VIEWER}");
    let headers = [
        ("Authorization", auth.as_str()),
        ("MCP-Protocol-Version", "2099-01-01"),
    ];
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    assert_eq!(lab.send(&headers, body).await.status, 400);

    // By the specification a handshake answers with a revision the server has.
    let client = json!({"protocolVersion": "2024-11-05", "capabilities": {},
        "clientInfo": {"name": "old", "version": "1"}});
    let init = lab
        .send(
            &[("Authorization", &auth)],
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": client})
                .to_string(),
        )
        .await;
    assert_eq!(init.body["result"]["protocolVersion"], LEGACY, "{init:?}");
}

#[tokio::test]
async fn protocol_offers_nothing_but_tools() {
    let lab = Lab::new().await;
    for method in [
        "resources/list",
        "prompts/list",
        "logging/setLevel",
        "tasks/list",
        "write_register",
    ] {
        let reply = lab.rpc(VIEWER, method, json!({"level": "info"})).await;
        assert!(
            reply.body["error"].is_object() || {
                let result = &reply.body["result"];
                result["resources"] == json!([]) || result["prompts"] == json!([])
            },
            "{method}: {reply:?}"
        );
    }
}

#[tokio::test]
async fn protocol_malformed_messages_get_an_answer() {
    let lab = Lab::new().await;
    let auth = format!("Bearer {VIEWER}");
    let deep = "[".repeat(50_000);
    for body in [
        "",
        "{",
        "[]",
        "null",
        "{\"jsonrpc\":\"1.0\"}",
        "\u{0}",
        &deep,
    ] {
        let reply = lab.send(&[("Authorization", &auth)], body).await;
        assert!((400..500).contains(&reply.status), "{body:.20}: {reply:?}");
    }
    let get = http_request("GET", "/mcp", &[("Authorization", &auth)], "");
    assert_eq!(lab.raw(&get).await.status, 405);
    let other = http_request("POST", "/other", &[("Authorization", &auth)], "{}");
    assert_eq!(lab.raw(&other).await.status, 404);
    assert_eq!(lab.rpc(VIEWER, "tools/list", json!({})).await.status, 200);
}

#[tokio::test]
async fn protocol_unknown_method_is_not_repeated_in_the_answer() {
    let lab = Lab::new().await;
    let reply = lab.rpc(VIEWER, "made/up", json!({})).await;
    assert_eq!(reply.body["error"]["code"], -32601, "{reply:?}");
    assert!(!reply.body.to_string().contains("made/up"));
    let entries = lab.entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].2, "target=unknown_method outcome=UNKNOWN_METHOD");
}
