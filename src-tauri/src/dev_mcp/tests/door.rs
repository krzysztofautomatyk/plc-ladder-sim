//! Who gets in and which requests are refused.

use super::*;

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
            format!("{base}Host: localhost\r\nContent-Length: {length}\r\n\r\n{body}").into_bytes(),
        ),
        (
            "duplicate authorization",
            format!("{base}Authorization: {auth}\r\nContent-Length: {length}\r\n\r\n{body}")
                .into_bytes(),
        ),
        (
            "transfer encoding",
            format!("{base}Transfer-Encoding: chunked\r\nContent-Length: {length}\r\n\r\n{body}")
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
