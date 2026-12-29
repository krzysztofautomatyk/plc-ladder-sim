//! Ladder networks as text, for people and AI clients that write a program.
//!
//! `(Start | Q0) & !I1 & TON(T0, 2s) -> Q1, SET(M3)`
//!
//! A box for another number type than the plain word names it: `ADD.REAL(R0, 1.5, R2)`,
//! `GT.INT(R4, -5)`, `MOVE.DINT(100000, R6)`, `CONV.INT.REAL(IW4, R8)`.
//!
//! `&` is a series, `(a | b)` a parallel group, `->` the right rail. `parse` gives
//! the elements of the editor and `format_rung` writes them back. A network that
//! the editor cannot draw, such as a group inside a group, is refused.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod address;
mod format;
mod reader;
mod tokens;

pub use address::*;
pub use format::*;
use tokens::*;

use super::compiler::{Address, CmpOp, LadderElement, MathOp, MemArea, NumType, Rung};
use super::memory::{COUNTER_HR_BASE, COUNTER_INSTANCE_COUNT, TIMER_HR_BASE, TIMER_INSTANCE_COUNT};
use super::siemens::parse_siemens;

/// Words that cannot name a tag.
const RESERVED: [&str; 27] = [
    "TRUE", "P", "N", "TON", "TOF", "RTO", "CTU", "CTD", "MOVE", "ADD", "SUB", "MUL", "DIV", "SET",
    "RESET", "AND", "OR", "NOT", "TP", "CTUD", "CONV", "EQ", "NE", "GT", "GE", "LT", "LE",
];

/// What is wrong with a network, and at which character (from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotationError {
    pub column: usize,
    pub message: String,
}

type Parsed<T> = Result<T, NotationError>;

struct Reader<'a> {
    tokens: Vec<(usize, Token)>,
    next: usize,
    end: usize,
    prefix: &'a str,
    ids: usize,
    resolve: &'a dyn Fn(&str) -> Option<Address>,
}

/// The network as the editor keeps it: a parallel group in the first place, and
/// the elements after it.
#[derive(Debug, Clone)]
pub struct Network {
    pub or_branches: Vec<Vec<LadderElement>>,
    pub elements: Vec<LadderElement>,
}

/// Reads one network. The ids of the elements start with `prefix`; `resolve`
/// turns the name of a tag into its address.
pub fn parse(
    text: &str,
    prefix: &str,
    resolve: &dyn Fn(&str) -> Option<Address>,
) -> Parsed<Network> {
    let mut reader = Reader {
        tokens: tokens(text)?,
        next: 0,
        end: text.chars().count() + 1,
        prefix,
        ids: 0,
        resolve,
    };
    reader.network()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;
