//! Counts of a client stand before what came after them.

use super::*;

/// An entry that `entries` gives for something a Modbus client did.
fn from_client(action: &str, detail: &str) -> (String, String, String) {
    ("modbus".into(), action.into(), detail.into())
}

/// Starts the server on a free port with SCADA writes enabled, past the
/// commands, so that the trail holds no entry of theirs.
fn start_server(state: &AppState) -> u16 {
    let port = free_port();
    state.modbus.set_port(port).unwrap();
    state.modbus.start().unwrap();
    state.memory.set_allow_modbus_write(true);
    port
}

/// R0=1, R0=2 and R0=3, over one connection.
fn write_three_times(port: u16) {
    let mut client = connect(port).unwrap();
    for value in 1..=3 {
        write_r0(&mut client, value).unwrap();
    }
}

/// What `write_three_times` leaves once its series has ended.
fn three_writes() -> [(String, String, String); 2] {
    [
        from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
        from_client("MODBUS_WRITE_COUNT", "requests=2"),
    ]
}

#[test]
fn stop_records_the_count_before_itself() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);

    assert!(stop_modbus(app.state()).ok);

    let [first, count] = three_writes();
    let stop = operator("MODBUS_STOP", &format!("port={port}"));
    assert_eq!(entries(&state), [first, count, stop]);
}

#[test]
fn port_change_records_the_count_before_itself() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);
    let new_port = free_port();

    assert!(set_modbus_port(app.state(), new_port).ok);

    let [first, count] = three_writes();
    let change = operator("MODBUS_SET_PORT", &new_port.to_string());
    assert_eq!(
        entries(&state),
        [first.clone(), count.clone(), change.clone()]
    );

    // The new server starts a series of its own.
    write_r0(&mut connect(new_port).unwrap(), 9).unwrap();
    let next = from_client("MODBUS_WRITE", "FC06 addr=0 R0=9");
    assert_eq!(entries(&state), [first, count, change, next]);
    state.modbus.stop();
}

#[test]
fn gate_change_records_the_count_before_itself() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);

    let answer = set_modbus_write_enabled(app.state(), false);

    assert!(answer.ok, "{:?}", answer.error);
    assert!(!answer.data.unwrap().write_enabled);
    let [first, count] = three_writes();
    let off = operator("MODBUS_SET_WRITE_ENABLED", "false");
    assert_eq!(entries(&state), [first.clone(), count.clone(), off.clone()]);

    // The next attempt is a first refusal.
    let reply = transact(&mut connect(port).unwrap(), &[0x06, 0, 0, 0, 9]).unwrap();
    assert_eq!(reply, [0x86, 4]);
    let refused = from_client(
        "MODBUS_WRITE_REFUSED",
        "reason=write_disabled FC06 addr=0 qty=1",
    );
    // The same value again is a command of the operator too.
    assert!(set_modbus_write_enabled(app.state(), false).ok);
    assert_eq!(entries(&state), [first, count, off.clone(), refused, off]);
    state.modbus.stop();
}

#[test]
fn gate_command_and_writes_keep_their_order() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);

    assert_gate_order(
        port,
        &state.audit,
        "MODBUS_SET_WRITE_ENABLED",
        |allow| assert!(set_modbus_write_enabled(app.state(), allow).ok),
        || {
            state.modbus.stop();
        },
    );
}

#[test]
fn exit_records_the_count() {
    let app = app();
    let state = app.state::<AppState>();
    let port = start_server(&state);
    write_three_times(port);

    crate::on_exit(app.handle());

    // The operator stopped nothing, so there is no MODBUS_STOP.
    assert_eq!(entries(&state), three_writes());
    assert!(!state.modbus.status().running);
}

#[test]
fn exit_without_app_state_does_nothing() {
    let app = mock_app();

    crate::on_exit(app.handle());

    assert!(app.try_state::<AppState>().is_none());
}
