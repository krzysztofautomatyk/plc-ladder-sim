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
