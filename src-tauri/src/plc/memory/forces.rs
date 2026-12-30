//! Values that the user holds against the program.

use super::*;

/// One active force on the process image: a value that overrides reads (and
/// therefore the scan, snapshots and Modbus) until it is released.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForceRecord {
    pub area: MemArea,
    pub index: u16,
    /// Bit 0–15 inside a word area; absent for whole words and bit areas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit: Option<u8>,
    pub value: u16,
}

pub(super) type ForceKey = (MemArea, u16, Option<u8>);

/// Overlay a forced holding word on a timer/counter 512-word bank.
pub(super) fn apply_block_force(
    slot: usize,
    value: u16,
    base: u16,
    values: &mut [u16],
    flags: &mut [bool],
) {
    let base = base as usize;
    if slot < base || slot >= base + 512 {
        return;
    }
    let offset = slot - base;
    let index = offset / 2;
    if offset.is_multiple_of(2) {
        if let Some(v) = values.get_mut(index) {
            *v = value;
        }
    } else if let Some(v) = flags.get_mut(index) {
        *v = value != 0;
    }
}
impl PlcMemory {
    // -------------------------------------------------------------------------
    // Force Mode — values that override the process image until released
    // -------------------------------------------------------------------------

    fn force_limit(area: MemArea) -> (&'static str, usize) {
        match area {
            MemArea::Coil => ("coil", COIL_COUNT),
            MemArea::Discrete => ("discrete_input", DISCRETE_INPUT_COUNT),
            MemArea::Holding => ("holding_register", HOLDING_REGISTER_COUNT),
            MemArea::InputReg => ("input_register", INPUT_REGISTER_COUNT),
            MemArea::MemoryBit => ("memory_bit", MEMORY_BIT_COUNT),
            MemArea::MemoryWord => ("memory_word", MEMORY_WORD_COUNT),
            // No index is inside it, so nothing can force a constant.
            MemArea::Constant => ("constant", 0),
        }
    }

    pub(super) fn forced_value(&self, area: MemArea, index: u16, bit: Option<u8>) -> Option<u16> {
        self.forces.read().get(&(area, index, bit)).copied()
    }

    pub(super) fn forced_word(&self, area: MemArea, index: u16, raw: u16) -> u16 {
        let forces = self.forces.read();
        let mut out = forces.get(&(area, index, None)).copied().unwrap_or(raw);
        for bit in 0..16u8 {
            if let Some(&value) = forces.get(&(area, index, Some(bit))) {
                let mask = 1u16 << bit;
                if value != 0 {
                    out |= mask;
                } else {
                    out &= !mask;
                }
            }
        }
        out
    }

    /// Override one bit, whole word or register. Validates the address and value
    /// before anything changes, so an error leaves the forces untouched.
    pub fn set_force(
        &self,
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        value: u16,
    ) -> Result<(), MemoryError> {
        let (label, limit) = Self::force_limit(area);
        if index as usize >= limit {
            return Err(MemoryError::OutOfRange {
                area: label,
                addr: index,
            });
        }
        let is_bit_area = matches!(area, MemArea::Coil | MemArea::Discrete | MemArea::MemoryBit);
        if is_bit_area {
            if bit.is_some() {
                return Err(MemoryError::InvalidForceBit {
                    area: label,
                    bit: bit.unwrap_or(0),
                });
            }
            if value > 1 {
                return Err(MemoryError::InvalidForceValue { area: label, value });
            }
        } else {
            if let Some(b) = bit {
                if b >= 16 {
                    return Err(MemoryError::InvalidForceBit {
                        area: label,
                        bit: b,
                    });
                }
                if value > 1 {
                    return Err(MemoryError::InvalidForceValue { area: label, value });
                }
            }
        }
        self.forces.write().insert((area, index, bit), value);
        self.has_forces.store(true, Ordering::Release);
        Ok(())
    }

    /// Releases one force; `true` when it was active.
    pub fn release_force(&self, area: MemArea, index: u16, bit: Option<u8>) -> bool {
        let mut forces = self.forces.write();
        let removed = forces.remove(&(area, index, bit)).is_some();
        if forces.is_empty() {
            self.has_forces.store(false, Ordering::Release);
        }
        removed
    }

    /// Releases the forces of all outputs Q and gives them back.
    pub fn release_coil_forces(&self) -> Vec<ForceRecord> {
        let mut forces = self.forces.write();
        let mut released = Vec::new();
        forces.retain(|&(area, index, bit), &mut value| {
            let keep = area != MemArea::Coil;
            if !keep {
                released.push(ForceRecord {
                    area,
                    index,
                    bit,
                    value,
                });
            }
            keep
        });
        if forces.is_empty() {
            self.has_forces.store(false, Ordering::Release);
        }
        released
    }

    pub fn release_all_forces(&self) -> usize {
        let mut forces = self.forces.write();
        let removed = forces.len();
        forces.clear();
        self.has_forces.store(false, Ordering::Release);
        removed
    }

    pub fn forces(&self) -> Vec<ForceRecord> {
        self.forces
            .read()
            .iter()
            .map(|(&(area, index, bit), &value)| ForceRecord {
                area,
                index,
                bit,
                value,
            })
            .collect()
    }
}
