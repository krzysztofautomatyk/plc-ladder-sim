//! A write of many values is done as a whole or not at all.

use super::*;

fn fc15(
    memory: &PlcMemory,
    map: &ModbusMap,
    addr: u16,
    values: &[bool],
) -> Result<Response, ExceptionCode> {
    let values = std::borrow::Cow::Owned(values.to_vec());
    handle_request(memory, map, Request::WriteMultipleCoils(addr, values))
}

#[test]
fn fc16_protected_register_rejects_whole_request() {
    let (memory, map) = writable(
        WriteProtectMode::Strict,
        vec![hr(0, 0, false), hr(1, 1, true), hr(2, 2, false)],
    );
    seed_holdings(&memory, &THREE);
    assert_eq!(
        fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_holdings(&memory, &THREE);
}

#[test]
fn fc16_unmapped_address_rejects_whole_request() {
    let (memory, map) = writable(
        WriteProtectMode::Strict,
        vec![hr(0, 0, false), hr(2, 2, false)],
    );
    seed_holdings(&memory, &THREE);
    assert_eq!(
        fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_holdings(&memory, &THREE);
}

#[test]
fn fc16_out_of_range_plc_index_rejects_whole_request() {
    let (memory, map) = writable(
        WriteProtectMode::Strict,
        vec![hr(0, 0, false), hr(1, 4096, false), hr(2, 2, false)],
    );
    seed_holdings(&memory, &THREE);
    assert_eq!(
        fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_holdings(&memory, &THREE);
}

#[test]
fn packed_register_past_end_of_memory_changes_no_bit() {
    let (memory, map) = writable(
        WriteProtectMode::Strict,
        vec![
            hr(0, 0, false),
            rule(
                MappingType::BitToRegister,
                MemArea::MemoryBit,
                4090,
                ModbusTable::Holding,
                1,
                false,
            ),
        ],
    );
    seed_holdings(&memory, &[(0, 10)]);
    let seeded = |i: u16| i.is_multiple_of(2);
    for i in 4090..4096u16 {
        memory.set_memory_bit(i, seeded(i)).unwrap();
    }
    let unchanged = || {
        assert_holdings(&memory, &[(0, 10)]);
        for i in 4090..4096u16 {
            assert_eq!(memory.get_memory_bit(i).unwrap(), seeded(i), "M{i}");
        }
    };

    assert_eq!(
        fc16(&memory, &map, 0, &[1, 0xFFFF]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    unchanged();
    assert_eq!(
        handle_request(&memory, &map, Request::WriteSingleRegister(1, 0xFFFF)).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    unchanged();
}

#[test]
fn fc16_address_overflow_rejects_whole_request() {
    let (memory, map) = writable(WriteProtectMode::Strict, vec![hr(65535, 0, false)]);
    seed_holdings(&memory, &[(0, 10)]);
    assert_eq!(
        fc16(&memory, &map, 65535, &[1, 2]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_holdings(&memory, &[(0, 10)]);
}

#[test]
fn fc16_silent_drop_skips_only_the_protected_register() {
    let (memory, map) = writable(
        WriteProtectMode::SilentDrop,
        vec![hr(0, 0, false), hr(1, 1, true), hr(2, 2, false)],
    );
    seed_holdings(&memory, &THREE);
    fc16(&memory, &map, 0, &[1, 2, 3]).unwrap();
    assert_holdings(&memory, &[(0, 1), (1, 11), (2, 3)]);
}

#[test]
fn fc16_silent_drop_still_rejects_unmapped_address() {
    let (memory, map) = writable(
        WriteProtectMode::SilentDrop,
        vec![hr(0, 0, false), hr(2, 2, false)],
    );
    seed_holdings(&memory, &THREE);
    assert_eq!(
        fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    assert_holdings(&memory, &THREE);
}

#[test]
fn fc15_requires_enable_and_then_applies() {
    let memory = PlcMemory::new().into_arc();
    let map = ModbusMap::new();
    assert_eq!(
        fc15(&memory, &map, 0, &[true, true]).unwrap_err(),
        ExceptionCode::ServerDeviceFailure
    );
    assert!(!memory.get_coil(0).unwrap());
    assert!(!memory.get_coil(1).unwrap());

    memory.set_allow_modbus_write(true);
    fc15(&memory, &map, 0, &[true, true]).unwrap();
    assert!(memory.get_coil(0).unwrap());
    assert!(memory.get_coil(1).unwrap());
}

/// FC15 with all-true values must fail and leave every listed coil false.
fn assert_fc15_rejected(entries: Vec<ModbusMapEntry>, start: u16, qty: usize, coils: &[u16]) {
    let (memory, map) = writable(WriteProtectMode::Strict, entries);
    assert_eq!(
        fc15(&memory, &map, start, &vec![true; qty]).unwrap_err(),
        ExceptionCode::IllegalDataAddress
    );
    for &q in coils {
        assert!(!memory.get_coil(q).unwrap(), "Q{q}");
    }
}

#[test]
fn fc15_protected_coil_rejects_whole_request() {
    assert_fc15_rejected(
        vec![coil(0, 0, false), coil(1, 1, true), coil(2, 2, false)],
        0,
        3,
        &[0, 1, 2],
    );
}

#[test]
fn fc15_unmapped_coil_rejects_whole_request() {
    assert_fc15_rejected(vec![coil(0, 0, false), coil(2, 2, false)], 0, 3, &[0, 2]);
}

#[test]
fn fc15_out_of_range_plc_index_rejects_whole_request() {
    assert_fc15_rejected(
        vec![coil(0, 0, false), coil(1, 4096, false), coil(2, 2, false)],
        0,
        3,
        &[0, 2],
    );
}

#[test]
fn fc15_address_overflow_rejects_whole_request() {
    assert_fc15_rejected(vec![coil(65535, 0, false)], 65535, 2, &[0]);
}

#[test]
fn fc15_applies_across_direct_and_register_to_bit_rules() {
    let (memory, map) = writable(
        WriteProtectMode::Strict,
        vec![
            coil(0, 0, false),
            rule(
                MappingType::RegisterToBit,
                MemArea::Holding,
                10,
                ModbusTable::Coil,
                1,
                false,
            ),
        ],
    );
    seed_holdings(&memory, &[(10, 0b1000)]);
    fc15(&memory, &map, 0, &[true, true, false, true]).unwrap();
    assert!(memory.get_coil(0).unwrap());
    assert_holdings(&memory, &[(10, 0b1101)]);
}
