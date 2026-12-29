//! Mapped reads and single writes, the limits and the gate of writes.

use super::*;

#[test]
fn internal_memory_reachable_only_via_explicit_map() {
    use crate::plc::modbus_map::{
        MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
    };

    let memory = PlcMemory::new().into_arc();
    memory.set_memory_bit(3, true).unwrap();
    memory.set_memory_word(2, 9).unwrap();

    // Explicit Direct rules expose M/MR (enterprise matrix).
    let map = ModbusMap::new();
    map.set_all(ModbusMapSnapshot {
        identity_fallback: false,
        write_protect_mode: WriteProtectMode::Strict,
        entries: vec![
            ModbusMapEntry {
                id: "m".into(),
                enabled: true,
                mapping_type: MappingType::Direct,
                symbol_name: String::new(),
                plc_area: MemArea::MemoryBit,
                plc_start: 3,
                plc_bit_offset: 0,
                modbus_table: ModbusTable::Coil,
                modbus_start: 0,
                length: 1,
                is_write_protected: false,
                comment: String::new(),
            },
            ModbusMapEntry {
                id: "r".into(),
                enabled: true,
                mapping_type: MappingType::Direct,
                symbol_name: String::new(),
                plc_area: MemArea::MemoryWord,
                plc_start: 2,
                plc_bit_offset: 0,
                modbus_table: ModbusTable::Holding,
                modbus_start: 0,
                length: 1,
                is_write_protected: false,
                comment: String::new(),
            },
        ],
    })
    .unwrap();

    assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 0).unwrap());
    assert_eq!(
        read_reg_mapped(&memory, &map, ModbusTable::Holding, 0).unwrap(),
        9
    );
    memory.set_allow_modbus_write(true);
    handle_request(&memory, &map, Request::WriteSingleCoil(0, false)).unwrap();
    assert!(!memory.get_memory_bit(3).unwrap());
    handle_request(&memory, &map, Request::WriteSingleRegister(0, 5)).unwrap();
    assert_eq!(memory.get_memory_word(2).unwrap(), 5);

    // Identity fallback never invents M/MR exposure.
    map.set_all(ModbusMapSnapshot {
        identity_fallback: true,
        write_protect_mode: WriteProtectMode::Strict,
        entries: vec![],
    })
    .unwrap();
    // Coil 0 → Q0 identity, not M0.
    memory.set_coil(0, true).unwrap();
    memory.set_memory_bit(0, false).unwrap();
    assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 0).unwrap());
    assert!(!memory.get_memory_bit(0).unwrap());
}

#[test]
fn bit_to_register_packs_and_unpacks_memory_bits() {
    use crate::plc::modbus_map::{
        MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
    };

    let memory = PlcMemory::new().into_arc();
    for i in 0..16u16 {
        memory.set_memory_bit(i, i % 2 == 0).unwrap();
    }
    let map = ModbusMap::new();
    map.set_all(ModbusMapSnapshot {
        identity_fallback: false,
        write_protect_mode: WriteProtectMode::Strict,
        entries: vec![ModbusMapEntry {
            id: "b2r".into(),
            enabled: true,
            mapping_type: MappingType::BitToRegister,
            symbol_name: String::new(),
            plc_area: MemArea::MemoryBit,
            plc_start: 0,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::Holding,
            modbus_start: 100,
            length: 1,
            is_write_protected: false,
            comment: String::new(),
        }],
    })
    .unwrap();

    // Even indices set → bits 0,2,4,...,14 → 0x5555
    assert_eq!(
        read_reg_mapped(&memory, &map, ModbusTable::Holding, 100).unwrap(),
        0x5555
    );

    memory.set_allow_modbus_write(true);
    handle_request(&memory, &map, Request::WriteSingleRegister(100, 0x00FF)).unwrap();
    for i in 0..16u16 {
        assert_eq!(
            memory.get_memory_bit(i).unwrap(),
            i < 8,
            "bit M{i} after unpack"
        );
    }
}

#[test]
fn register_to_bit_extracts_status_bits() {
    use crate::plc::modbus_map::{
        MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
    };

    let memory = PlcMemory::new().into_arc();
    memory.set_holding(10, 0b1000_0000_0000_0001).unwrap(); // bits 0 and 15
    let map = ModbusMap::new();
    map.set_all(ModbusMapSnapshot {
        identity_fallback: false,
        write_protect_mode: WriteProtectMode::Strict,
        entries: vec![ModbusMapEntry {
            id: "r2b".into(),
            enabled: true,
            mapping_type: MappingType::RegisterToBit,
            symbol_name: String::new(),
            plc_area: MemArea::Holding,
            plc_start: 10,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::Coil,
            modbus_start: 101,
            length: 16,
            is_write_protected: true,
            comment: String::new(),
        }],
    })
    .unwrap();

    assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 101).unwrap());
    assert!(!read_bit_mapped(&memory, &map, ModbusTable::Coil, 102).unwrap());
    assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 116).unwrap());

    // Write protected + Strict → exception, R10 unchanged.
    memory.set_allow_modbus_write(true);
    assert_eq!(
        handle_request(&memory, &map, Request::WriteSingleCoil(101, false)).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_eq!(memory.get_holding(10).unwrap(), 0b1000_0000_0000_0001);
}

#[test]
fn write_protect_silent_drop_acks_without_mutation() {
    use crate::plc::modbus_map::{
        MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
    };

    let memory = PlcMemory::new().into_arc();
    memory.set_holding(500, 42).unwrap();
    let map = ModbusMap::new();
    map.set_all(ModbusMapSnapshot {
        identity_fallback: false,
        write_protect_mode: WriteProtectMode::SilentDrop,
        entries: vec![ModbusMapEntry {
            id: "wp".into(),
            enabled: true,
            mapping_type: MappingType::Direct,
            symbol_name: String::new(),
            plc_area: MemArea::Holding,
            plc_start: 500,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::Holding,
            modbus_start: 500,
            length: 1,
            is_write_protected: true,
            comment: String::new(),
        }],
    })
    .unwrap();

    memory.set_allow_modbus_write(true);
    // Handler returns success but value stays 42.
    handle_request(&memory, &map, Request::WriteSingleRegister(500, 99)).unwrap();
    assert_eq!(memory.get_holding(500).unwrap(), 42);
}

#[test]
fn write_protect_strict_returns_illegal_data_address() {
    use crate::plc::modbus_map::{
        MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
    };

    let memory = PlcMemory::new().into_arc();
    memory.set_holding(500, 42).unwrap();
    let map = ModbusMap::new();
    map.set_all(ModbusMapSnapshot {
        identity_fallback: false,
        write_protect_mode: WriteProtectMode::Strict,
        entries: vec![ModbusMapEntry {
            id: "wp".into(),
            enabled: true,
            mapping_type: MappingType::Direct,
            symbol_name: String::new(),
            plc_area: MemArea::Holding,
            plc_start: 500,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::Holding,
            modbus_start: 500,
            length: 1,
            is_write_protected: true,
            comment: String::new(),
        }],
    })
    .unwrap();

    memory.set_allow_modbus_write(true);
    let err = handle_request(&memory, &map, Request::WriteSingleRegister(500, 99)).unwrap_err();
    assert_eq!(err, ExceptionCode::IllegalDataAddress);
    assert_eq!(memory.get_holding(500).unwrap(), 42);
}

#[test]
fn write_requests_require_explicit_enable() {
    let memory = PlcMemory::new().into_arc();
    let map = ModbusMap::new();

    let err = handle_request(&memory, &map, Request::WriteSingleCoil(0, true)).unwrap_err();
    assert_eq!(err, ExceptionCode::ServerDeviceFailure);
    assert!(!memory.get_coil(0).unwrap());

    memory.set_allow_modbus_write(true);
    handle_request(&memory, &map, Request::WriteSingleCoil(0, true)).unwrap();
    assert!(memory.get_coil(0).unwrap());
}

#[test]
fn reads_resolve_all_tables_via_identity_map() {
    let memory = PlcMemory::new().into_arc();
    let map = ModbusMap::new();
    memory.set_coil(5, true).unwrap();
    memory.set_discrete(6, true).unwrap();
    memory.set_holding(7, 0xABCD).unwrap();
    memory.set_input_reg(2, 0x0042).unwrap();

    match handle_request(&memory, &map, Request::ReadCoils(5, 1)).unwrap() {
        Response::ReadCoils(bits) => assert_eq!(bits, vec![true]),
        other => panic!("unexpected {other:?}"),
    }
    match handle_request(&memory, &map, Request::ReadDiscreteInputs(6, 1)).unwrap() {
        Response::ReadDiscreteInputs(bits) => assert_eq!(bits, vec![true]),
        other => panic!("unexpected {other:?}"),
    }
    match handle_request(&memory, &map, Request::ReadHoldingRegisters(7, 1)).unwrap() {
        Response::ReadHoldingRegisters(regs) => assert_eq!(regs, vec![0xABCD]),
        other => panic!("unexpected {other:?}"),
    }
    match handle_request(&memory, &map, Request::ReadInputRegisters(2, 1)).unwrap() {
        Response::ReadInputRegisters(regs) => assert_eq!(regs, vec![0x0042]),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn quantity_limits_are_enforced() {
    let memory = PlcMemory::new().into_arc();
    let map = ModbusMap::new();

    // Zero quantity is illegal for every read.
    for req in [
        Request::ReadCoils(0, 0),
        Request::ReadDiscreteInputs(0, 0),
        Request::ReadHoldingRegisters(0, 0),
        Request::ReadInputRegisters(0, 0),
    ] {
        assert_eq!(
            handle_request(&memory, &map, req).unwrap_err(),
            ExceptionCode::IllegalDataValue
        );
    }

    // Over-limit quantities per Modbus spec (2000 bits / 125 regs).
    assert_eq!(
        handle_request(&memory, &map, Request::ReadCoils(0, 2001)).unwrap_err(),
        ExceptionCode::IllegalDataValue
    );
    assert_eq!(
        handle_request(&memory, &map, Request::ReadHoldingRegisters(0, 126)).unwrap_err(),
        ExceptionCode::IllegalDataValue
    );
}

#[test]
fn unsupported_function_yields_illegal_function() {
    let memory = PlcMemory::new().into_arc();
    let map = ModbusMap::new();
    let err = handle_request(
        &memory,
        &map,
        Request::ReadWriteMultipleRegisters(0, 1, 0, std::borrow::Cow::Owned(vec![1])),
    )
    .unwrap_err();
    assert_eq!(err, ExceptionCode::IllegalFunction);
}

#[test]
fn multiple_writes_require_enable_and_then_apply() {
    let memory = PlcMemory::new().into_arc();
    let map = ModbusMap::new();

    // Disabled: rejected, memory untouched.
    let err = handle_request(
        &memory,
        &map,
        Request::WriteMultipleRegisters(40, std::borrow::Cow::Owned(vec![11, 22, 33])),
    )
    .unwrap_err();
    assert_eq!(err, ExceptionCode::ServerDeviceFailure);
    assert_eq!(memory.get_holding(40).unwrap(), 0);

    // Enabled: applied.
    memory.set_allow_modbus_write(true);
    handle_request(
        &memory,
        &map,
        Request::WriteMultipleRegisters(40, std::borrow::Cow::Owned(vec![11, 22, 33])),
    )
    .unwrap();
    assert_eq!(memory.get_holding(40).unwrap(), 11);
    assert_eq!(memory.get_holding(41).unwrap(), 22);
    assert_eq!(memory.get_holding(42).unwrap(), 33);
}

/// Full network round-trip: real tokio-modbus client ↔ our TCP slave.
#[tokio::test]
async fn modbus_tcp_end_to_end_read_and_write_gate() {
    use tokio_modbus::client::tcp::connect;
    use tokio_modbus::client::{Reader, Writer};

    let memory = PlcMemory::new().into_arc();
    memory.set_holding(7, 4321).unwrap();
    memory.set_discrete(3, true).unwrap();
    let map = ModbusMap::new();

    // Ephemeral port avoids conflicts with the real service / other tests.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let service = PlcModbusService {
        memory: Arc::clone(&memory),
        map: Arc::clone(&map),
        write_log: WriteLog::new(Arc::clone(&memory), AuditTrail::new()),
    };
    let server = tokio::spawn(async move {
        let server = Server::new(listener);
        let on_connected = move |stream, socket_addr| {
            let service = service.clone();
            async move {
                accept_tcp_connection(stream, socket_addr, move |_addr| Ok(Some(service.clone())))
            }
        };
        let _ = server.serve(&on_connected, |_err| {}).await;
    });

    let mut ctx = connect(addr).await.expect("client connect");

    // Reads resolve through the identity map.
    let regs = ctx
        .read_holding_registers(7, 1)
        .await
        .expect("io")
        .expect("modbus");
    assert_eq!(regs, vec![4321]);
    let bits = ctx
        .read_discrete_inputs(3, 1)
        .await
        .expect("io")
        .expect("modbus");
    assert_eq!(bits, vec![true]);

    // Write disabled by default → Modbus exception, memory unchanged.
    let rejected = ctx.write_single_register(7, 999).await.expect("io");
    assert!(rejected.is_err(), "write must be rejected while disabled");
    assert_eq!(memory.get_holding(7).unwrap(), 4321);

    // Enable → write now applies over the wire.
    memory.set_allow_modbus_write(true);
    ctx.write_single_register(7, 999)
        .await
        .expect("io")
        .expect("modbus");
    assert_eq!(memory.get_holding(7).unwrap(), 999);

    ctx.write_single_coil(2, true)
        .await
        .expect("io")
        .expect("modbus");
    assert!(memory.get_coil(2).unwrap());

    let _ = ctx.disconnect().await;
    server.abort();
}
