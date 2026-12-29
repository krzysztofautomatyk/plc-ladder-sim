//! What of the writes is in the audit trail.

use super::*;

#[test]
fn first_write_is_recorded_with_its_target() {
    let (controller, _memory, port, audit) = running_server_with_audit();

    write_r0(&mut connect(port).unwrap(), 7).unwrap();

    assert_eq!(
        entries(&audit),
        [from_client("MODBUS_WRITE", "FC06 addr=0 R0=7")]
    );
    controller.stop();
}

#[test]
fn writes_over_new_connections_share_one_series() {
    let (controller, _memory, port, audit) = running_server_with_audit();

    for value in 1..=5 {
        write_r0(&mut connect(port).unwrap(), value).unwrap();
    }
    controller.stop();

    assert_eq!(
        entries(&audit),
        [
            from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
            from_client("MODBUS_WRITE_COUNT", "requests=4"),
        ]
    );
}

#[test]
fn reads_leave_no_entry() {
    let (controller, _memory, port, audit) = running_server_with_audit();
    let mut client = connect(port).unwrap();

    // FC01 to FC04, one value from address 0.
    for function in 1..=4 {
        let reply = transact(&mut client, &[function, 0, 0, 0, 1]).unwrap();
        assert_eq!(reply[0], function, "{reply:?}");
    }
    controller.stop();

    assert_eq!(entries(&audit), []);
}

#[test]
fn a_write_of_nothing_is_refused_and_recorded() {
    let (controller, _memory, port, audit) = running_server_with_audit();
    let mut client = connect(port).unwrap();

    // FC15 and FC16 from address 0 with quantity 0 and no data bytes.
    for function in [0x0F, 0x10] {
        let reply = transact(&mut client, &[function, 0, 0, 0, 0, 0]).unwrap();
        assert_eq!(reply, [function | 0x80, 3]);
    }
    write_r0(&mut client, 5).unwrap();
    controller.stop();
    assert_eq!(
        entries(&audit),
        [
            refusal("reason=quantity FC15 addr=0 qty=0"),
            from_client("MODBUS_WRITE", "FC06 addr=0 R0=5"),
            refusal_count("reason=quantity requests=1"),
        ]
    );
}

fn refusal_count(detail: &str) -> (String, String, String) {
    from_client("MODBUS_WRITE_REFUSED_COUNT", detail)
}

/// The write path of the service without a socket: `answer_request` behind
/// a write log of its own.
struct Audited {
    pub(super) memory: Arc<PlcMemory>,
    pub(super) map: Arc<ModbusMap>,
    pub(super) audit: Arc<AuditTrail>,
    pub(super) log: Arc<WriteLog>,
}
impl Audited {
    pub(super) fn new((memory, map): (Arc<PlcMemory>, Arc<ModbusMap>)) -> Self {
        let audit = AuditTrail::new();
        let log = WriteLog::new(Arc::clone(&memory), Arc::clone(&audit));
        Self {
            memory,
            map,
            audit,
            log,
        }
    }

    pub(super) fn send(&self, request: Request<'static>) -> Result<Response, ExceptionCode> {
        self.log
            .handle(|| answer_request(&self.memory, &self.map, request))
    }

    pub(super) fn fc16(&self, addr: u16, values: &[u16]) -> Result<Response, ExceptionCode> {
        let values = std::borrow::Cow::Owned(values.to_vec());
        self.send(Request::WriteMultipleRegisters(addr, values))
    }
}

#[test]
fn each_refusal_is_recorded_once_over_new_connections() {
    let (controller, memory, port, audit) = running_server_with_audit();
    controller
        .map()
        .set_all(ModbusMapSnapshot {
            entries: vec![hr(0, 0, false), hr(1, 1, true)],
            identity_fallback: false,
            write_protect_mode: WriteProtectMode::Strict,
        })
        .unwrap();
    seed_holdings(&memory, &THREE);

    // (writes enabled, PDU, exception code)
    let attempts: [(bool, &[u8], u8); 4] = [
        (false, &[0x06, 0, 0, 0, 99], 4),
        (true, &[0x06, 0, 1, 0, 99], 2),
        (true, &[0x06, 0, 2, 0, 99], 2),
        (true, &[0x16, 0, 0, 0xFF, 0xFF, 0, 0], 1),
    ];
    for (enabled, pdu, code) in attempts {
        memory.set_allow_modbus_write(enabled);
        for _ in 0..3 {
            let reply = transact(&mut connect(port).unwrap(), pdu).unwrap();
            assert_eq!(reply, [pdu[0] | 0x80, code], "{pdu:?}");
        }
    }
    controller.stop();

    assert_holdings(&memory, &THREE);
    assert_eq!(
        entries(&audit),
        [
            refusal("reason=write_disabled FC06 addr=0 qty=1"),
            refusal("reason=protected FC06 addr=1 qty=1"),
            refusal("reason=unmapped FC06 addr=2 qty=1"),
            refusal("reason=unsupported FC22 addr=0 qty=1"),
            refusal_count("reason=write_disabled requests=2"),
            refusal_count("reason=protected requests=2"),
            refusal_count("reason=unmapped requests=2"),
            refusal_count("reason=unsupported requests=2"),
        ]
    );
}

/// One request to a server of its own: it must get exception `code`, change
/// nothing and leave the one entry with `detail`.
fn assert_refusal(write_enabled: bool, pdu: &[u8], code: u8, detail: &str) {
    let (controller, memory, port, audit) = running_server_with_audit();
    memory.set_allow_modbus_write(write_enabled);
    let image = serde_json::to_value(memory.snapshot()).unwrap();

    let reply = transact(&mut connect(port).unwrap(), pdu).unwrap();
    controller.stop();

    assert_eq!(reply, [pdu[0] | 0x80, code], "{detail}");
    assert_eq!(serde_json::to_value(memory.snapshot()).unwrap(), image);
    assert_eq!(entries(&audit), [refusal(detail)]);
}

#[test]
fn all_write_functions_are_counted_as_refusals() {
    // FC05, FC06, FC15 and FC16, the last two also with quantity 0.
    let gated: [(&[u8], &str); 6] = [
        (&[0x05, 0, 0, 0xFF, 0], "FC05 addr=0 qty=1"),
        (&[0x06, 0, 0, 0, 7], "FC06 addr=0 qty=1"),
        (&[0x0F, 0, 0, 0, 2, 1, 0b11], "FC15 addr=0 qty=2"),
        (&[0x10, 0, 0, 0, 2, 4, 0, 1, 0, 2], "FC16 addr=0 qty=2"),
        (&[0x0F, 0, 0, 0, 0, 0], "FC15 addr=0 qty=0"),
        (&[0x10, 0, 0, 0, 0, 0], "FC16 addr=0 qty=0"),
    ];
    for (pdu, request) in gated {
        let detail = format!("reason=write_disabled {request}");
        assert_refusal(false, pdu, 4, &detail);
    }

    let unsupported: [(&[u8], &str); 3] = [
        // FC21: one record of one register, 9 bytes after the count.
        (&[0x15, 9, 6, 0, 4, 0, 7, 0, 1, 0x06, 0xAF], "FC21"),
        // FC22: mask write of register 4.
        (&[0x16, 0, 4, 0, 0xF2, 0, 0x25], "FC22 addr=4 qty=1"),
        // FC23: read 2 registers from 3, write 2 from 14.
        (
            &[0x17, 0, 3, 0, 2, 0, 14, 0, 2, 4, 0, 1, 0, 2],
            "FC23 addr=14 qty=2",
        ),
    ];
    for (pdu, request) in unsupported {
        let detail = format!("reason=unsupported {request}");
        assert_refusal(false, pdu, 1, &detail);
        assert_refusal(true, pdu, 1, &detail);
    }
}

#[test]
fn address_outside_memory_or_past_the_end_is_unmapped() {
    // A rule that leads outside the PLC memory, and one at the last address.
    let audited = Audited::new(writable(
        WriteProtectMode::Strict,
        vec![hr(0, 4096, false), hr(65535, 0, false)],
    ));

    assert_eq!(
        audited
            .send(Request::WriteSingleRegister(0, 1))
            .unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_eq!(
        audited.fc16(65535, &[1, 2]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    audited.log.flush();

    assert_eq!(
        entries(&audited.audit),
        [
            refusal("reason=unmapped FC06 addr=0 qty=1"),
            refusal_count("reason=unmapped requests=1"),
        ]
    );
}

#[test]
fn silent_drop_counts_dropped_values() {
    let audited = Audited::new(writable(
        WriteProtectMode::SilentDrop,
        vec![hr(104, 103, true), hr(105, 104, true)],
    ));

    // Acknowledged, although nothing is written.
    audited.fc16(104, &[1, 2]).unwrap();
    audited.fc16(104, &[3, 4]).unwrap();
    audited.send(Request::WriteSingleRegister(104, 5)).unwrap();
    audited.log.flush();

    assert_holdings(&audited.memory, &[(103, 0), (104, 0)]);
    assert_eq!(
        entries(&audited.audit),
        [
            refusal("reason=silent_drop FC16 addr=104 qty=2 values=2 R103 R104"),
            refusal_count("reason=silent_drop values=3"),
        ]
    );
}

#[test]
fn partly_dropped_write_leaves_a_trace_in_both_counts() {
    let audited = Audited::new(writable(
        WriteProtectMode::SilentDrop,
        vec![hr(0, 0, false), hr(1, 1, true), hr(2, 2, false)],
    ));
    seed_holdings(&audited.memory, &THREE);

    audited.fc16(0, &[1, 2, 3]).unwrap();
    audited.log.flush();

    assert_holdings(&audited.memory, &[(0, 1), (1, 11), (2, 3)]);
    assert_eq!(
        entries(&audited.audit),
        [
            from_client("MODBUS_WRITE", "FC16 addr=0 qty=3 written=2 R0=1 R2=3"),
            refusal("reason=silent_drop FC16 addr=0 qty=3 values=1 R1"),
        ]
    );
}

#[test]
fn partly_dropped_write_that_is_refused_counts_once() {
    // Address 1 is protected and dropped, address 2 has no rule.
    let audited = Audited::new(writable(
        WriteProtectMode::SilentDrop,
        vec![hr(0, 0, false), hr(1, 1, true)],
    ));
    seed_holdings(&audited.memory, &THREE);

    assert_eq!(
        audited.fc16(0, &[1, 2, 3]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    audited.log.flush();

    assert_holdings(&audited.memory, &THREE);
    assert_eq!(
        entries(&audited.audit),
        [refusal("reason=unmapped FC16 addr=0 qty=3")]
    );
}

#[test]
fn diagnostics_leave_no_entry() {
    let (controller, _memory, port, audit) = running_server_with_audit();
    let mut client = connect(port).unwrap();

    // FC08 diagnostics, FC17 report server id and a function nobody knows.
    for pdu in [&[0x08, 0, 0, 0x12, 0x34][..], &[0x11], &[0x41, 0]] {
        let reply = transact(&mut client, pdu).unwrap();
        assert_eq!(reply, [pdu[0] | 0x80, 1], "{pdu:?}");
    }
    controller.stop();

    assert_eq!(entries(&audit), []);
}
