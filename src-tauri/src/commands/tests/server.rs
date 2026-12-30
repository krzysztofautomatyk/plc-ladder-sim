//! Port, map and permission of Modbus.

use super::*;

#[test]
fn set_modbus_port_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    let mut expected = fingerprint(&state);
    expected["modbus"]["port"] = port.into();

    // A stopped server: only the number changes.
    let answer = set_modbus_port(app.state(), port);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(answer.data.unwrap().port, port);
    assert_eq!(fingerprint(&state), expected);
    let first = operator("MODBUS_SET_PORT", &port.to_string());
    assert_eq!(entries(&state), std::slice::from_ref(&first));

    // A running server moves to the new port.
    state.modbus.start().unwrap();
    connect(port).unwrap();
    let new_port = free_port();

    let answer = set_modbus_port(app.state(), new_port);

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(status.running);
    assert_eq!(status.port, new_port);
    connect(new_port).unwrap();
    assert!(connect(port).is_err(), "old port still open");
    let second = operator("MODBUS_SET_PORT", &new_port.to_string());
    assert_eq!(entries(&state), [first, second]);
    state.modbus.stop();
}

#[test]
fn a_busy_new_port_stops_the_server_and_that_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    state.modbus.set_port(port).unwrap();
    state.modbus.start().unwrap();
    let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = holder.local_addr().unwrap().port();

    let answer = set_modbus_port(app.state(), busy);

    assert!(!state.modbus.status().running);
    let stopped = operator("MODBUS_STOP", &format!("port={port}"));
    let failed = operator("MODBUS_SET_PORT_FAILED", &answer.error.unwrap());
    assert_eq!(entries(&state), [stopped, failed]);
}

#[test]
fn set_modbus_port_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    state.modbus.set_port(port).unwrap();
    state.modbus.start().unwrap();
    let mut client = connect(port).unwrap();
    let before = fingerprint(&state);

    let answer = set_modbus_port(app.state(), 0);

    let error = "port must be 1\u{2013}65535";
    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    assert_eq!(answer.error.as_deref(), Some(error));
    let entry = operator("MODBUS_SET_PORT_FAILED", error);
    assert_eq!(entries(&state), std::slice::from_ref(&entry));
    assert_eq!(fingerprint(&state), before);
    // Reading R0: the connection from before the refusal still works.
    let reply = transact(&mut client, &[0x03, 0, 0, 0, 1]).unwrap();
    assert_eq!(reply, [0x03, 2, 0, 0]);
    connect(port).unwrap();
    assert_eq!(entries(&state), [entry]);
    state.modbus.stop();
}

#[test]
fn start_modbus_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    state.modbus.set_port(port).unwrap();

    let answer = start_modbus(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(status.enabled && status.running);
    assert_eq!(status.port, port);
    connect(port).unwrap();
    let entry = operator("MODBUS_START", &format!("port={port}"));
    assert_eq!(entries(&state), [entry]);
    state.modbus.stop();
}

#[test]
fn start_modbus_on_a_busy_port_only_reports_the_error() {
    let app = app();
    let state = app.state::<AppState>();
    let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = holder.local_addr().unwrap().port();
    state.modbus.set_port(port).unwrap();
    let mut expected = fingerprint(&state);

    let answer = start_modbus(app.state());

    assert!(!answer.ok);
    assert!(answer.data.is_none(), "{:?}", answer.data);
    let error = answer.error.unwrap();
    assert!(error.contains(&port.to_string()), "{error}");
    let entry = operator("MODBUS_START_FAILED", &error);
    assert_eq!(entries(&state), [entry]);
    let status = state.modbus.status();
    assert!(!status.enabled && !status.running);
    // The window shows the cause, so it is the one thing that stays.
    expected["modbus"]["last_error"] = error.into();
    assert_eq!(fingerprint(&state), expected);
}

#[test]
fn stop_modbus_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let port = free_port();
    state.modbus.set_port(port).unwrap();
    state.modbus.start().unwrap();
    connect(port).unwrap();

    let answer = stop_modbus(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let status = answer.data.unwrap();
    assert!(!status.enabled && !status.running);
    assert!(connect(port).is_err(), "port still open");
    let entry = operator("MODBUS_STOP", &format!("port={port}"));
    assert_eq!(entries(&state), std::slice::from_ref(&entry));

    // A stop of a stopped server leaves an entry too.
    assert!(stop_modbus(app.state()).ok);
    assert_eq!(entries(&state), [entry.clone(), entry]);
}

#[test]
fn set_modbus_write_enabled_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();

    for allow in [true, false] {
        let answer = set_modbus_write_enabled(app.state(), allow);

        assert!(answer.ok, "{:?}", answer.error);
        assert_eq!(answer.data.unwrap().write_enabled, allow);
        assert_eq!(state.modbus.status().write_enabled, allow);
    }
    let changes = ["true", "false"].map(|detail| operator("MODBUS_SET_WRITE_ENABLED", detail));
    assert_eq!(entries(&state), changes);
}

#[test]
fn set_modbus_map_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let mut map = state.modbus.map().snapshot();
    map.entries.truncate(2);
    map.identity_fallback = false;
    let wanted = serde_json::to_value(&map).unwrap();

    let answer = set_modbus_map(app.state(), map);

    assert!(answer.ok, "{:?}", answer.error);
    assert_eq!(serde_json::to_value(answer.data.unwrap()).unwrap(), wanted);
    let saved = state.modbus.map().snapshot();
    assert_eq!(serde_json::to_value(saved).unwrap(), wanted);
    let entry = operator("MODBUS_SET_MAP", "entries=2 identity_fallback=false");
    assert_eq!(entries(&state), [entry]);
}

#[test]
fn set_modbus_map_refusal_changes_nothing() {
    // A map without the fallback, so that a partly stored one would show.
    let mut map = ModbusMap::new().snapshot();
    map.identity_fallback = false;

    let mut bit_offset = map.clone();
    bit_offset.entries[0].plc_bit_offset = 16;
    assert_refused(
        |state| set_modbus_map(state, bit_offset),
        "entry[0] id=map_i0: plc_bit_offset 16 out of range 0\u{2013}15",
    );

    let mut twice = map;
    let mut copy = twice.entries[0].clone();
    copy.id = "copy".into();
    twice.entries = vec![twice.entries[0].clone(), copy];
    assert_refused(
        |state| set_modbus_map(state, twice),
        "overlapping Modbus bit mapping on Discrete:0",
    );
}
