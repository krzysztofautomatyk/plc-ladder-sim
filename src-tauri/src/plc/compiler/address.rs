//! Areas of the memory and addresses in them.

use super::*;

/// Memory area addressing (IEC-like).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemArea {
    Coil,
    Discrete,
    Holding,
    InputReg,
    /// Internal marker bit (M) — ladder; Modbus only via explicit matrix rule.
    MemoryBit,
    /// Internal memory register (MR) — ladder; Modbus only via explicit matrix rule.
    MemoryWord,
    /// Not memory: the index is the value itself, an operand of MOVE, math or compare.
    Constant,
}

/// Address reference used by contacts, coils, and function blocks.
/// Optional `bit` (0–15) selects a bit inside a word (e.g. R1.3 → holding 1 bit 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub area: MemArea,
    pub index: u16,
    /// Bit number within a word register (Modbus/holding style). None = whole word or discrete coil bit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit: Option<u8>,
    /// Upper word of a 32-bit constant, whose lower word is `index`; see `NumType`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<u16>,
}
impl Address {
    pub fn coil(index: u16) -> Self {
        Self {
            area: MemArea::Coil,
            index,
            bit: None,
            high: None,
        }
    }

    pub fn discrete(index: u16) -> Self {
        Self {
            area: MemArea::Discrete,
            index,
            bit: None,
            high: None,
        }
    }

    pub fn holding(index: u16) -> Self {
        Self {
            area: MemArea::Holding,
            index,
            bit: None,
            high: None,
        }
    }
}
