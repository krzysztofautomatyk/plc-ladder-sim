//! Tests of `modbus_map`.

use super::*;

fn empty_snap(entries: Vec<ModbusMapEntry>) -> ModbusMapSnapshot {
    ModbusMapSnapshot {
        entries,
        identity_fallback: false,
        write_protect_mode: WriteProtectMode::Strict,
    }
}

fn direct_bit(
    id: &str,
    plc: MemArea,
    plc_i: u16,
    table: ModbusTable,
    mb: u16,
    wp: bool,
) -> ModbusMapEntry {
    ModbusMapEntry {
        id: id.into(),
        enabled: true,
        mapping_type: MappingType::Direct,
        symbol_name: String::new(),
        plc_area: plc,
        plc_start: plc_i,
        plc_bit_offset: 0,
        modbus_table: table,
        modbus_start: mb,
        length: 1,
        is_write_protected: wp,
        comment: String::new(),
    }
}

#[test]
fn default_map_is_valid() {
    let m = ModbusMap::new();
    let snap = m.snapshot();
    assert!(!snap.entries.is_empty());
    assert!(validate_snapshot(&snap).is_ok());
    assert!(m.resolve_bit(ModbusTable::Coil, 200).is_some());
}

#[test]
fn rejects_illegal_direct_cross_kind() {
    let e = direct_bit("bad", MemArea::Holding, 0, ModbusTable::Coil, 0, false);
    assert!(validate_entry(&e).is_err());
}

#[test]
fn rejects_overlapping_modbus_addresses() {
    let snap = empty_snap(vec![
        direct_bit("a", MemArea::Coil, 0, ModbusTable::Coil, 5, false),
        direct_bit("b", MemArea::Coil, 1, ModbusTable::Coil, 5, false),
    ]);
    assert!(validate_snapshot(&snap).is_err());
}

#[test]
fn bit_to_register_and_register_to_bit_compile() {
    let snap = empty_snap(vec![
        ModbusMapEntry {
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
        },
        ModbusMapEntry {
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
        },
    ]);
    let m = ModbusMap::new();
    m.set_all(snap).unwrap();

    match m.resolve_reg(ModbusTable::Holding, 100).unwrap() {
        ResolvedReg::FromBits { area, start, .. } => {
            assert_eq!(area, MemArea::MemoryBit);
            assert_eq!(start, 0);
        }
        other => panic!("expected FromBits, got {other:?}"),
    }
    match m.resolve_bit(ModbusTable::Coil, 101).unwrap() {
        ResolvedBit::FromWord {
            word_index, bit, ..
        } => {
            assert_eq!(word_index, 10);
            assert_eq!(bit, 0);
        }
        other => panic!("expected FromWord, got {other:?}"),
    }
    match m.resolve_bit(ModbusTable::Coil, 116).unwrap() {
        ResolvedBit::FromWord {
            bit,
            write_protected,
            ..
        } => {
            assert_eq!(bit, 15);
            assert!(write_protected);
        }
        other => panic!("expected FromWord, got {other:?}"),
    }
}

#[test]
fn identity_fallback_never_exposes_memory_bit() {
    let m = ModbusMap::new();
    // Clear custom rules; keep identity on.
    m.set_all(ModbusMapSnapshot {
        entries: vec![],
        identity_fallback: true,
        write_protect_mode: WriteProtectMode::Strict,
    })
    .unwrap();
    // Coil 0 → Coil 0 via identity, not MemoryBit.
    match m.resolve_bit(ModbusTable::Coil, 0).unwrap() {
        ResolvedBit::Direct { area, .. } => assert_eq!(area, MemArea::Coil),
        other => panic!("{other:?}"),
    }
    // No identity path for inventing M from holding table bits.
    assert!(m.resolve_bit(ModbusTable::Holding, 0).is_none());
}

#[test]
fn serde_accepts_legacy_field_names() {
    let json = r#"{
            "entries": [{
                "id": "legacy",
                "enabled": true,
                "symbol_name": "",
                "plc_area": "coil",
                "plc_index": 3,
                "modbus_table": "coil",
                "modbus_address": 7,
                "comment": "old"
            }],
            "identity_fallback": false
        }"#;
    let snap: ModbusMapSnapshot = serde_json::from_str(json).unwrap();
    assert_eq!(snap.entries[0].plc_start, 3);
    assert_eq!(snap.entries[0].modbus_start, 7);
    assert_eq!(snap.entries[0].mapping_type, MappingType::Direct);
    assert!(!snap.entries[0].is_write_protected);
    assert_eq!(snap.write_protect_mode, WriteProtectMode::Strict);
    validate_snapshot(&snap).unwrap();
}

#[test]
fn set_all_rejects_invalid_keeps_previous() {
    let m = ModbusMap::new();
    let before = m.snapshot().entries.len();
    let bad = empty_snap(vec![direct_bit(
        "x",
        MemArea::Holding,
        0,
        ModbusTable::Coil,
        0,
        false,
    )]);
    assert!(m.set_all(bad).is_err());
    assert_eq!(m.snapshot().entries.len(), before);
}

#[test]
fn inputs_and_registers_of_timers_are_never_writable() {
    let mut long = direct_bit(
        "bank",
        MemArea::Holding,
        2046,
        ModbusTable::Holding,
        0,
        false,
    );
    long.length = 4;
    let whole = direct_bit(
        "t0",
        MemArea::Holding,
        2048,
        ModbusTable::Holding,
        10,
        false,
    );
    let input = direct_bit("i0", MemArea::Discrete, 0, ModbusTable::Coil, 0, false);
    let table = direct_bit("m0", MemArea::MemoryBit, 0, ModbusTable::Discrete, 0, false);
    let map = ModbusMap::new();
    let mut snap = empty_snap(vec![long, whole, input, table]);
    snap.identity_fallback = true;
    map.set_all(snap).unwrap();

    let register = |addr| {
        let found = map.resolve_reg(ModbusTable::Holding, addr);
        found.unwrap().write_protected()
    };
    // R2046 and R2047 are free, T0 begins at R2048.
    assert_eq!(
        [0, 1, 2, 3, 10].map(register),
        [false, false, true, true, true]
    );
    // Without a rule: the same.
    assert_eq!(
        [2047, 2048, 3583, 3584].map(register),
        [false, true, true, false]
    );
    assert!(map
        .resolve_bit(ModbusTable::Coil, 0)
        .unwrap()
        .write_protected());
    // The window shows what counts.
    let shown = map.snapshot().entries;
    let shown: Vec<bool> = shown.iter().map(|e| e.is_write_protected).collect();
    assert_eq!(shown, [false, true, true, true]);
}

#[test]
fn a_file_with_the_old_mode_is_read_as_strict() {
    let text = r#"{"entries": [], "write_protect_mode": "silent_drop"}"#;
    let snap: ModbusMapSnapshot = serde_json::from_str(text).unwrap();
    assert_eq!(snap.write_protect_mode, WriteProtectMode::Strict);
}
