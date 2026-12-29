//! The way of a client, walked by the application itself.

use super::*;

impl McpController {
    /// Tries the way a client goes, over the real port. With a token it also logs
    /// in and reads the state of the simulator.
    pub fn test(&self, token: Option<&str>) -> Vec<McpCheck> {
        let status = self.status();
        self.record("operator", "MCP_TEST", format!("port={}", status.port));
        let mut checks = Vec::new();
        let mut add = |id, state, detail: String| checks.push(McpCheck { id, state, detail });

        let valid = status.clients.iter().filter(|c| !c.expired).count();
        let of = format!("{valid}/{}", status.clients.len());
        let state = if valid > 0 {
            CheckState::Ok
        } else {
            CheckState::Fail
        };
        add("clients", state, of);

        let tags = self
            .symbols
            .inspect(|table| table.iter().filter(|t| contract::is_tag_id(&t.id)).count());
        let state = if tags > 0 {
            CheckState::Ok
        } else {
            CheckState::Warn
        };
        add("tags", state, tags.to_string());

        let run_state = self.memory.run_state();
        let running = run_state == crate::plc::memory::PlcRunState::Run;
        let state = if running {
            CheckState::Ok
        } else {
            CheckState::Warn
        };
        add("engine", state, format!("{run_state:?}").to_uppercase());

        if !status.running {
            add("server", CheckState::Fail, status.last_error);
            for id in ["door", "login", "tools", "read"] {
                add(id, CheckState::Skipped, String::new());
            }
            return checks;
        }
        add("server", CheckState::Ok, status.url);

        match ask(status.port, None, "tools/list", json!({})) {
            Ok((401, _)) => add("door", CheckState::Ok, "401".into()),
            Ok((code, _)) => add("door", CheckState::Fail, code.to_string()),
            Err(e) => add("door", CheckState::Fail, e),
        }
        let Some(token) = token else {
            for id in ["login", "tools", "read"] {
                add(id, CheckState::Skipped, String::new());
            }
            return checks;
        };
        let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "plc-ladder-sim-test", "version": env!("CARGO_PKG_VERSION")}});
        let health = json!({"name": contract::GET_DATA_HEALTH,
            "arguments": {"assetId": contract::ASSET_ID}});
        type Detail = fn(&Value) -> Option<String>;
        let steps: [(&'static str, &str, Value, Detail); 3] = [
            ("login", "initialize", hello, |r| {
                Some(r.get("protocolVersion")?.as_str()?.to_string())
            }),
            ("tools", "tools/list", json!({}), |r| {
                Some(r.get("tools")?.as_array()?.len().to_string())
            }),
            ("read", "tools/call", health, |r| {
                let data = r.get("structuredContent")?;
                Some(data.get("sourceStatus")?.as_str()?.to_string())
            }),
        ];
        for (id, method, params, detail) in steps {
            match ask(status.port, Some(token), method, params) {
                Ok((200, body)) => match body.get("result").and_then(detail) {
                    Some(text) => add(id, CheckState::Ok, text),
                    None => add(id, CheckState::Fail, "unexpected answer".into()),
                },
                Ok((code, _)) => add(id, CheckState::Fail, code.to_string()),
                Err(e) => add(id, CheckState::Fail, e),
            }
        }
        checks
    }
}

/// One request as a client sends it: the status and the JSON of the reply.
fn ask(
    port: u16,
    token: Option<&str>,
    method: &str,
    params: Value,
) -> Result<(u16, Value), String> {
    let text = |e: std::io::Error| e.to_string();
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, TEST_LIMIT).map_err(text)?;
    stream.set_read_timeout(Some(TEST_LIMIT)).map_err(text)?;
    stream.set_write_timeout(Some(TEST_LIMIT)).map_err(text)?;
    let login = match token {
        // It goes into a header, so it must not bring a line of its own.
        Some(token) if token.bytes().all(|b| b.is_ascii_graphic()) => {
            format!("Authorization: Bearer {token}\r\n")
        }
        Some(_) => return Err("the token has characters that no token has".into()),
        None => String::new(),
    };
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let request = format!(
        "POST {PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{login}\
         Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
         MCP-Protocol-Version: 2025-11-25\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).map_err(text)?;
    let mut reply = Vec::new();
    // The server may close with input unread, which ends in an error here.
    let ended = stream.take(1024 * 1024).read_to_end(&mut reply);
    let reply = String::from_utf8_lossy(&reply);
    let code = reply.split(' ').nth(1).and_then(|code| code.parse().ok());
    match (code, ended) {
        (Some(code), _) => {
            let body = reply.split_once("\r\n\r\n").map_or("", |(_, body)| body);
            Ok((code, serde_json::from_str(body).unwrap_or(Value::Null)))
        }
        (None, Err(e)) => Err(e.to_string()),
        (None, Ok(_)) => Err("no answer".into()),
    }
}
