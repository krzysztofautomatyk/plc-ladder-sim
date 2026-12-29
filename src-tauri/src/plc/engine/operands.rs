//! Bits and words as the program reads and writes them.

use super::*;

/// Process-image inputs captured once at the beginning of a scan.
#[derive(Debug, Clone)]
pub(super) struct ScanInputImage {
    pub(super) discrete_inputs: Vec<bool>,
    input_registers: Vec<u16>,
}
impl ScanInputImage {
    pub(super) fn capture(memory: &PlcMemory) -> Self {
        let snapshot = memory.snapshot();
        Self {
            discrete_inputs: snapshot.discrete_inputs,
            input_registers: snapshot.input_registers,
        }
    }

    pub(super) fn discrete(&self, index: u16) -> Result<bool, ScanError> {
        self.discrete_inputs
            .get(index as usize)
            .copied()
            .ok_or_else(|| {
                ScanError::Memory(format!("address out of range in discrete_input: {index}"))
            })
    }

    fn input_reg(&self, index: u16) -> Result<u16, ScanError> {
        self.input_registers
            .get(index as usize)
            .copied()
            .ok_or_else(|| {
                ScanError::Memory(format!("address out of range in input_register: {index}"))
            })
    }
}
impl PlcEngine {
    pub(super) fn read_bit(
        &self,
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        input_image: &ScanInputImage,
    ) -> Result<bool, ScanError> {
        match area {
            MemArea::Discrete => input_image.discrete(index),
            MemArea::InputReg => {
                let v = input_image.input_reg(index)?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::Coil | MemArea::Holding | MemArea::MemoryBit | MemArea::MemoryWord => {
                self.read_bit_live(area, index, bit)
            }
            MemArea::Constant => Err(ScanError::Memory("a constant is not in the memory".into())),
        }
    }

    pub(super) fn read_bit_live(
        &self,
        area: MemArea,
        index: u16,
        bit: Option<u8>,
    ) -> Result<bool, ScanError> {
        match area {
            MemArea::Coil => self
                .memory
                .get_coil(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Discrete => self
                .memory
                .get_discrete(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Holding => {
                let v = self
                    .memory
                    .get_holding(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::InputReg => {
                let v = self
                    .memory
                    .get_input_reg(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::MemoryBit => self
                .memory
                .get_memory_bit(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryWord => {
                let v = self
                    .memory
                    .get_memory_word(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::Constant => Err(ScanError::Memory("a constant is not in the memory".into())),
        }
    }

    pub(super) fn write_bit(
        &self,
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        value: bool,
    ) -> Result<(), ScanError> {
        let word = u16::from(value);
        match (area, bit) {
            (MemArea::Coil, _) => self.memory.set_coil(index, value),
            (MemArea::Discrete, _) => self.memory.set_discrete(index, value),
            (MemArea::MemoryBit, _) => self.memory.set_memory_bit(index, value),
            (MemArea::Holding | MemArea::InputReg | MemArea::MemoryWord, Some(bit)) => {
                self.memory.set_word_bit(area, index, bit, value)
            }
            (MemArea::Holding, None) => self.memory.set_holding(index, word),
            (MemArea::InputReg, None) => self.memory.set_input_reg(index, word),
            (MemArea::MemoryWord, None) => self.memory.set_memory_word(index, word),
            (MemArea::Constant, _) => {
                return Err(ScanError::Memory("a constant is not in the memory".into()))
            }
        }
        .map_err(|e| ScanError::Memory(e.to_string()))
    }

    pub(super) fn read_word(
        &self,
        area: MemArea,
        index: u16,
        input_image: &ScanInputImage,
    ) -> Result<u16, ScanError> {
        match area {
            MemArea::Holding => self
                .memory
                .get_holding(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::InputReg => input_image.input_reg(index),
            MemArea::Coil => {
                let b = self
                    .memory
                    .get_coil(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(if b { 1 } else { 0 })
            }
            MemArea::Discrete => {
                let b = input_image.discrete(index)?;
                Ok(if b { 1 } else { 0 })
            }
            MemArea::MemoryWord => self
                .memory
                .get_memory_word(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryBit => {
                let b = self
                    .memory
                    .get_memory_bit(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(if b { 1 } else { 0 })
            }
            MemArea::Constant => Ok(index),
        }
    }

    pub(super) fn write_word(
        &self,
        area: MemArea,
        index: u16,
        value: u16,
    ) -> Result<(), ScanError> {
        match area {
            MemArea::Holding => self
                .memory
                .set_holding(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::InputReg => self
                .memory
                .set_input_reg(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Coil => self
                .memory
                .set_coil(index, value != 0)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Discrete => self
                .memory
                .set_discrete(index, value != 0)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryWord => self
                .memory
                .set_memory_word(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryBit => self
                .memory
                .set_memory_bit(index, value != 0)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Constant => Err(ScanError::Memory("a constant is not in the memory".into())),
        }
    }
}
