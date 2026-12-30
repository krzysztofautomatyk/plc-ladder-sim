//! Starting and changing the server from the window.

use super::*;

fn refuses_connections(port: u16) -> bool {
    std::net::TcpStream::connect(("127.0.0.1", port)).is_err()
}

#[test]
fn start_from_a_bad_external_file_listens_nowhere_and_says_so() {
    let desk = Desk::new();
    let port = free_port();
    let mut value = config();
    value["port"] = json!(port);
    value["bind"] = json!("0.0.0.0");
    std::fs::write(desk.file(), value.to_string()).unwrap();
    desk.mcp.open_external(desk.file());
    let status = desk.mcp.status();
    assert!(!status.running);
    assert!(status.last_error.contains("bad JSON"));
    assert_eq!(desk.actions()[0].0, "MCP_START_FAILED");
    assert!(refuses_connections(port));

    let missing = Desk::new();
    missing.mcp.open_external(missing.file());
    assert!(!missing.mcp.status().last_error.is_empty());
}

#[test]
fn start_from_an_external_file_serves_until_shut_down() {
    let desk = Desk::new();
    let port = free_port();
    let mut value = config();
    value["port"] = json!(port);
    std::fs::write(desk.file(), value.to_string()).unwrap();
    desk.mcp.open_external(desk.file());
    assert_eq!(desk.audit.entries()[0].actor, "system");
    for _ in 0..3 {
        assert_eq!(list_assets_status(port, VIEWER), 200);
    }
    // Not reachable at the address that other machines use. Connecting a UDP socket
    // sends nothing; it only tells that address.
    let probe = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
    if probe.connect("192.0.2.1:9").is_ok() {
        let own = probe.local_addr().unwrap().ip();
        if !own.is_loopback() {
            let address = std::net::SocketAddr::new(own, port);
            let wait = Duration::from_secs(1);
            assert!(std::net::TcpStream::connect_timeout(&address, wait).is_err());
        }
    }
    // The file belongs to somebody else, so the window cannot change it.
    let before = std::fs::read(desk.file()).unwrap();
    assert!(desk.mcp.status().read_only);
    assert!(desk.mcp.set_port(1).is_err());
    assert!(desk.mcp.remove_client("viewer").is_err());
    assert_eq!(std::fs::read(desk.file()).unwrap(), before);

    desk.mcp.shut_down();
    // The process may still take a while to end, but nobody is served any more.
    assert!(refuses_connections(port));
    assert!(!desk.mcp.status().running);
    let (action, detail) = desk.actions().pop().unwrap();
    assert_eq!(action, "MCP_CALL_COUNT");
    assert_eq!(detail, "target=list_assets outcome=ok calls=2");
}

#[test]
fn control_opening_starts_nothing_and_writes_nothing() {
    let desk = Desk::new();
    desk.mcp.open(desk.file());
    let status = desk.mcp.status();
    assert!(!status.running && !status.read_only && status.last_error.is_empty());
    assert_eq!(status.port, 5031);
    assert!(!desk.file().exists());
    assert!(desk.audit.entries().is_empty());
}

#[test]
fn control_client_gets_a_token_that_works_once_started() {
    let desk = Desk::open();
    let port = desk.mcp.status().port;
    assert!(desk.mcp.start("operator").unwrap_err().contains("client"));
    let token = desk.add("claude");
    assert!(refuses_connections(port));
    assert!(desk.mcp.start("operator").unwrap().running);
    assert_eq!(desk.list_with(&token), 200);
    assert_eq!(desk.list_with(&token.replace("plc_", "abc_")), 401);

    let status = desk.mcp.status();
    assert_eq!((status.calls, status.refusals), (1, 1));
    let recent = serde_json::to_value(&status.recent).unwrap();
    assert_eq!(recent[0]["outcome"], "BAD_TOKEN");
    assert_eq!(recent[0]["client"], Value::Null);
    assert_eq!(recent[1]["client"], "claude");
    assert_eq!(recent[1]["target"], "list_assets");

    assert!(!desk.mcp.stop().running);
    assert!(refuses_connections(port));
    let actions: Vec<String> = desk.actions().into_iter().map(|a| a.0).collect();
    assert_eq!(
        actions,
        [
            "MCP_SET_PORT",
            "MCP_START_FAILED",
            "MCP_ADD_CLIENT",
            "MCP_START",
            "MCP_CALL",
            "MCP_REFUSED",
            "MCP_STOP"
        ]
    );
}

#[test]
fn control_token_is_kept_nowhere() {
    let desk = Desk::open();
    let token = desk.add("claude");
    desk.mcp.start("operator").unwrap();
    desk.mcp.test(Some(&token));
    let file = std::fs::read_to_string(desk.file()).unwrap();
    let status = serde_json::to_string(&desk.mcp.status()).unwrap();
    let audit = format!("{:?}", desk.audit.entries());
    for text in [&file, &status, &audit] {
        assert!(!text.contains(&token));
    }
    assert!(!status.contains(&digest(&token)) && !audit.contains(&digest(&token)));
    // Two clients never get the same one.
    assert_ne!(desk.add("other"), token);
}

#[test]
fn control_clients_survive_a_restart_of_the_app() {
    let desk = Desk::open();
    let token = desk.add("claude");
    let again = Desk::new();
    again.mcp.open(desk.file());
    let status = again.mcp.status();
    assert!(!status.running);
    assert_eq!(status.port, desk.mcp.status().port);
    again.mcp.start("operator").unwrap();
    assert_eq!(again.list_with(&token), 200);
}

#[test]
fn control_removed_client_loses_its_open_connection() {
    use std::io::{Read, Write};
    let desk = Desk::open();
    let gone = desk.add("gone");
    let kept = desk.add("kept");
    desk.mcp.start("operator").unwrap();
    let port = desk.mcp.status().port;
    let request = keep_alive_request().replace(VIEWER, &gone);
    let mut open = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    open.set_read_timeout(Some(WAIT)).unwrap();
    open.write_all(request.as_bytes()).unwrap();
    let mut buffer = vec![0u8; 64 * 1024];
    let count = open.read(&mut buffer).unwrap();
    assert!(buffer[..count].starts_with(b"HTTP/1.1 200"));

    assert!(desk.mcp.remove_client("nobody").is_err());
    assert!(desk.mcp.remove_client("gone").unwrap().running);
    let _ = open.write_all(request.as_bytes());
    assert!(!matches!(open.read(&mut buffer), Ok(n) if n > 0));
    assert_eq!(desk.list_with(&gone), 401);
    assert_eq!(desk.list_with(&kept), 200);

    // The last one takes the server with it.
    assert!(!desk.mcp.remove_client("kept").unwrap().running);
    assert!(refuses_connections(port));
}

#[test]
fn control_refuses_what_the_file_could_not_hold() {
    let desk = Desk::open();
    desk.add("claude");
    let before = std::fs::read(desk.file()).unwrap();
    let all = || vec!["*".to_string()];
    let add = |id: &str, tags, days| desk.mcp.add_client(id.into(), Role::Viewer, tags, days);
    assert!(add("claude", all(), 30).is_err());
    assert!(add("Claude Code", all(), 30).is_err());
    assert!(add("other", vec![], 30).is_err());
    assert!(add("other", all(), 0).is_err());
    assert!(add("other", all(), 3651).is_err());
    assert!(desk.mcp.set_port(0).is_err());
    assert_eq!(std::fs::read(desk.file()).unwrap(), before);
    assert_eq!(desk.mcp.status().clients.len(), 1);
    assert_eq!(desk.actions().len(), 2);
}

#[test]
fn control_leaves_a_damaged_file_alone() {
    let desk = Desk::new();
    std::fs::write(desk.file(), "{\"port\": 5031, ").unwrap();
    desk.mcp.open(desk.file());
    let all = vec!["*".to_string()];
    let added = desk.mcp.add_client("claude".into(), Role::Viewer, all, 30);
    assert!(added.unwrap_err().contains("mcp_config.json"));
    assert!(desk.mcp.start("operator").is_err());
    assert_eq!(
        std::fs::read_to_string(desk.file()).unwrap(),
        "{\"port\": 5031, "
    );
}

#[test]
fn control_port_in_use_is_an_error_and_a_change_moves_the_server() {
    let desk = Desk::open();
    let token = desk.add("claude");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    desk.mcp
        .set_port(taken.local_addr().unwrap().port())
        .unwrap();
    assert!(desk.mcp.start("operator").is_err());
    assert!(desk.mcp.status().last_error.contains("cannot listen"));

    let (first, second) = (free_port(), free_port());
    desk.mcp.set_port(first).unwrap();
    assert!(desk.mcp.start("operator").unwrap().last_error.is_empty());
    let moved = desk.mcp.set_port(second).unwrap();
    assert!(moved.running && moved.url.contains(&second.to_string()));
    assert_eq!(list_assets_status(second, &token), 200);
    assert!(refuses_connections(first));
}

fn states(checks: Vec<McpCheck>) -> Vec<(&'static str, CheckState)> {
    checks.into_iter().map(|c| (c.id, c.state)).collect()
}

#[test]
fn control_test_walks_the_way_of_a_client() {
    use CheckState::{Fail, Ok, Skipped, Warn};
    let desk = Desk::open();
    let ids = [
        "clients", "tags", "engine", "server", "door", "login", "tools", "read",
    ];
    let all = |s: [CheckState; 8]| ids.into_iter().zip(s).collect::<Vec<_>>();
    let nothing = [Fail, Ok, Warn, Fail, Skipped, Skipped, Skipped, Skipped];
    assert_eq!(states(desk.mcp.test(None)), all(nothing));

    let token = desk.add("claude");
    desk.mcp.start("operator").unwrap();
    desk.memory.set_run_state(PlcRunState::Run);
    desk.memory.increment_scan(10);
    let without = [Ok, Ok, Ok, Ok, Ok, Skipped, Skipped, Skipped];
    assert_eq!(states(desk.mcp.test(None)), all(without));
    let checks = desk.mcp.test(Some(&token));
    let details: Vec<&str> = checks.iter().map(|c| c.detail.as_str()).collect();
    assert_eq!(details[4..], ["401", LEGACY, "4", "RUN"]);
    assert_eq!(states(checks), all([Ok; 8]));
    for wrong in ["not-the-token", "a\r\nHost: evil"] {
        let refused = [Ok, Ok, Ok, Ok, Ok, Fail, Fail, Fail];
        assert_eq!(states(desk.mcp.test(Some(wrong))), all(refused));
    }
}

/// The commands of the window run on the workers of the application. Even with
/// one worker, which then waits for the server, the server ends at once.
#[tokio::test]
async fn control_works_from_a_worker_of_the_application() {
    let desk = Desk::open();
    let token = desk.add("first");
    let port = desk.mcp.status().port;
    desk.mcp.start("operator").unwrap();
    assert_eq!(desk.list_with(&token), 200);
    let started = Instant::now();
    desk.add("second");
    desk.mcp.remove_client("second").unwrap();
    let checks = desk.mcp.test(Some(&token));
    assert_eq!(states(checks)[7].1, CheckState::Ok);
    assert!(!desk.mcp.stop().running);
    // Before the next line: Windows tries a closed port for two seconds.
    assert!(started.elapsed() < Duration::from_millis(1500));
    assert!(refuses_connections(port));
}

#[test]
fn control_saves_nothing_that_it_could_not_read_again() {
    let desk = Desk::open();
    desk.add("claude");
    let before = std::fs::read(desk.file()).unwrap();
    let tags = (0..1000).map(|i| format!("{i:080}")).collect();
    let added = desk.mcp.add_client("long".into(), Role::Viewer, tags, 30);
    assert!(added.unwrap_err().contains("too many tags"));
    assert_eq!(std::fs::read(desk.file()).unwrap(), before);
}

#[test]
fn control_start_reads_an_external_file_again() {
    let desk = Desk::new();
    let port = free_port();
    let mut value = config();
    value["port"] = json!(port);
    std::fs::write(desk.file(), value.to_string()).unwrap();
    desk.mcp.open_external(desk.file());
    assert_eq!(list_assets_status(port, VIEWER), 200);
    value["principals"].as_array_mut().unwrap().remove(0);
    std::fs::write(desk.file(), value.to_string()).unwrap();
    desk.mcp.stop();
    desk.mcp.start("operator").unwrap();
    assert_eq!(list_assets_status(port, VIEWER), 401);
    assert_eq!(list_assets_status(port, LIMITED), 200);
}
