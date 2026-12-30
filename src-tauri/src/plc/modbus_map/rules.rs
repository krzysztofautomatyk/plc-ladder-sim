//! What a map may contain, and the index made of it.

use super::*;
use crate::plc::memory::BLOCK_BANK;

// ─── Validation & index compile ──────────────────────────────────────────────

fn is_bit_area(a: MemArea) -> bool {
    matches!(a, MemArea::Coil | MemArea::Discrete | MemArea::MemoryBit)
}

fn is_word_area(a: MemArea) -> bool {
    matches!(
        a,
        MemArea::Holding | MemArea::InputReg | MemArea::MemoryWord
    )
}

fn is_bit_table(t: ModbusTable) -> bool {
    matches!(t, ModbusTable::Coil | ModbusTable::Discrete)
}

fn is_reg_table(t: ModbusTable) -> bool {
    matches!(t, ModbusTable::Holding | ModbusTable::InputReg)
}

/// Values that a Modbus client never writes, whatever a rule says: inputs come from the
/// plant, and the registers of timers and counters from the engine.
pub fn clients_only_read(area: MemArea, index: u16) -> bool {
    match area {
        MemArea::Discrete | MemArea::InputReg | MemArea::Constant => true,
        MemArea::Holding => BLOCK_BANK.contains(&index),
        MemArea::Coil | MemArea::MemoryBit | MemArea::MemoryWord => false,
    }
}

/// Whether no address of the rule can be written.
pub(super) fn only_read(e: &ModbusMapEntry) -> bool {
    let last = match e.mapping_type {
        MappingType::Direct => e.plc_start.saturating_add(e.length.max(1) - 1),
        // Bits are never registers of a timer, and the other type has one register.
        MappingType::BitToRegister | MappingType::RegisterToBit => e.plc_start,
    };
    matches!(e.modbus_table, ModbusTable::Discrete | ModbusTable::InputReg)
        // The bank is one range, so its ends say it for all.
        || clients_only_read(e.plc_area, e.plc_start) && clients_only_read(e.plc_area, last)
}

/// Validate a full snapshot before install.
pub fn validate_snapshot(snap: &ModbusMapSnapshot) -> Result<(), String> {
    for (i, e) in snap.entries.iter().enumerate() {
        validate_entry(e).map_err(|msg| format!("entry[{i}] id={}: {msg}", e.id))?;
    }
    // Overlap check on enabled rules only (compile_indices also enforces this).
    compile_indices(&snap.entries).map(|_| ())
}

pub(super) fn validate_entry(e: &ModbusMapEntry) -> Result<(), String> {
    if e.plc_bit_offset > 15 {
        return Err(format!(
            "plc_bit_offset {} out of range 0–15",
            e.plc_bit_offset
        ));
    }
    match e.mapping_type {
        MappingType::Direct => {
            let bit_plc = is_bit_area(e.plc_area);
            let word_plc = is_word_area(e.plc_area);
            let bit_mb = is_bit_table(e.modbus_table);
            let reg_mb = is_reg_table(e.modbus_table);
            if bit_plc && bit_mb {
                // ok bit↔bit
            } else if word_plc && reg_mb {
                // ok word↔word
            } else {
                return Err(format!(
                    "Direct mapping requires bit↔bit or word↔word (plc={:?}, mb={:?})",
                    e.plc_area, e.modbus_table
                ));
            }
            if e.length == 0 {
                return Err("Direct length must be ≥ 1".into());
            }
        }
        MappingType::BitToRegister => {
            if !is_bit_area(e.plc_area) {
                return Err(format!(
                    "BitToRegister requires PLC bit area (got {:?})",
                    e.plc_area
                ));
            }
            if !is_reg_table(e.modbus_table) {
                return Err(format!(
                    "BitToRegister requires Modbus register table (got {:?})",
                    e.modbus_table
                ));
            }
            // Need 16 consecutive PLC bits starting at plc_start.
            if e.plc_start.checked_add(15).is_none() {
                return Err("BitToRegister plc_start overflows u16 for 16-bit span".into());
            }
        }
        MappingType::RegisterToBit => {
            if !is_word_area(e.plc_area) {
                return Err(format!(
                    "RegisterToBit requires PLC word area (got {:?})",
                    e.plc_area
                ));
            }
            if !is_bit_table(e.modbus_table) {
                return Err(format!(
                    "RegisterToBit requires Modbus coil/discrete table (got {:?})",
                    e.modbus_table
                ));
            }
            if e.modbus_start.checked_add(15).is_none() {
                return Err("RegisterToBit modbus_start overflows u16 for 16-bit span".into());
            }
            // Full 16-bit word export uses bits plc_bit_offset .. +15; only offset 0 fits.
            if e.plc_bit_offset != 0 {
                return Err(
                    "RegisterToBit requires plc_bit_offset=0 (exports all 16 bits of the word)"
                        .into(),
                );
            }
        }
    }
    Ok(())
}

type BitIndexMap = HashMap<(ModbusTable, u16), ResolvedBit>;

type RegIndexMap = HashMap<(ModbusTable, u16), ResolvedReg>;

pub(super) fn compile_indices(
    entries: &[ModbusMapEntry],
) -> Result<(BitIndexMap, RegIndexMap), String> {
    let mut bit_index: BitIndexMap = HashMap::new();
    let mut reg_index: RegIndexMap = HashMap::new();

    let insert_bit = |idx: &mut HashMap<(ModbusTable, u16), ResolvedBit>,
                      table: ModbusTable,
                      addr: u16,
                      r: ResolvedBit|
     -> Result<(), String> {
        if idx.insert((table, addr), r).is_some() {
            Err(format!(
                "overlapping Modbus bit mapping on {:?}:{addr}",
                table
            ))
        } else {
            Ok(())
        }
    };
    let insert_reg = |idx: &mut HashMap<(ModbusTable, u16), ResolvedReg>,
                      table: ModbusTable,
                      addr: u16,
                      r: ResolvedReg|
     -> Result<(), String> {
        if idx.insert((table, addr), r).is_some() {
            Err(format!(
                "overlapping Modbus register mapping on {:?}:{addr}",
                table
            ))
        } else {
            Ok(())
        }
    };

    for e in entries.iter().filter(|e| e.enabled) {
        validate_entry(e)?;
        let wp = e.is_write_protected;
        match e.mapping_type {
            MappingType::Direct => {
                if is_bit_table(e.modbus_table) {
                    let n = e.length.max(1);
                    for i in 0..n {
                        let mb = e
                            .modbus_start
                            .checked_add(i)
                            .ok_or_else(|| "modbus_start+length overflow".to_string())?;
                        let plc = e
                            .plc_start
                            .checked_add(i)
                            .ok_or_else(|| "plc_start+length overflow".to_string())?;
                        insert_bit(
                            &mut bit_index,
                            e.modbus_table,
                            mb,
                            ResolvedBit::Direct {
                                area: e.plc_area,
                                index: plc,
                                write_protected: wp || clients_only_read(e.plc_area, plc),
                            },
                        )?;
                    }
                } else {
                    let n = e.length.max(1);
                    for i in 0..n {
                        let mb = e
                            .modbus_start
                            .checked_add(i)
                            .ok_or_else(|| "modbus_start+length overflow".to_string())?;
                        let plc = e
                            .plc_start
                            .checked_add(i)
                            .ok_or_else(|| "plc_start+length overflow".to_string())?;
                        insert_reg(
                            &mut reg_index,
                            e.modbus_table,
                            mb,
                            ResolvedReg::Direct {
                                area: e.plc_area,
                                index: plc,
                                write_protected: wp || clients_only_read(e.plc_area, plc),
                            },
                        )?;
                    }
                }
            }
            MappingType::BitToRegister => {
                // One Modbus register packing 16 PLC bits starting at plc_start.
                insert_reg(
                    &mut reg_index,
                    e.modbus_table,
                    e.modbus_start,
                    ResolvedReg::FromBits {
                        area: e.plc_area,
                        start: e.plc_start,
                        write_protected: wp || clients_only_read(e.plc_area, e.plc_start),
                    },
                )?;
            }
            MappingType::RegisterToBit => {
                // 16 Modbus bits from one PLC word; bit i uses word bit (plc_bit_offset + i).
                for i in 0u16..16 {
                    let mb = e.modbus_start.saturating_add(i);
                    let bit = e.plc_bit_offset.saturating_add(i as u8);
                    if bit > 15 {
                        break;
                    }
                    insert_bit(
                        &mut bit_index,
                        e.modbus_table,
                        mb,
                        ResolvedBit::FromWord {
                            area: e.plc_area,
                            word_index: e.plc_start,
                            bit,
                            write_protected: wp || clients_only_read(e.plc_area, e.plc_start),
                        },
                    )?;
                }
            }
        }
    }

    Ok((bit_index, reg_index))
}
