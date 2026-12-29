//! =============================================================================
//! Modbus Translation Matrix — enterprise mapping engine.
//!
//! Bidirectional translator between PLC process image and Modbus tables:
//!   Direct (1:1 bit/word), BitToRegister (16 bits → 1 reg), RegisterToBit
//!   (1 reg → 16 coils/DI), with per-rule write protection and a global
//!   Strict / SilentDrop deny mode.
//!
//! Internal areas (MemoryBit / MemoryWord) are only reachable via an *enabled*
//! mapping rule — never via identity fallback.
//! =============================================================================

mod defaults;
mod rules;

use defaults::*;
pub use rules::*;

use super::compiler::MemArea;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

/// Modbus table (function-code area).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModbusTable {
    /// FC01 / 05 / 15 — coils
    Coil,
    /// FC02 — discrete inputs
    Discrete,
    /// FC03 / 06 / 16 — holding registers
    Holding,
    /// FC04 — input registers
    InputReg,
}

/// How a rule maps PLC memory to a Modbus table entry/range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MappingType {
    /// Bit↔bit or word↔word (one Modbus address ↔ one PLC address).
    #[default]
    Direct,
    /// 16 consecutive PLC bits → one 16-bit Modbus register (and reverse on write).
    BitToRegister,
    /// One 16-bit PLC register → 16 consecutive Modbus coils / discrete inputs.
    RegisterToBit,
}

/// Behaviour when a write is denied (per-rule protect or global write off for
/// protected-path handling). Global write-disabled still uses ServerDeviceFailure
/// at the slave layer; per-rule protect uses this mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WriteProtectMode {
    /// Return Modbus exception `IllegalDataAddress` (0x02).
    #[default]
    Strict,
    /// Acknowledge the write but leave PLC memory unchanged.
    SilentDrop,
}

/// One export / translation rule in the matrix.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModbusMapEntry {
    pub id: String,
    pub enabled: bool,
    #[serde(default)]
    pub mapping_type: MappingType,
    /// Optional link to PLC tag name
    #[serde(default)]
    pub symbol_name: String,
    pub plc_area: MemArea,
    /// PLC start index (bit or word depending on mapping type).
    #[serde(alias = "plc_index")]
    pub plc_start: u16,
    /// Bit offset inside a PLC word (RegisterToBit / packing). 0–15.
    #[serde(default)]
    pub plc_bit_offset: u8,
    pub modbus_table: ModbusTable,
    /// First Modbus address covered by this rule.
    #[serde(alias = "modbus_address")]
    pub modbus_start: u16,
    /// Span on the Modbus side (Direct: 1; BitToRegister: 1 reg; RegisterToBit: 16).
    #[serde(default = "default_length")]
    pub length: u16,
    /// When true, Modbus writes targeting this rule are denied (see WriteProtectMode).
    #[serde(default)]
    pub is_write_protected: bool,
    #[serde(default)]
    pub comment: String,
}

fn default_length() -> u16 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModbusMapSnapshot {
    pub entries: Vec<ModbusMapEntry>,
    /// When true, unmapped addresses fall back to identity (addr → same PLC index)
    /// for the canonical process-image areas only (never M/MR).
    #[serde(default = "default_true")]
    pub identity_fallback: bool,
    #[serde(default)]
    pub write_protect_mode: WriteProtectMode,
}

fn default_true() -> bool {
    true
}

// ─── Hot-path resolution ─────────────────────────────────────────────────────

/// Resolved Modbus coil/DI address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedBit {
    /// Direct bit in a bit-area (Coil / Discrete / MemoryBit).
    Direct {
        area: MemArea,
        index: u16,
        write_protected: bool,
    },
    /// One bit extracted from a PLC word (RegisterToBit).
    FromWord {
        area: MemArea,
        word_index: u16,
        bit: u8,
        write_protected: bool,
    },
}
impl ResolvedBit {
    pub fn write_protected(self) -> bool {
        match self {
            Self::Direct {
                write_protected, ..
            }
            | Self::FromWord {
                write_protected, ..
            } => write_protected,
        }
    }
}

/// Resolved Modbus holding/input register address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedReg {
    /// Direct word in a word-area (Holding / InputReg / MemoryWord).
    Direct {
        area: MemArea,
        index: u16,
        write_protected: bool,
    },
    /// Word assembled from 16 consecutive PLC bits (BitToRegister).
    FromBits {
        area: MemArea,
        start: u16,
        write_protected: bool,
    },
}
impl ResolvedReg {
    pub fn write_protected(self) -> bool {
        match self {
            Self::Direct {
                write_protected, ..
            }
            | Self::FromBits {
                write_protected, ..
            } => write_protected,
        }
    }
}

/// One map as a whole: the rules and what was compiled from them.
struct Rules {
    entries: Vec<ModbusMapEntry>,
    identity_fallback: bool,
    write_protect_mode: WriteProtectMode,
    bit_index: HashMap<(ModbusTable, u16), ResolvedBit>,
    reg_index: HashMap<(ModbusTable, u16), ResolvedReg>,
}

/// Runtime map with O(1) lookup after compile. The rules are exchanged as a
/// whole, so nobody meets the mode of one map with the addresses of another.
pub struct ModbusMap {
    rules: RwLock<Arc<Rules>>,
}
impl ModbusMap {
    pub fn new() -> Arc<Self> {
        let entries = default_map();
        let (bit_index, reg_index) = compile_indices(&entries).expect("default map is valid");
        Arc::new(Self::with(Rules {
            entries,
            identity_fallback: true,
            write_protect_mode: WriteProtectMode::Strict,
            bit_index,
            reg_index,
        }))
    }

    fn with(rules: Rules) -> Self {
        Self {
            rules: RwLock::new(Arc::new(rules)),
        }
    }

    fn rules(&self) -> Arc<Rules> {
        Arc::clone(&self.rules.read())
    }

    /// The map as it is now. A request answers from one, so that a change of the
    /// rules cannot fall between two of its addresses.
    pub fn frozen(&self) -> Self {
        Self {
            rules: RwLock::new(self.rules()),
        }
    }

    pub fn snapshot(&self) -> ModbusMapSnapshot {
        let rules = self.rules();
        ModbusMapSnapshot {
            entries: rules.entries.clone(),
            identity_fallback: rules.identity_fallback,
            write_protect_mode: rules.write_protect_mode,
        }
    }

    pub fn write_protect_mode(&self) -> WriteProtectMode {
        self.rules.read().write_protect_mode
    }

    /// Validate and install a new snapshot. On error the previous map is kept.
    pub fn set_all(&self, snap: ModbusMapSnapshot) -> Result<(), String> {
        validate_snapshot(&snap)?;
        let (bit_index, reg_index) = compile_indices(&snap.entries)?;
        *self.rules.write() = Arc::new(Rules {
            entries: snap.entries,
            identity_fallback: snap.identity_fallback,
            write_protect_mode: snap.write_protect_mode,
            bit_index,
            reg_index,
        });
        Ok(())
    }

    /// Resolve a Modbus coil / discrete address.
    pub fn resolve_bit(&self, table: ModbusTable, modbus_addr: u16) -> Option<ResolvedBit> {
        let rules = self.rules.read();
        if let Some(r) = rules.bit_index.get(&(table, modbus_addr)).copied() {
            return Some(r);
        }
        if rules.identity_fallback {
            let area = match table {
                ModbusTable::Coil => MemArea::Coil,
                ModbusTable::Discrete => MemArea::Discrete,
                ModbusTable::Holding | ModbusTable::InputReg => return None,
            };
            return Some(ResolvedBit::Direct {
                area,
                index: modbus_addr,
                write_protected: false,
            });
        }
        None
    }

    /// Resolve a Modbus holding / input register address.
    pub fn resolve_reg(&self, table: ModbusTable, modbus_addr: u16) -> Option<ResolvedReg> {
        let rules = self.rules.read();
        if let Some(r) = rules.reg_index.get(&(table, modbus_addr)).copied() {
            return Some(r);
        }
        if rules.identity_fallback {
            let area = match table {
                ModbusTable::Holding => MemArea::Holding,
                ModbusTable::InputReg => MemArea::InputReg,
                ModbusTable::Coil | ModbusTable::Discrete => return None,
            };
            return Some(ResolvedReg::Direct {
                area,
                index: modbus_addr,
                write_protected: false,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests;
