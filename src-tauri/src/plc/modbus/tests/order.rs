//! Entries keep the order of what happened.

use super::*;

#[test]
fn count_is_recorded_while_the_server_runs() {
    let memory = PlcMemory::new().into_arc();
    memory.set_allow_modbus_write(true);
    let audit = AuditTrail::new();
    let log = WriteLog::with_period(
        Arc::clone(&memory),
        Arc::clone(&audit),
        Duration::from_millis(500),
    );
    let controller = ModbusController::with_write_log(memory, ModbusMap::new(), log);
    let port = free_port();
    controller.set_port(port).unwrap();
    controller.start().unwrap();
    let mut client = connect(port).unwrap();
    write_r0(&mut client, 1).unwrap();
    write_r0(&mut client, 2).unwrap();

    // No further write and no stop: only the clock of the server is left.
    let limit = Instant::now() + Duration::from_secs(5);
    while entries(&audit).len() < 2 && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(20));
    }

    assert_eq!(
        entries(&audit),
        [
            from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
            from_client("MODBUS_WRITE_COUNT", "requests=1"),
        ]
    );
    assert!(controller.status().running);
    controller.stop();
}

#[test]
fn gate_change_and_writes_keep_their_order() {
    let (controller, _memory, port, audit) = running_server_with_audit();
    assert_gate_order(
        port,
        &audit,
        "GATE",
        |allow| {
            let record = || drop(audit.record("operator", "GATE", allow.to_string(), "hash"));
            controller.set_write_enabled(allow, record).unwrap();
        },
        || {
            controller.stop();
        },
    );
}

/// Connects and sends a write of R0 while the entry of a start is still being
/// made. The port is open, but nobody answers yet.
fn write_too_early(port: u16, audit: &AuditTrail) -> std::net::TcpStream {
    use std::io::{ErrorKind, Read, Write};

    let entries_before = entries(audit).len();
    let mut client = connect(port).unwrap();
    client
        .write_all(&[0, 1, 0, 0, 0, 6, 1, 6, 0, 0, 0, 7])
        .unwrap();
    client
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let refused = client.read(&mut [0u8; 12]).expect_err("served too early");
    assert!(
        matches!(refused.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
        "{refused:?}"
    );
    assert_eq!(entries(audit).len(), entries_before);
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    client
}

#[test]
fn no_client_is_served_before_the_start_or_port_change_is_recorded() {
    use std::io::Read;

    let (controller, _memory, port, audit) = running_server_with_audit();
    controller.stop();
    let mut early = None;
    let mut reply = [0u8; 12];

    controller
        .start_and_record(|started| {
            assert_eq!(started, port);
            early = Some(write_too_early(port, &audit));
            audit.record("operator", "START", "", "hash");
        })
        .unwrap();
    early.take().unwrap().read_exact(&mut reply).unwrap();

    let new_port = free_port();
    controller
        .set_port_and_record(new_port, || {
            early = Some(write_too_early(new_port, &audit));
            audit.record("operator", "PORT", "", "hash");
        })
        .unwrap();
    early.take().unwrap().read_exact(&mut reply).unwrap();
    controller.stop();

    let actions: Vec<_> = entries(&audit).into_iter().map(|e| e.1).collect();
    assert_eq!(actions, ["START", "MODBUS_WRITE", "PORT", "MODBUS_WRITE"]);
}

#[test]
fn shut_down_records_the_count() {
    let (controller, _memory, port, audit) = running_server_with_audit();
    let mut client = connect(port).unwrap();
    for value in 1..=3 {
        write_r0(&mut client, value).unwrap();
    }

    controller.shut_down();

    assert_eq!(
        entries(&audit),
        [
            from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
            from_client("MODBUS_WRITE_COUNT", "requests=2"),
        ]
    );
    assert!(!controller.status().running);
    assert_disconnected(&mut client);
    assert!(connect(port).is_err(), "port still open");
}

#[test]
fn shut_down_does_not_wait_for_a_port_change() {
    let (controller, _memory, port, audit) = running_server_with_audit();
    let mut client = connect(port).unwrap();
    for value in 1..=3 {
        write_r0(&mut client, value).unwrap();
    }
    // Stands in for `set_port`, which holds the lifecycle while it waits
    // for a port.
    let (locked, is_locked) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let holder = {
        let controller = Arc::clone(&controller);
        std::thread::spawn(move || {
            let _lifecycle = controller.lifecycle.lock();
            locked.send(()).unwrap();
            let _ = released.recv_timeout(Duration::from_secs(5));
        })
    };
    is_locked.recv().unwrap();

    let begun = Instant::now();
    controller.shut_down();

    assert!(begun.elapsed() < Duration::from_secs(2));
    assert_eq!(
        entries(&audit),
        [
            from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
            from_client("MODBUS_WRITE_COUNT", "requests=2"),
        ]
    );
    release.send(()).unwrap();
    holder.join().unwrap();
    controller.stop();
}
