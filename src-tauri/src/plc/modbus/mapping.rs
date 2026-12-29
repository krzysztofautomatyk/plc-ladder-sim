//! Modbus addresses to the memory of the PLC and back, in both widths.

use super::*;

// ─── Process-image accessors (area-aware) ────────────────────────────────────

fn get_plc_bit(memory: &PlcMemory, area: MemArea, index: u16) -> Result<bool, ExceptionCode> {
    match area {
        MemArea::Coil => memory
            .get_coil(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .get_discrete(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .get_memory_bit(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Holding => memory
            .get_holding(index)
            .map(|v| v != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .get_input_reg(index)
            .map(|v| v != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .get_memory_word(index)
            .map(|v| v != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn set_plc_bit(
    memory: &PlcMemory,
    area: MemArea,
    index: u16,
    value: bool,
) -> Result<(), ExceptionCode> {
    match area {
        MemArea::Coil => memory
            .set_coil(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .set_discrete(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .set_memory_bit(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Holding => memory
            .set_holding(index, if value { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .set_input_reg(index, if value { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .set_memory_word(index, if value { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn get_plc_word(memory: &PlcMemory, area: MemArea, index: u16) -> Result<u16, ExceptionCode> {
    match area {
        MemArea::Holding => memory
            .get_holding(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .get_input_reg(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .get_memory_word(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Coil => memory
            .get_coil(index)
            .map(|b| if b { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .get_discrete(index)
            .map(|b| if b { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .get_memory_bit(index)
            .map(|b| if b { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn set_plc_word(
    memory: &PlcMemory,
    area: MemArea,
    index: u16,
    value: u16,
) -> Result<(), ExceptionCode> {
    match area {
        MemArea::Holding => memory
            .set_holding(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .set_input_reg(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .set_memory_word(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Coil => memory
            .set_coil(index, value != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .set_discrete(index, value != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .set_memory_bit(index, value != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn get_word_bit(
    memory: &PlcMemory,
    area: MemArea,
    word_index: u16,
    bit: u8,
) -> Result<bool, ExceptionCode> {
    let word = get_plc_word(memory, area, word_index)?;
    Ok(((word >> bit) & 1) != 0)
}

fn set_word_bit(
    memory: &PlcMemory,
    area: MemArea,
    word_index: u16,
    bit: u8,
    value: bool,
) -> Result<(), ExceptionCode> {
    memory
        .set_word_bit(area, word_index, bit, value)
        .map_err(|_| ExceptionCode::IllegalDataAddress)
}

fn pack_bits(memory: &PlcMemory, area: MemArea, start: u16) -> Result<u16, ExceptionCode> {
    let mut word = 0u16;
    for i in 0u16..16 {
        let idx = start
            .checked_add(i)
            .ok_or(ExceptionCode::IllegalDataAddress)?;
        if get_plc_bit(memory, area, idx)? {
            word |= 1u16 << i;
        }
    }
    Ok(word)
}

fn unpack_bits(
    memory: &PlcMemory,
    area: MemArea,
    start: u16,
    value: u16,
) -> Result<(), ExceptionCode> {
    for i in 0u16..16 {
        let idx = start
            .checked_add(i)
            .ok_or(ExceptionCode::IllegalDataAddress)?;
        let bit = ((value >> i) & 1) != 0;
        set_plc_bit(memory, area, idx, bit)?;
    }
    Ok(())
}

// ─── Mapped Modbus table access ──────────────────────────────────────────────

pub(super) fn resolve_bit(
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<ResolvedBit, ExceptionCode> {
    map.resolve_bit(table, addr)
        .ok_or(ExceptionCode::IllegalDataAddress)
}

pub(super) fn read_bit(memory: &PlcMemory, target: ResolvedBit) -> Result<bool, ExceptionCode> {
    match target {
        ResolvedBit::Direct { area, index, .. } => get_plc_bit(memory, area, index),
        ResolvedBit::FromWord {
            area,
            word_index,
            bit,
            ..
        } => get_word_bit(memory, area, word_index, bit),
    }
}

pub(super) fn write_bit(
    memory: &PlcMemory,
    target: ResolvedBit,
    value: bool,
) -> Result<(), ExceptionCode> {
    match target {
        ResolvedBit::Direct { area, index, .. } => set_plc_bit(memory, area, index, value),
        ResolvedBit::FromWord {
            area,
            word_index,
            bit,
            ..
        } => set_word_bit(memory, area, word_index, bit, value),
    }
}

pub(super) fn read_bit_mapped(
    memory: &PlcMemory,
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<bool, ExceptionCode> {
    read_bit(memory, resolve_bit(map, table, addr)?)
}

pub(super) fn resolve_reg(
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<ResolvedReg, ExceptionCode> {
    map.resolve_reg(table, addr)
        .ok_or(ExceptionCode::IllegalDataAddress)
}

pub(super) fn read_reg(memory: &PlcMemory, target: ResolvedReg) -> Result<u16, ExceptionCode> {
    match target {
        ResolvedReg::Direct { area, index, .. } => get_plc_word(memory, area, index),
        ResolvedReg::FromBits { area, start, .. } => pack_bits(memory, area, start),
    }
}

pub(super) fn write_reg(
    memory: &PlcMemory,
    target: ResolvedReg,
    value: u16,
) -> Result<(), ExceptionCode> {
    match target {
        ResolvedReg::Direct { area, index, .. } => set_plc_word(memory, area, index, value),
        ResolvedReg::FromBits { area, start, .. } => unpack_bits(memory, area, start, value),
    }
}

pub(super) fn read_reg_mapped(
    memory: &PlcMemory,
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<u16, ExceptionCode> {
    read_reg(memory, resolve_reg(map, table, addr)?)
}
