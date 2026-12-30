//! One request over one connection, checked before anything runs.

use super::*;

pub(super) async fn serve(server: Arc<Server>, port: u16) {
    let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
        Ok(listener) => listener,
        Err(e) => {
            error!("dev MCP server not started: cannot bind 127.0.0.1:{port}: {e}");
            return;
        }
    };
    warn!("dev MCP server listening on 127.0.0.1:{port}; the token holder can drive the UI");
    let places = Arc::new(Semaphore::new(MOST_CONNECTIONS));
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                // Dropped, and so closed, when there are too many.
                let Ok(place) = Arc::clone(&places).try_acquire_owned() else {
                    continue;
                };
                let server = Arc::clone(&server);
                tokio::spawn(async move {
                    handle_connection(&server, stream).await;
                    drop(place);
                });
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

pub(super) struct Response {
    pub(super) status: u16,
    pub(super) body: Option<Value>,
}
impl Response {
    pub(super) fn error(status: u16, message: &str) -> Self {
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

pub(super) async fn handle_connection<S: AsyncRead + AsyncWrite + Unpin>(
    server: &Server,
    mut stream: S,
) {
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
        && port.is_none_or(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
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
