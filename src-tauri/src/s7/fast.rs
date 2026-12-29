//! The code that runs most of the time: a flat list of small steps with one bit at hand,
//! much like the machine code of a CPU of Siemens. Everything rare stays a statement and
//! is run as one, so both ways do the same.

mod maker;
mod run;

pub use maker::*;

use super::exec::{Cpu, Flow, Frame, Halt, Way, DEPTH};
use super::ir::*;
use super::mem::{Mem, STACK};
use super::scl::Op as Sign;
use super::types::{Elem, TyId};
use super::value::{self, Ptr, V};

/// Where a place counts from: the begin of the memory, of the frame, of the instance, or
/// what a parameter points to.
const ALL: u16 = 0;

const FRAME: u16 = 1;

const INSTANCE: u16 = 2;

const REFS: u16 = 3;

/// Bases that a block has at hand; places behind more parameters go the long way.
const BASES: usize = 32;

/// Added to any distance it is still behind the end of the memory.
const NOWHERE: u32 = 0xF000_0000;

const FAR: u32 = 1 << 27;

/// Five bits for the base and 27 for the distance from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct At(u32);
impl At {
    fn new(base: u16, off: u32) -> Option<Self> {
        (off < FAR && (base as usize) < BASES).then_some(Self(u32::from(base) << 27 | off))
    }

    fn base(self) -> u16 {
        (self.0 >> 27) as u16
    }

    fn off(self) -> u32 {
        self.0 & (FAR - 1)
    }

    /// Further on from the same base.
    fn on(self, bits: u32) -> Option<Self> {
        Self::new(self.base(), self.off().checked_add(bits)?)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Op {
    Load(At),
    LoadNot(At),
    And(At),
    AndNot(At),
    Or(At),
    OrNot(At),
    Xor(At),
    Store(At),
    On(At),
    Off(At),
    Not,
    Is(bool),
    /// Lays the bit aside, and takes it back into an operation.
    Push,
    PopAnd,
    PopOr,
    PopXor,
    Rise(At),
    Fall(At),
    /// To another step: always, or while the bit is there or not.
    Go(u32),
    GoIf(u32),
    GoIfNot(u32),
    /// Hands a bit on, which is at hand afterwards.
    MoveBit(At, At),
    Move8(At, At),
    Move16(At, At),
    Move32(At, At),
    Move64(At, At),
    /// Up to four bytes, as they lie in memory.
    Put8(At, u8),
    Put16(At, u16),
    Put32(At, u32),
    /// Compares two whole numbers, or one with a number of the program.
    Compare(Sign, Whole, At, At),
    CompareTo(Sign, Whole, At, i32),
    Fresh,
    Good,
    /// Works a condition or runs a statement out of the lists beside the code.
    Test(u32),
    Do(u32),
    Enter(u32),
    Call(u32),
    End,
}

/// Whole numbers whose order is that of `i64`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Whole {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
}
impl Whole {
    fn of(e: Elem) -> Option<Self> {
        Some(match (e.bits(), e.signed()) {
            _ if e.float() || matches!(e, Elem::Bool | Elem::S5Time) => return None,
            (8, true) => Self::I8,
            (8, false) => Self::U8,
            (16, true) => Self::I16,
            (16, false) => Self::U16,
            (32, true) => Self::I32,
            (32, false) => Self::U32,
            _ => return None,
        })
    }
}

/// Where a parameter that is handed over by reference points to.
#[derive(Debug, Clone)]
enum Goal {
    Area(Ptr),
    Frame(u32, TyId),
    Instance(u32, TyId),
    /// A parameter of the block itself, or a part of what it points to.
    Ref(u32, u32, TyId),
    Value(E),
}

#[derive(Debug, Clone)]
pub struct Target {
    code: u32,
    net: u32,
    site: u32,
    inst: Option<(At, Goal)>,
    refs: Vec<(u32, Goal)>,
}

#[derive(Debug, Clone, Default)]
pub struct Fast {
    pub ops: Vec<Op>,
    /// Network and line of every step, for messages.
    lines: Vec<(u32, u32)>,
    tests: Vec<E>,
    does: Vec<S>,
    targets: Vec<Target>,
    /// How many bits behind each parameter the steps touch. A call whose operand is
    /// missing or shorter goes the long way, which reports every error in its place.
    pub reach: Vec<u32>,
}

struct Maker<'p> {
    program: &'p Program,
    mem: &'p Mem,
    /// Bits of the frame; behind it begins the one of a block that is called.
    frame: u32,
    out: Fast,
    line: (u32, u32),
    /// How many bits lie aside.
    depth: u32,
    /// Steps before this one do not count as run: a jump can end here.
    barrier: usize,
    reach: std::cell::RefCell<Vec<u32>>,
}
