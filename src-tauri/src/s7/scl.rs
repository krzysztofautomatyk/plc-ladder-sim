//! Reads SCL. The operands of LAD, FBD and STL go through the same parser, because TIA
//! Portal writes them alike.

mod parser;
mod tokens;

pub use parser::*;
use tokens::*;

pub type At = (u32, u32);

#[derive(Debug, Clone, PartialEq)]
pub enum Root {
    /// `#name`
    Local(String),
    /// `"name"`
    Global(String),
    /// `%MW20`, `%DB5.DBX0.1`
    Absolute(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Seg {
    Field(String),
    Index(Vec<Ex>),
    /// `.%X4`: letter and number.
    Slice(char, u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub root: Root,
    pub segs: Vec<Seg>,
    pub at: At,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    And,
    Or,
    Xor,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>,
    /// `=>`
    pub out: bool,
    pub ex: Ex,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Callee {
    /// An instruction such as `SHL`.
    Name(String),
    /// A block in quotes, or an instance. The last segment can be an instruction.
    Path(Path),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ex {
    Lit(String),
    Var(Path),
    Not(Box<Ex>),
    Neg(Box<Ex>),
    Bin(Op, Box<Ex>, Box<Ex>),
    Call(Box<Callee>, Vec<Arg>, At),
}

/// From and to of the values of one case.
pub type Ranges = Vec<(Ex, Ex)>;

#[derive(Debug, Clone, PartialEq)]
pub enum St {
    Assign(Vec<Path>, Ex, At),
    /// `ENO := ...`
    Eno(Ex),
    Call(Ex, At),
    If(Vec<(Ex, Vec<St>)>, Vec<St>, At),
    Case(Ex, Vec<(Ranges, Vec<St>)>, Vec<St>, At),
    For(Path, Ex, Ex, Option<Ex>, Vec<St>, At),
    While(Ex, Vec<St>, At),
    Repeat(Vec<St>, Ex, At),
    Label(String),
    Goto(String),
    Exit,
    Continue,
    Return,
}
