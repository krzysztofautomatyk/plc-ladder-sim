//! STL: two accumulators, the result of logic operation and jumps.

mod lower;
mod run;
mod steps;

use super::build::address;
use super::exec::{Count, Cpu, Halt};
use super::graph::path_of;
use super::ir::{Base, Far, Place, Program, E, F, S};
use super::lower::{Low, Named, Res, Target, A, T, X};
use super::scl::{Ex, Op, Parser};
use super::types::Elem;
use super::value::{literal, Kind, V};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Num {
    I,
    D,
    R,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    Always,
    On,
    Off,
    /// With the result into the status word.
    OnSaved,
    OffSaved,
    Saved,
    NotSaved,
    Zero,
    NotZero,
    Plus,
    Minus,
    PlusZero,
    MinusZero,
    Over,
    Stored,
    Unordered,
    Loop,
}

#[derive(Debug, Clone)]
pub enum Step {
    Bit(Op, bool, E),
    Open(Op, bool),
    Close,
    /// `O` alone: what stands before it is one side.
    Or,
    /// Runs with the result in the register.
    Rlo(u32, Vec<S>),
    Edge(bool, E),
    Not,
    Set(bool),
    Save,
    /// With the bits of the value, so many of them.
    Load(E, Elem),
    /// Runs with the first accumulator in the register.
    Transfer(u32, Vec<S>),
    Math(Op, Num),
    /// A constant, and whether it goes to the whole accumulator.
    Plus(i64, bool),
    Compare(Op, Num),
    Word(Op, bool, Option<E>),
    Shift(F, Elem, Option<u32>),
    Convert(&'static str),
    Swap,
    Push,
    Pop,
    Count(i64),
    Jump(When, usize),
    /// Ends the block; the condition is the result of logic operation.
    End(bool),
    Run(Vec<S>),
    Counter(u32, Count),
    /// Timer, kind and time in the accumulator.
    Timer(u32, i64),
    Line(u32),
    /// `OPN` with the number of a data block.
    Block(bool, E),
    /// Length or number of an opened data block into the accumulator.
    BlockFacts(bool, bool),
    /// The address of a variable as a pointer into the accumulator.
    Address(E, u32),
    /// Accumulator into an address register, and back.
    ToAr(bool),
    FromAr(bool),
    SwapAr,
    AddAr(bool, Option<u32>),
    /// Both accumulators aside and back, around an instruction that leaves them alone.
    Push2,
    Pop2,
    Many(Vec<Step>),
    /// A jump into a list; so many jumps follow.
    List(usize),
}

#[derive(Debug, Clone, Default)]
pub struct Stl {
    pub net: u32,
    pub steps: Vec<Step>,
}

/// The registers of the CPU that STL works with.
#[derive(Debug, Clone, Default)]
pub struct State {
    a1: u32,
    a2: u32,
    rlo: bool,
    /// The next bit is the first one.
    open: bool,
    before: bool,
    saved: bool,
    over: bool,
    /// It stays until somebody asks for it.
    stored: bool,
    /// -1, 0 or 1; 2 where there is no order.
    order: i8,
    nest: Vec<(bool, bool, bool, Op, bool)>,
    /// Area and number of the opened data blocks.
    blocks: [Option<(u32, u32)>; 2],
    ar: [u32; 2],
    aside: (u32, u32),
}
impl State {
    pub fn opened(&self, second: bool) -> Option<u32> {
        self.blocks
            .get(usize::from(second))
            .copied()
            .flatten()
            .map(|(area, _)| area)
    }

    pub fn address(&self, second: bool) -> u32 {
        self.ar
            .get(usize::from(second))
            .copied()
            .unwrap_or_default()
    }

    /// The result, together with what stands before an `O` alone.
    fn take(&mut self) -> bool {
        self.rlo |= self.before;
        self.before = false;
        self.rlo
    }

    fn join(&mut self, op: Op, bit: bool) {
        if op != Op::And {
            self.take();
        }
        self.rlo = match op {
            _ if self.open => bit,
            Op::And => self.rlo & bit,
            Op::Or => self.rlo | bit,
            _ => self.rlo ^ bit,
        };
        self.open = false;
    }

    fn value(&self, n: u32, num: Num) -> V {
        match num {
            Num::I => V::I(i64::from(n as u16 as i16)),
            Num::D => V::I(i64::from(n as i32)),
            Num::R => V::F(f64::from(f32::from_bits(n))),
        }
    }

    fn judge(&mut self, v: &V, over: bool) {
        self.over = over;
        self.order = match v {
            V::F(f) if f.is_nan() => 2,
            v => v.float().partial_cmp(&0.0).map_or(2, |o| o as i8),
        };
    }

    fn jumps(&mut self, when: When) -> bool {
        match when {
            When::Always => true,
            When::On | When::OnSaved | When::Off | When::OffSaved => {
                let rlo = self.take();
                if matches!(when, When::OnSaved | When::OffSaved) {
                    self.saved = rlo;
                }
                let yes = rlo == matches!(when, When::On | When::OnSaved);
                (self.rlo, self.open) = (true, true);
                yes
            }
            When::Saved => self.saved,
            When::NotSaved => !self.saved,
            When::Zero => self.order == 0,
            When::NotZero => matches!(self.order, 1 | -1),
            When::Plus => self.order == 1,
            When::Minus => self.order == -1,
            When::PlusZero => matches!(self.order, 0 | 1),
            When::MinusZero => matches!(self.order, 0 | -1),
            When::Over => self.over,
            When::Stored => std::mem::take(&mut self.stored),
            When::Unordered => self.order == 2,
            When::Loop => {
                let n = (self.a1 as u16).wrapping_sub(1);
                self.a1 = self.a1 & 0xFFFF_0000 | u32::from(n);
                n != 0
            }
        }
    }
}

fn number(op: Op, num: Num, a: &V, b: &V) -> (V, bool) {
    if num == Num::R {
        let (x, y) = (a.float() as f32, b.float() as f32);
        let out = match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            _ => x / y,
        };
        return (V::F(f64::from(out)), !out.is_finite());
    }
    let (x, y) = (a.int(), b.int());
    let out = match op {
        Op::Add => Some(x + y),
        Op::Sub => Some(x - y),
        Op::Mul => x.checked_mul(y),
        Op::Div => x.checked_div(y),
        _ => x.checked_rem(y),
    };
    let Some(n) = out else { return (V::I(0), true) };
    // A product of two whole numbers has 32 bits.
    let whole = i64::from(n as i32);
    let over = if num == Num::I {
        i16::try_from(n).is_err()
    } else {
        whole != n
    };
    (V::I(whole), over)
}

/// A line without its comment. Two strokes inside quotes begin none.
fn code(line: &str) -> &str {
    let mut end = line.len();
    let mut quoted = None;
    let bytes = line.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        match (quoted, b) {
            (None, b'"' | b'\'') => quoted = Some(*b),
            (Some(q), b) if q == *b => quoted = None,
            (None, b'/') if bytes.get(i + 1) == Some(&b'/') => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    line.get(..end).unwrap_or_default().trim()
}

/// A line without its label and comment: instruction and operand.
fn split(line: &str) -> (Option<&str>, &str, &str) {
    let line = code(line);
    let label = line.split_once(':').filter(|(l, rest)| {
        !rest.starts_with('=')
            && !l.is_empty()
            && l.chars().all(|c| c.is_alphanumeric() || c == '_')
    });
    let (label, rest) = label.map_or((None, line), |(l, rest)| (Some(l), rest.trim()));
    let (op, operand) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    (label, op, operand.trim().trim_end_matches(';').trim())
}

/// `P#12.4` in bits.
fn pointer(text: &str) -> Option<u32> {
    let (byte, bit) = text.strip_prefix("P#")?.split_once('.')?;
    byte.parse::<u32>()
        .ok()?
        .checked_mul(8)?
        .checked_add(bit.parse().ok()?)
}

fn pointer_free(text: &str) -> bool {
    pointer(text).is_some()
}
