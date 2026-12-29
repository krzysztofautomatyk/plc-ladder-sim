//! Stop, port change and restart of the server.

use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rebind_same_port_succeeds_after_stop() {
    // Bind an ephemeral port, learn its number, drop it, then rebind via the helper.
    let probe = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);
    let listener = bind_with_retry(addr, addr.port(), 20).await.unwrap();
    assert_eq!(listener.local_addr().unwrap().port(), addr.port());
}

/// A controller listening on a free port, with SCADA writes enabled.
fn running_server() -> (Arc<ModbusController>, Arc<PlcMemory>, u16) {
    let (controller, memory, port, _audit) = running_server_with_audit();
    (controller, memory, port)
}

#[test]
fn stop_disconnects_every_client() {
    let (controller, memory, port) = running_server();
    let mut clients = [connect(port).unwrap(), connect(port).unwrap()];
    for (client, value) in clients.iter_mut().zip([1, 2]) {
        write_r0(client, value).unwrap();
    }

    let status = controller.stop();

    assert!(!status.running);
    assert!(!status.enabled);
    for client in &mut clients {
        assert_disconnected(client);
        assert!(write_r0(client, 9).is_err());
    }
    assert_eq!(memory.get_holding(0).unwrap(), 2);
    assert!(connect(port).is_err(), "port still open");
}

#[test]
fn port_change_disconnects_clients_and_serves_the_new_port() {
    let (controller, memory, port) = running_server();
    let mut old = connect(port).unwrap();
    write_r0(&mut old, 1).unwrap();

    let new_port = free_port();
    controller.set_port(new_port).unwrap();

    assert_disconnected(&mut old);
    assert!(write_r0(&mut old, 9).is_err());
    assert_eq!(memory.get_holding(0).unwrap(), 1);
    assert!(connect(port).is_err(), "old port still open");
    let mut new = connect(new_port).unwrap();
    write_r0(&mut new, 3).unwrap();
    assert_eq!(memory.get_holding(0).unwrap(), 3);
    controller.stop();
}

#[test]
fn running_server_reports_its_problem_in_the_status() {
    let (controller, _memory, _port) = running_server();
    // A real accept failure needs a process without free descriptors, so this
    // only checks that the server writes to what `status` reads.
    assert_eq!(Arc::strong_count(&controller.last_error), 2);

    *controller.last_error.lock() = "cannot accept new connections".into();
    let status = controller.status();
    assert!(status.running);
    assert_eq!(status.last_error, "cannot accept new connections");

    assert_eq!(controller.stop().last_error, "");
    assert_eq!(Arc::strong_count(&controller.last_error), 1);
}

#[test]
fn start_on_a_busy_port_returns_the_error() {
    let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = holder.local_addr().unwrap().port();
    let controller = ModbusController::new(
        PlcMemory::new().into_arc(),
        ModbusMap::new(),
        AuditTrail::new(),
    );
    controller.set_port(port).unwrap();

    let begun = std::time::Instant::now();
    let err = controller.start().unwrap_err();

    assert!(begun.elapsed() < std::time::Duration::from_secs(1));
    assert!(err.contains(&port.to_string()), "{err}");
    let status = controller.status();
    assert!(!status.running);
    assert!(!status.enabled);
    assert_eq!(status.last_error, err);

    drop(holder);
    controller.set_port(port).unwrap();
    let status = controller.status();
    assert!(!status.running, "set_port must not start the server");
    assert_eq!(status.last_error, "");
    controller.start().unwrap();
    assert!(controller.status().running);
    controller.stop();
}

#[test]
fn port_change_to_a_busy_port_returns_the_error_and_stays_stopped() {
    let (controller, _memory, port) = running_server();
    let mut client = connect(port).unwrap();
    write_r0(&mut client, 1).unwrap();
    let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = holder.local_addr().unwrap().port();

    let err = controller.set_port(busy).unwrap_err();

    assert!(err.contains(&busy.to_string()), "{err}");
    let status = controller.status();
    assert!(!status.running);
    assert!(!status.enabled);
    assert_eq!(status.port, busy);
    assert_eq!(status.last_error, err);
    assert_disconnected(&mut client);
    assert!(connect(port).is_err(), "old port still open");
}

#[test]
fn restart_waits_until_its_own_port_is_released() {
    let (controller, _memory, port) = running_server();
    controller.stop();
    // Stands in for Windows, which can keep a closed listener's port busy.
    let holder = std::net::TcpListener::bind((DEFAULT_MODBUS_BIND, port)).unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        drop(holder);
    });

    controller.start().unwrap();

    assert!(controller.status().running);
    release.join().unwrap();
    controller.stop();
}

// Inside a runtime, because the Tauri commands call the controller from one.
#[tokio::test]
async fn restart_on_the_same_port_serves_again() {
    let (controller, memory, port) = running_server();
    for round in 1..=5 {
        let mut client = connect(port).unwrap();
        write_r0(&mut client, round).unwrap();
        controller.stop();
        controller.start().unwrap();
    }

    controller.set_port(port).unwrap();

    let mut client = connect(port).unwrap();
    write_r0(&mut client, 6).unwrap();
    assert_eq!(memory.get_holding(0).unwrap(), 6);
    controller.stop();
}
