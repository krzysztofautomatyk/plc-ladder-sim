//! Who may do what, and what never leaks.

use super::*;

#[tokio::test]
async fn security_requests_without_a_valid_token_are_refused() {
    let lab = Lab::new().await;
    let refused = |reply: &Reply| {
        assert_eq!(reply.status, 401, "{reply:?}");
        assert_eq!(reply.body, json!({"error": "missing or wrong token"}));
        assert!(reply.head.contains("www-authenticate: bearer"));
        assert!(reply.head.contains("connection: close"));
    };
    refused(&lab.send(&[], LIST).await);
    let wrong = [
        format!("Bearer {VIEWER}x"),
        format!("Bearer {EXPIRED}"),
        format!("Basic {VIEWER}"),
        format!("Bearer {}", digest(VIEWER)),
        VIEWER.to_string(),
        "Bearer".to_string(),
        "Bearer ".to_string(),
    ];
    for header in &wrong {
        refused(&lab.send(&[("Authorization", header)], LIST).await);
    }
    // Two headers: which one counts would be a guess.
    let good = format!("Bearer {VIEWER}");
    refused(
        &lab.send(&[("Authorization", &good), ("Authorization", &good)], LIST)
            .await,
    );
}

#[tokio::test]
async fn security_foreign_host_and_any_origin_are_refused() {
    let lab = Lab::new().await;
    let auth = format!("Bearer {VIEWER}");
    for (name, value) in [
        ("Host", "evil.example"),
        ("Host", "127.0.0.1.evil.example"),
        ("Host", "192.168.1.5:5031"),
        ("Origin", "https://evil.example"),
        ("Origin", "http://127.0.0.1"),
        ("Origin", "null"),
    ] {
        let reply = lab
            .send(&[("Authorization", &auth), (name, value)], LIST)
            .await;
        assert_eq!(reply.status, 403, "{name}: {value}");
    }
    for host in ["localhost:5031", "127.0.0.1:5031"] {
        let reply = lab
            .send(&[("Authorization", &auth), ("Host", host)], LIST)
            .await;
        assert_eq!(reply.status, 200, "{host}");
    }
}

#[tokio::test]
async fn security_scope_covers_every_tool_and_every_item() {
    let lab = Lab::new().await;
    let read = |ids: Value| json!({"assetId": "plc-sim", "tagIds": ids});
    let mut texts = Vec::new();
    for ids in [
        json!(["s_i0"]),
        json!(["no_such_tag"]),
        json!(["not_in_table"]),
        json!(["s_q0", "s_i0"]),
    ] {
        for tool in ["read_tag_values", "describe_tags"] {
            let mut reply = lab.call(LIMITED, tool, read(ids.clone())).await;
            assert_eq!(reply.error(), "ACCESS_DENIED");
            let text = reply.body["result"]["content"][0]["text"].take();
            let mut error: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
            error["correlationId"] = Value::Null;
            texts.push(error);
        }
    }
    // Forbidden and unknown look the same.
    assert!(texts.iter().all(|t| *t == texts[0]));
    let other = json!({"assetId": "plant-2"});
    let other = lab.call(LIMITED, "get_data_health", other).await;
    assert_eq!(other.error(), "ACCESS_DENIED");

    lab.call(LIMITED, "read_tag_values", read(json!(["s_q0"])))
        .await
        .data();
    let all = lab
        .call(LIMITED, "describe_tags", json!({"assetId": "plc-sim"}))
        .await;
    let tags = all.data()["tags"].as_array().unwrap();
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0]["tagId"], "s_q0");
    let assets = lab.call(LIMITED, "list_assets", json!({})).await;
    assert_eq!(assets.data()["assets"][0]["readableTags"], 1);
    // The place in the list that another principal got opens nothing.
    let page = json!({"assetId": "plc-sim", "afterTagId": "s_a"});
    let page = lab.call(LIMITED, "describe_tags", page).await;
    assert_eq!(page.data()["tags"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn security_tool_outside_the_role_does_not_exist() {
    let lab = Lab::new().await;
    let list = lab.rpc(HEALTH, "tools/list", json!({})).await;
    let tools = list.body["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "get_data_health");
    let arguments = json!({"assetId": "plc-sim", "tagIds": ["s_q0"]});
    let hidden = lab.call(HEALTH, "read_tag_values", arguments.clone()).await;
    let unknown = lab.call(HEALTH, "write_register", arguments).await;
    assert_eq!(hidden.body["error"]["code"], -32602);
    assert_eq!(hidden.body, unknown.body);
    lab.call(HEALTH, "get_data_health", json!({"assetId": "plc-sim"}))
        .await
        .data();
}

#[tokio::test]
async fn security_nothing_a_client_sends_changes_the_simulator() {
    // More calls than a second allows; the limit has tests of its own.
    let lab = Lab::with(Limits {
        requests_per_second: 1_000,
        ..Limits::default()
    })
    .await;
    lab.scanned();
    let before = fingerprint(&lab);
    let ids = json!({"assetId": "plc-sim", "tagIds": ["s_q0"]});
    for tool in TOOLS.iter() {
        for arguments in [
            json!({}),
            json!({"assetId": "plc-sim"}),
            ids.clone(),
            json!({"assetId": "plc-sim", "tagIds": ["s_q0"], "value": true}),
        ] {
            lab.call(VIEWER, &tool.name, arguments).await;
        }
    }
    for tool in [
        "write_register",
        "set_coil",
        "start_simulation",
        "reset_memory",
    ] {
        let reply = lab
            .call(VIEWER, tool, json!({"address": 0, "value": 1}))
            .await;
        assert!(reply.body["error"].is_object());
    }
    assert_eq!(fingerprint(&lab), before);
}

/// The other half of the check above: the module does not even name a writer.
#[test]
fn security_module_uses_no_writer() {
    // Every file of the module, so a new one is checked too. Only `operate.rs`
    // may write: it holds what an operator does.
    let own = |name: &str| !name.contains("test") && !["operate.rs", "bench.rs"].contains(&name);
    let mut folders = vec![concat!(env!("CARGO_MANIFEST_DIR"), "/src/industrial_mcp").into()];
    let mut sources = Vec::new();
    while let Some(folder) = folders.pop() {
        let folder: std::path::PathBuf = folder;
        for entry in std::fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            if !own(&entry.file_name().to_string_lossy()) {
                continue;
            }
            match entry.file_type().unwrap().is_dir() {
                true => folders.push(entry.path()),
                false => sources.push(entry.path()),
            }
        }
    }
    assert!(sources.len() > 20, "{sources:?}");
    let writers = [
        "set_coil",
        "set_discrete",
        "set_holding",
        "set_input_reg",
        "set_memory_",
        "set_timer",
        "set_counter",
        "clear_coils",
        "reset_process_image",
        "set_run_state",
        "set_cycle_ms",
        "set_allow_modbus_write",
        "raise_fault",
        "clear_fault",
        "increment_scan",
        "begin_update",
        "forget_last_scan",
        "load_program",
        "exchange_program",
        ".set_all(",
        ".set_program_meta(",
        "allocation.set",
        ".replace(",
        ".upsert(",
        ".mem_config",
        "set_force",
        "release_force",
        "release_all_forces",
        "release_all(",
        "s7.load(",
        "s7.reload(",
        "s7.change(",
        "s7.control(",
        "s7.settings(",
        "s7.write",
        "s7.force(",
        "s7.plant(",
        "s7.launch(",
        "s7.carry(",
        "s7.trip(",
        "set_starts(",
    ];
    for source in sources {
        if source.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&source).unwrap();
        for writer in writers {
            assert!(!text.contains(writer), "{writer} in {source:?}");
        }
    }
}

#[tokio::test]
async fn security_token_is_in_no_reply_and_no_entry() {
    let lab = Lab::new().await;
    let asset = json!({"assetId": "plc-sim"});
    let mut text = String::new();
    for token in [VIEWER, EXPIRED] {
        for (tool, arguments) in [("get_data_health", &asset), ("nope", &asset)] {
            text.push_str(&format!(
                "{:?}",
                lab.call(token, tool, arguments.clone()).await
            ));
        }
    }
    lab.log.close();
    text.push_str(&format!("{:?}", lab.entries()));
    for secret in [VIEWER, EXPIRED, &digest(VIEWER), &digest(EXPIRED)] {
        assert!(!text.contains(secret));
    }
}

// ---------------------------------------------------------------------------
// Logs, start and end
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Captured(pub(super) Arc<parking_lot::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What a client sends must not reach the log, at any level: not the token, and
/// not text that would fill the log or forge lines in it.
#[tokio::test]
async fn security_log_has_nothing_that_a_client_sent() {
    use tracing_subscriber::layer::SubscriberExt;
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::registry()
        .with(crate::industrial_mcp::sdk_log_filter())
        .with(tracing_subscriber::fmt::layer().with_writer(move || writer.clone()));
    // For this thread, on which the whole test runs, the server included.
    let _guard = tracing::subscriber::set_default(subscriber);
    let lab = Lab::new().await;
    tracing::trace!("the capture works");

    let auth = format!("Bearer {VIEWER}");
    let forged = "FORGED\nline";
    lab.rpc(VIEWER, forged, json!({})).await;
    lab.call(VIEWER, forged, json!({})).await;
    let body = json!({"jsonrpc": "2.0", "id": forged, "method": forged}).to_string();
    lab.send(&[("Authorization", &auth)], &body).await;
    for (name, value) in [("Origin", "http://FORGED"), ("Host", "FORGED")] {
        lab.send(&[("Authorization", &auth), (name, value)], LIST)
            .await;
    }
    let client = json!({"protocolVersion": "FORGED", "capabilities": {},
        "clientInfo": {"name": "FORGED", "version": "1"}});
    lab.rpc(VIEWER, "initialize", client).await;
    let expired = format!("Bearer {EXPIRED}");
    lab.send(&[("Authorization", &expired)], "FORGED").await;
    lab.raw(b"FORGED\r\n\r\n").await;

    let text = String::from_utf8(captured.0.lock().clone()).unwrap();
    assert!(text.contains("the capture works"));
    for secret in ["FORGED", VIEWER, EXPIRED, "rmcp"] {
        assert!(!text.contains(secret), "{secret}: {text}");
    }
}
