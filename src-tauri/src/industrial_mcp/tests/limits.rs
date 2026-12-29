//! Bounds for one client and for all of them.

use super::*;

// ---------------------------------------------------------------------------
// Limits
// ---------------------------------------------------------------------------

#[tokio::test]
async fn limits_rate_is_per_principal_and_recovers() {
    let lab = Lab::with(Limits {
        requests_per_second: 5,
        ..Limits::default()
    })
    .await;
    let list = |token| lab.rpc(token, "tools/list", json!({}));
    let mut refused = None;
    for _ in 0..20 {
        let reply = list(VIEWER).await;
        if reply.status == 429 {
            refused = Some(reply);
        }
    }
    assert!(refused.expect("a refusal").head.contains("retry-after: 1"));
    assert_eq!(list(HEALTH).await.status, 200);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(list(VIEWER).await.status, 200);
}

#[tokio::test]
async fn limits_slow_clients_lose_their_connection() {
    let limits = Limits {
        connections: 2,
        header_time: Duration::from_millis(300),
        request_time: Duration::from_millis(300),
        ..Limits::default()
    };
    let lab = Lab::with(limits).await;
    let connect = || TcpStream::connect(("127.0.0.1", lab.port));
    // One sends no headers to the end, the other no body.
    let mut silent = connect().await.unwrap();
    silent
        .write_all(b"POST /mcp HTTP/1.1\r\nHost:")
        .await
        .unwrap();
    let mut half = connect().await.unwrap();
    let request = http_request(
        "POST",
        "/mcp",
        &[("Authorization", &format!("Bearer {VIEWER}"))],
        LIST,
    );
    half.write_all(&request[..request.len() - 5]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Both places are taken: the third is turned away at once.
    let third = lab.rpc(VIEWER, "tools/list", json!({})).await;
    assert_eq!(third.status, 0);
    let started = Instant::now();
    assert_eq!(read_reply(&mut half).await.status, 408);
    read_reply(&mut silent).await;
    assert!(started.elapsed() < Duration::from_secs(3));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(lab.rpc(VIEWER, "tools/list", json!({})).await.status, 200);
}

#[tokio::test]
async fn limits_idle_connection_is_closed() {
    let lab = Lab::with(Limits {
        header_time: Duration::from_millis(300),
        ..Limits::default()
    })
    .await;
    let mut idle = TcpStream::connect(("127.0.0.1", lab.port)).await.unwrap();
    let request = keep_alive_request();
    idle.write_all(request.as_bytes()).await.unwrap();
    // Ends only when the server closes; the life of a connection is 5 minutes.
    assert_eq!(read_reply(&mut idle).await.status, 200);
}

#[tokio::test]
async fn limits_old_connection_is_closed() {
    let lab = Lab::with(Limits {
        connection_time: Duration::from_millis(1000),
        ..Limits::default()
    })
    .await;
    let request = keep_alive_request();
    let mut busy = TcpStream::connect(("127.0.0.1", lab.port)).await.unwrap();
    let end = Instant::now() + WAIT;
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        assert!(Instant::now() < end, "the connection never ended");
        if busy.write_all(request.as_bytes()).await.is_err() {
            break;
        }
        if !matches!(busy.read(&mut buffer).await, Ok(n) if n > 0) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn limits_parallel_readers_do_not_stop_the_scan() {
    let limits = Limits {
        requests_per_second: 100_000,
        ..Limits::default()
    };
    let lab = Arc::new(Lab::with(limits).await);
    lab.memory.set_cycle_ms(5);
    let engine = PlcEngine::new(Arc::clone(&lab.memory));
    engine.start(Quiet).unwrap();
    wait_until(|| lab.memory.scan_count() > 2);
    let (started, before) = (Instant::now(), lab.memory.scan_count());
    let mut readers = Vec::new();
    for _ in 0..10 {
        let lab = Arc::clone(&lab);
        readers.push(tokio::spawn(async move {
            for _ in 0..100 {
                assert_eq!(lab.read(&["s_q0", "s_i0"]).await.len(), 2);
            }
        }));
    }
    for reader in readers {
        reader.await.unwrap();
    }
    let scans = lab.memory.scan_count() - before;
    let expected = started.elapsed().as_millis() as u64 / 5;
    engine.stop();
    // Far below the nominal number, because a busy test machine is late too.
    assert!(
        expected > 5 && scans * 4 >= expected,
        "{scans} of {expected}"
    );
}

#[tokio::test]
async fn limits_one_principal_cannot_take_every_connection() {
    let lab = Lab::with(Limits {
        connections: 4,
        connections_per_principal: 2,
        ..Limits::default()
    })
    .await;
    let request = keep_alive_request();
    let mut held = Vec::new();
    for _ in 0..2 {
        let mut stream = TcpStream::connect(("127.0.0.1", lab.port)).await.unwrap();
        // Several requests on one connection take one place.
        for _ in 0..3 {
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut start = vec![0u8; 64 * 1024];
            let count = stream.read(&mut start).await.unwrap();
            assert!(start[..count].starts_with(b"HTTP/1.1 200"));
        }
        held.push(stream);
    }
    assert_eq!(lab.rpc(VIEWER, "tools/list", json!({})).await.status, 429);
    assert_eq!(lab.rpc(HEALTH, "tools/list", json!({})).await.status, 200);
    held.clear();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(lab.rpc(VIEWER, "tools/list", json!({})).await.status, 200);
}
