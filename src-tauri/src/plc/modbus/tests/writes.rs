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

#[test]
fn a_write_of_no_value_or_of_too_many_is_refused() {
    let (memory, map) = writable(WriteProtectMode::Strict, vec![]);
    let refused = Err(ExceptionCode::IllegalDataValue);
    assert_eq!(fc15(&memory, &map, 0, &[]), refused);
    assert_eq!(fc15(&memory, &map, 0, &[true; 1969]), refused);
    assert_eq!(fc16(&memory, &map, 0, &[]), refused);
    assert_eq!(fc16(&memory, &map, 0, &[1; 124]), refused);
    assert!(!memory.get_coil(0).unwrap(), "nothing was written");
}

/// Addresses end at 65535; the last one was once repeated to fill the answer.
#[test]
fn a_read_past_the_last_address_is_refused() {
    let (memory, map) = writable(WriteProtectMode::Strict, vec![hr(u16::MAX, 5, false)]);
    let read = |qty| {
        let request = Request::ReadHoldingRegisters(u16::MAX, qty);
        handle_request(&memory, &map, request)
    };
    assert_eq!(read(1), Ok(Response::ReadHoldingRegisters(vec![0])));
    assert_eq!(read(2), Err(ExceptionCode::IllegalDataAddress));
}

/// A client writes a value over 100 registers again and again, and reads them
/// back, while something else holds the gate as a scan does. Neither ever meets
/// half of a write of the other.
#[test]
fn a_request_and_a_scan_never_meet_half_way() {
    let (memory, map) = writable(
        WriteProtectMode::Strict,
        (0..100).map(|i| hr(i, i, false)).collect(),
    );
    let all_equal = |values: &[u16]| values.windows(2).all(|pair| pair[0] == pair[1]);
    std::thread::scope(|scope| {
        let scan = scope.spawn(|| {
            for round in 0..2_000u16 {
                let _scan = memory.scan_gate.lock();
                let seen: Vec<u16> = (0..100).map(|i| memory.get_holding(i).unwrap()).collect();
                assert!(all_equal(&seen), "the scan saw half of a write");
                for i in 0..100 {
                    memory.set_holding(i, round).unwrap();
                }
            }
        });
        for round in 0..2_000u16 {
            fc16(&memory, &map, 0, &[round; 100]).unwrap();
            let request = Request::ReadHoldingRegisters(0, 100);
            match handle_request(&memory, &map, request).unwrap() {
                Response::ReadHoldingRegisters(seen) => {
                    assert!(all_equal(&seen), "the client saw half of a scan");
                }
                other => panic!("{other:?}"),
            }
        }
        scan.join().unwrap();
    });
}
