//! What of the reads is recorded.

use super::*;

// ---------------------------------------------------------------------------
// Audit
// ---------------------------------------------------------------------------

#[tokio::test]
async fn audit_has_one_entry_for_a_series_and_then_a_count() {
    let lab = Lab::new().await;
    for _ in 0..50 {
        lab.call(VIEWER, "get_data_health", json!({"assetId": "plc-sim"}))
            .await
            .data();
    }
    lab.log.close();
    let entries = lab.entries();
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(entries[0].0, "mcp:viewer");
    assert_eq!(entries[0].1, "MCP_CALL");
    assert!(entries[0]
        .2
        .starts_with("target=get_data_health outcome=ok correlation="));
    assert_eq!(
        entries[1],
        (
            "mcp:viewer".into(),
            "MCP_CALL_COUNT".into(),
            "target=get_data_health outcome=ok calls=49".into()
        )
    );
}

#[tokio::test]
async fn audit_series_cannot_be_multiplied_by_a_client() {
    let limits = Limits {
        requests_per_second: 1000,
        ..Limits::default()
    };
    let lab = Lab::with(limits).await;
    for i in 0..200 {
        lab.call(VIEWER, &format!("made_up_{i}"), json!({})).await;
        lab.send(&[("Authorization", &format!("Bearer {i:040}"))], LIST)
            .await;
    }
    lab.log.close();
    let entries = lab.entries();
    assert_eq!(entries.len(), 4, "{entries:?}");
    assert!(!format!("{entries:?}").contains("made_up"));
    let details: Vec<&str> = entries.iter().map(|e| e.2.as_str()).collect();
    assert!(details.contains(&"target=unknown_tool outcome=UNKNOWN_TOOL calls=199"));
    assert!(details.contains(&"target=http outcome=BAD_TOKEN calls=199"));
}

#[tokio::test]
async fn audit_names_each_refusal_at_the_door() {
    let lab = Lab::with(Limits {
        body_bytes: 1000,
        ..Limits::default()
    })
    .await;
    let auth = format!("Bearer {VIEWER}");
    let expired = format!("Bearer {EXPIRED}");
    lab.send(&[("Authorization", &expired)], LIST).await;
    lab.send(
        &[("Authorization", &auth), ("Origin", "http://a.example")],
        LIST,
    )
    .await;
    let large = lab
        .send(&[("Authorization", &auth)], &" ".repeat(1001))
        .await;
    assert_eq!(large.status, 413);
    lab.send(&[("Authorization", &auth)], "{").await;
    let outcomes: Vec<String> = lab.entries().into_iter().map(|e| e.2).collect();
    assert_eq!(
        outcomes,
        [
            "TOKEN_EXPIRED",
            "HOST_OR_ORIGIN",
            "TOO_LARGE",
            "BAD_REQUEST"
        ]
        .map(|o| format!("target=http outcome={o}"))
    );
}

#[test]
fn audit_counts_are_recorded_on_the_clock() {
    let config = parse(&config()).unwrap();
    let audit = AuditTrail::new();
    let memory = PlcMemory::new().into_arc();
    let period = Duration::from_millis(200);
    let log = CallLog::with_period(config.principals, Arc::clone(&audit), memory, period);
    for _ in 0..3 {
        log.note(None, "http", "BAD_TOKEN", "");
    }
    log.tick();
    assert_eq!(audit.entries().len(), 1);
    std::thread::sleep(period);
    log.tick();
    let entries = audit.entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].detail, "target=http outcome=BAD_TOKEN calls=2");
}

#[tokio::test]
async fn audit_names_what_a_limit_refused() {
    let lab = Lab::with(Limits {
        connections: 2,
        connections_per_principal: 1,
        requests_per_second: 2,
        request_time: Duration::from_millis(200),
        ..Limits::default()
    })
    .await;
    let auth = format!("Bearer {VIEWER}");
    let request = http_request("POST", "/mcp", &[("Authorization", &auth)], LIST);
    let mut half = TcpStream::connect(("127.0.0.1", lab.port)).await.unwrap();
    half.write_all(&request[..request.len() - 5]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    // The principal holds its one connection; then nobody gets another.
    assert_eq!(lab.rpc(VIEWER, "tools/list", json!({})).await.status, 429);
    let _silent = TcpStream::connect(("127.0.0.1", lab.port)).await.unwrap();
    assert_eq!(lab.rpc(HEALTH, "tools/list", json!({})).await.status, 0);
    assert_eq!(read_reply(&mut half).await.status, 408);
    let mut status = 200;
    let end = Instant::now() + WAIT;
    while status != 429 {
        assert!(Instant::now() < end, "no refusal");
        status = lab.rpc(HEALTH, "tools/list", json!({})).await.status;
    }
    let seen: Vec<(String, String)> = lab.entries().into_iter().map(|e| (e.0, e.2)).collect();
    for (actor, outcome) in [
        ("mcp:viewer", "TOO_MANY_CONNECTIONS"),
        ("mcp", "TOO_MANY_CONNECTIONS"),
        ("mcp:viewer", "TIMEOUT"),
        ("mcp:health", "RATE_LIMITED"),
    ] {
        let entry = (actor.to_string(), format!("target=http outcome={outcome}"));
        assert!(seen.contains(&entry), "{entry:?} not in {seen:?}");
    }
}
