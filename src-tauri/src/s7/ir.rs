//! What the blocks of all languages are translated to, and what the CPU runs.

use super::scl::Op;
use super::seq::Sequencer;
use super::stl::Stl;
use super::types::{Elem, TyId, Types};
use super::value::V;
use serde::Serialize;
use std::collections::HashMap;

pub const INPUTS: u32 = 0;
pub const OUTPUTS: u32 = 1;
pub const MARKERS: u32 = 2;
/// Temporary variables of the blocks that run.
pub const LOCALS: u32 = 3;
/// The first data block.
pub const BLOCKS: u32 = 4;

#[derive(Debug, Clone)]
pub enum Base {
    Area(u32),
    Local,
    Inst,
    /// Behind a parameter that is handed over as a pointer.
    Ref(u32),
    /// A data block whose number the program works out.
    Number(Box<E>),
    /// The data block that `OPN` has opened, or with `true` the one of `OPNDI`.
    Opened(bool),
    /// STL with a pointer that is worked out while it runs.
    Far(Box<Far>),
}

/// `DBW[#pointer]`, `LW[AR1, P#2.0]` or, with the area in the register, `W[AR1, P#0.0]`.
#[derive(Debug, Clone)]
pub struct Far {
    /// `L`, `M`, `I`, `Q`, `D` for a data block, `N` for the other one, ` ` for the area of the pointer.
    pub area: char,
    /// The first or second address register, or a value of the program.
    pub from: Result<bool, E>,
    /// Where temporary variables begin in the frame.
    pub temps: u32,
}

#[derive(Debug, Clone)]
pub struct Idx {
    pub e: E,
    pub low: i64,
    pub high: i64,
    pub stride: u32,
    /// The bounds come with the operand: `Array[*]`.
    pub open: bool,
}

#[derive(Debug, Clone)]
pub struct Place {
    pub base: Base,
    pub bit: u32,
    pub idx: Vec<Idx>,
}

/// Instructions that work out a value. Those with pointers write through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum F {
    Abs,
    Min,
    Max,
    Limit,
    Sqr,
    Sqrt,
    Ln,
    Exp,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Frac,
    Shl,
    Shr,
    Rol,
    Ror,
    Swap,
    Encode,
    Decode,
    BitCount,
    Round,
    Trunc,
    Ceil,
    Floor,
    Norm,
    Scale,
    Sel,
    Mux,
    Len,
    Concat,
    Left,
    Right,
    Mid,
    Delete,
    Insert,
    Replace,
    Find,
    /// A number as text, with a sign also in front of a positive one.
    ToText,
    ToTextPlain,
    FromText,
    TextOfChar,
    CharOfText,
    /// Source, index, character: `STRING[i]`.
    ReadDtl,
    WriteDtl,
    BlockMove,
    BlockFill,
    CellsMove,
    CellsFill,
    VariantMove,
    Serialize,
    Deserialize,
    CharsToText,
    TextToChars,
    Peek,
    Poke,
    /// Time of day of the CPU: of the system, or of the place where it stands.
    Clock,
    LocalClock,
    SetClock,
    Ticks,
    Runtime,
    RuntimeInfo,
    CountOf,
    Rise,
    Fall,
    /// The instruction of an instance.
    System,
    /// `Q` or `ET` of a timer, brought up to date first: instance, member.
    TimerPart,
    S5,
    S5Done,
    S5Rest,
    /// Number, up, down, set, start value, reset.
    Counter,
    CounterValue,
    ResetTimer,
    /// `DPRD_DAT` and `DPWR_DAT`: number of the module, record.
    ReadModule,
    WriteModule,
    PresetTimer,
    Combine,
    /// Whether it is a number at all.
    Valid,
}

/// A variable whose place in its area is known before the program runs: most of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    Area(u32, u32),
    Local(u32),
    Inst(u32),
}

impl Spot {
    pub fn of(place: &Place) -> Option<Spot> {
        match place.base {
            _ if !place.idx.is_empty() => None,
            Base::Area(area) => Some(Spot::Area(area, place.bit)),
            Base::Local => Some(Spot::Local(place.bit)),
            Base::Inst => Some(Spot::Inst(place.bit)),
            _ => None,
        }
    }

    pub fn place(self) -> Place {
        let (base, bit) = match self {
            Spot::Area(area, bit) => (Base::Area(area), bit),
            Spot::Local(bit) => (Base::Local, bit),
            Spot::Inst(bit) => (Base::Inst, bit),
        };
        Place {
            base,
            bit,
            idx: vec![],
        }
    }
}

/// Registers from here on are only written while somebody watches the block.
pub const SHOWN: u32 = 1 << 31;

/// A register that lies in the frame of the block: with this bit, and [`WIDE`] if it has
/// 32 bits and not one, the number is its place there.
pub const SLOT: u32 = 1 << 30;
pub const WIDE: u32 = 1 << 29;

#[derive(Debug, Clone)]
pub enum E {
    Const(V),
    At(Spot, Elem),
    Load(Box<Place>, Elem),
    Text(Box<Place>, u32, bool),
    Addr(Box<Place>, TyId),
    Reg(u32),
    /// Works it out and remembers it for the one who watches.
    Keep(u32, Box<E>),
    Not(Box<E>),
    /// The bits of a pattern the other way round.
    Inv(Elem, Box<E>),
    All(Vec<E>),
    Any(Vec<E>),
    Odd(Vec<E>),
    Bin(Op, Elem, Box<E>, Box<E>),
    /// Texts and structures compared as a whole.
    Same(bool, Box<E>, Box<E>),
    Cast(Elem, Elem, Box<E>),
    Fun(F, Elem, Vec<E>),
    /// No instruction has reported an error since [`S::Fresh`].
    Good,
    Call(Box<Call>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Local(u32),
    Inst(u32),
}

#[derive(Debug, Clone)]
pub enum In {
    El(Slot, Elem, E),
    Text(Slot, u32, bool, E),
    /// As many bits from the place that the pointer names.
    Bits(Slot, u32, E),
    Ref(u32, E),
}

#[derive(Debug, Clone)]
pub struct Out {
    pub from: Slot,
    pub elem: Elem,
    /// Runs with the value of the parameter in the register.
    pub reg: u32,
    pub then: Vec<S>,
}

#[derive(Debug, Clone)]
pub struct Call {
    pub code: u32,
    /// Its number in the block that calls.
    pub site: u32,
    pub net: u32,
    pub inst: Option<Place>,
    pub ins: Vec<In>,
    pub outs: Vec<Out>,
    pub ret: Option<(u32, Elem)>,
}

#[derive(Debug, Clone)]
pub struct For {
    pub var: Place,
    pub elem: Elem,
    pub from: E,
    pub to: E,
    pub by: E,
    pub body: Vec<S>,
}

/// From and to of the values of one case.
pub type Ranges = Vec<(i64, i64)>;

#[derive(Debug, Clone)]
pub enum S {
    /// The line that runs, for messages.
    Line(u32, u32),
    Put(Spot, Elem, E),
    Set(Box<Place>, Elem, E),
    SetText(Box<Place>, u32, bool, E),
    Copy(Box<Place>, u32, E),
    Reg(u32, E),
    Eval(E),
    Fresh,
    If(Vec<(E, Vec<S>)>, Vec<S>),
    Case(E, Vec<(Ranges, Vec<S>)>, Vec<S>),
    For(Box<For>),
    While(E, Vec<S>),
    Repeat(Vec<S>, E),
    Exit,
    Continue,
    Return,
    /// To a statement at the top of the block.
    Jump(E, u32),
    Eno(E),
    Sequence(Box<Sequencer>),
    Stl(Box<Stl>),
}

/// Where a remembered value belongs to.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Probe {
    /// Counted from 1.
    pub net: u32,
    /// Box and pin in LAD and FBD; 0 in a text.
    pub part: u32,
    pub pin: String,
    /// Line, counted from 1, and column in a text.
    pub line: u32,
    pub col: u32,
    /// The condition in a sequence: `T3` or `S2C`.
    pub of: String,
    /// The type tells the window how many bits a number has.
    #[serde(rename = "type", serialize_with = "type_name")]
    pub elem: Option<Elem>,
}

fn type_name<S: serde::Serializer>(elem: &Option<Elem>, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(elem.map_or("", |e| e.name()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Slot(Slot),
    Ref(u32),
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub section: String,
    pub ty: TyId,
    pub how: How,
}

/// Start information of an organization block with standard access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    First,
    Cycle,
    Number,
    Moment,
}

#[derive(Debug, Clone, Default)]
pub struct Code {
    pub name: String,
    /// Of the import; 0 for one that the simulator has made up.
    pub item: usize,
    pub class: String,
    pub number: u32,
    pub starts: Vec<(Start, u32, Elem)>,
    pub body: Vec<S>,
    /// The same without what is only shown; this one runs while nobody looks.
    pub fast: super::fast::Fast,
    /// Bits of the frame, with room for the registers.
    pub frame: u32,
    pub params: Vec<Param>,
    /// The type of the instance.
    pub inst: TyId,
    /// Bits of the parameters and temporary variables.
    pub local: u32,
    pub refs: u32,
    pub regs: u32,
    /// Types of the registers; one with a text has none.
    pub kinds: Vec<Option<Elem>>,
    /// Some of them are texts, which have no place in the frame.
    pub texts: bool,
    /// Registers from [`SHOWN`] on.
    pub shown: u32,
    pub probes: Vec<(u32, Probe)>,
    pub calls: u32,
    pub stl: bool,
    /// Nobody handed out its code.
    pub empty: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Block {
    pub name: String,
    pub number: u32,
    pub ty: TyId,
    pub bytes: Vec<u8>,
    /// Members that a warm restart keeps: bit and length.
    pub retain: Vec<(u32, u32)>,
}

/// Something that the simulator does differently from the CPU, or cannot do.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Note {
    /// `code`, `instruction`, `stub`, `name`, `type`, `text` or `structure`.
    pub kind: String,
    pub text: String,
    pub item: usize,
    pub network: u32,
}

/// Bytes that a module has in the process image: begin and length.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    pub inputs: (u32, u32),
    pub outputs: (u32, u32),
}

/// The number of the first module.
pub const FIRST_MODULE: i64 = 257;

#[derive(Debug, Clone)]
pub struct Cyclic {
    pub code: u32,
    pub period_ms: i64,
    /// How much later than the period its calls come.
    pub offset_ms: i64,
}

pub struct Program {
    pub cpu: String,
    pub types: Types,
    pub codes: Vec<Code>,
    pub blocks: Vec<Block>,
    /// Blocks by their name in small letters, and by their number.
    pub db_names: HashMap<String, u32>,
    pub db_numbers: HashMap<u32, u32>,
    pub code_names: HashMap<String, u32>,
    pub tags: HashMap<String, super::build::Tag>,
    pub startup: Vec<u32>,
    pub main: Vec<u32>,
    pub cyclic: Vec<Cyclic>,
    /// Modules by the numbers that the simulator gives them.
    pub modules: Vec<Module>,
    /// The organization block for errors of the program; without one they stop the CPU.
    pub error_ob: Option<u32>,
    /// OB 80, for a scan that takes too long; without it the CPU stops.
    pub time_ob: Option<u32>,
    /// An S7-1200: an error of the program is only recorded, and it goes on.
    pub small: bool,
    pub clock_byte: Option<u32>,
    pub system_byte: Option<u32>,
    pub notes: Vec<Note>,
}
