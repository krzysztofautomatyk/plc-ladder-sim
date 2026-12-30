//! The instructions that the engine runs.

use super::*;

/// Bytecode instruction executed by the scan engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instruction {
    LoadNo {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
    },
    LoadNc {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
    },
    /// Positive edge (0→1), one-shot; key = element_id for edge memory
    LoadRising {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        element_id: String,
    },
    /// Negative edge (1→0), one-shot
    LoadFalling {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        element_id: String,
    },
    StoreCoil {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
    },
    StoreCoilNegated {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
    },
    /// SET (S) — write 1 when power true; leave unchanged when false
    StoreSet {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
    },
    /// RESET (R) — write 0 when power true; leave unchanged when false
    StoreReset {
        area: MemArea,
        index: u16,
        bit: Option<u8>,
    },
    Ton {
        preset_ms: u32,
        timer_index: u16,
        done: Option<BitRef>,
        element_id: String,
    },
    Tof {
        preset_ms: u32,
        timer_index: u16,
        done: Option<BitRef>,
        element_id: String,
    },
    Rto {
        preset_ms: u32,
        timer_index: u16,
        done: Option<BitRef>,
        reset: Option<BitRef>,
        element_id: String,
    },
    Ctu {
        preset: u16,
        counter_index: u16,
        done: Option<BitRef>,
        reset: Option<BitRef>,
        element_id: String,
    },
    Ctd {
        preset: u16,
        counter_index: u16,
        done: Option<BitRef>,
        load: Option<BitRef>,
        element_id: String,
    },
    Math {
        op: MathOp,
        a: (MemArea, u16),
        b: (MemArea, u16),
        dest: (MemArea, u16),
        element_id: String,
    },
    Move {
        source: (MemArea, u16),
        dest: (MemArea, u16),
        element_id: String,
    },
    Compare {
        op: CmpOp,
        a: (MemArea, u16),
        b: (MemArea, u16),
        element_id: String,
    },
    /// Start OR evaluation (push context)
    OrBegin,
    /// Finish current OR branch, start next
    OrAlt,
    /// Finish OR network: power = any branch true
    OrEnd,
    EndRung {
        rung_id: String,
    },
    Nop,
    // Bytecode files and the program hash count the variants, so new ones only
    // go at the end.
    Tp {
        preset_ms: u32,
        timer_index: u16,
        done: Option<BitRef>,
        element_id: String,
    },
    Ctud {
        preset: u16,
        counter_index: u16,
        down: Option<BitRef>,
        reset: Option<BitRef>,
        load: Option<BitRef>,
        done: Option<BitRef>,
        zero: Option<BitRef>,
        element_id: String,
    },
    /// Math on numbers other than words, which keep `Math`.
    MathTyped {
        op: MathOp,
        data_type: NumType,
        a: ValueRef,
        b: ValueRef,
        dest: (MemArea, u16),
        element_id: String,
    },
    CompareTyped {
        op: CmpOp,
        data_type: NumType,
        a: ValueRef,
        b: ValueRef,
        element_id: String,
    },
    /// MOVE of a number of two words, and CONV.
    Convert {
        from: NumType,
        to: NumType,
        source: ValueRef,
        dest: (MemArea, u16),
        element_id: String,
    },
    EdgePower {
        op: EdgeOp,
        element_id: String,
    },
    Bistable {
        op: BistableOp,
        target: BitRef,
        other: BitRef,
        element_id: String,
    },
    Function {
        op: FnOp,
        data_type: NumType,
        a: Choice,
        b: ValueRef,
        c: ValueRef,
        d: Option<ValueRef>,
        dest: (MemArea, u16),
        element_id: String,
    },
}

/// The first operand of a box with three inputs: a number, or the bit G of SEL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    Number(ValueRef),
    Bit(MemArea, u16, Option<u8>),
}

/// Operand of a box that has a number type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueRef {
    /// A register, or the first of two.
    At(MemArea, u16),
    /// The bits of a constant, as `NumType::constant_bits` gives them.
    Constant(u32),
}

/// Compiled, versioned program with integrity hash.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledProgram {
    pub name: String,
    pub version: String,
    pub hash: String,
    pub instructions: Vec<Instruction>,
    pub debug_map: BTreeMap<String, usize>,
    pub source: LadderProgram,
}
