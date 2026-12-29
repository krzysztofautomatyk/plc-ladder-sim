//! The map without any rule of the user.

use super::*;

pub(super) fn default_map() -> Vec<ModbusMapEntry> {
    let mut v = Vec::new();
    // Direct: first 16 I/Q (identity-style) — I write-protected (physical inputs).
    for i in 0..16u16 {
        v.push(ModbusMapEntry {
            id: format!("map_i{i}"),
            enabled: true,
            mapping_type: MappingType::Direct,
            symbol_name: if i == 0 {
                "Start_PB".into()
            } else {
                String::new()
            },
            plc_area: MemArea::Discrete,
            plc_start: i,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::Discrete,
            modbus_start: i,
            length: 1,
            is_write_protected: true,
            comment: format!("I{i} → DI{i} (RO)"),
        });
        v.push(ModbusMapEntry {
            id: format!("map_q{i}"),
            enabled: true,
            mapping_type: MappingType::Direct,
            symbol_name: if i == 0 {
                "Motor_Run".into()
            } else {
                String::new()
            },
            plc_area: MemArea::Coil,
            plc_start: i,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::Coil,
            modbus_start: i,
            length: 1,
            is_write_protected: false,
            comment: format!("Q{i} → Coil{i}"),
        });
    }
    // Key holding registers + reserved setpoint (write-protected).
    for i in [0u16, 1, 40, 41, 42] {
        v.push(ModbusMapEntry {
            id: format!("map_mw{i}"),
            enabled: true,
            mapping_type: MappingType::Direct,
            symbol_name: String::new(),
            plc_area: MemArea::Holding,
            plc_start: i,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::Holding,
            modbus_start: i,
            length: 1,
            is_write_protected: false,
            comment: format!("R{i} → HR{i}"),
        });
    }
    v.push(ModbusMapEntry {
        id: "map_r500_wp".into(),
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
        comment: "R500 reserved setpoint (write-protected)".into(),
    });
    // BitToRegister: M0–M15 → HR100
    v.push(ModbusMapEntry {
        id: "map_m0_15_hr100".into(),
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
        comment: "M0–M15 packed → HR100".into(),
    });
    // RegisterToBit: R10 → coils 101–116 (write-protected status bits)
    v.push(ModbusMapEntry {
        id: "map_r10_coils101".into(),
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
        comment: "R10 bits → Coil101–116 (RO)".into(),
    });
    // Direct: M100 → Coil 200 (remote AUTO — SCADA writable when global writes on)
    v.push(ModbusMapEntry {
        id: "map_m100_coil200".into(),
        enabled: true,
        mapping_type: MappingType::Direct,
        symbol_name: String::new(),
        plc_area: MemArea::MemoryBit,
        plc_start: 100,
        plc_bit_offset: 0,
        modbus_table: ModbusTable::Coil,
        modbus_start: 200,
        length: 1,
        is_write_protected: false,
        comment: "M100 → Coil200 remote AUTO".into(),
    });
    for i in 0..8u16 {
        v.push(ModbusMapEntry {
            id: format!("map_ir{i}"),
            enabled: true,
            mapping_type: MappingType::Direct,
            symbol_name: String::new(),
            plc_area: MemArea::InputReg,
            plc_start: i,
            plc_bit_offset: 0,
            modbus_table: ModbusTable::InputReg,
            modbus_start: i,
            length: 1,
            is_write_protected: true,
            comment: format!("IW{i} → IR{i} (RO)"),
        });
    }
    v
}
