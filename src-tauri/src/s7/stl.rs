//! STL: two accumulators, the result of logic operation and jumps.

use super::build::address;
use super::exec::{Count, Cpu, Halt};
use super::graph::path_of;
use super::ir::{Base, Far, Place, Program, E, F, S};
use super::lower::{Low, Named, Res, Target, A, T, X};
use super::scl::{Ex, Op, Parser};
use super::types::Elem;
use super::value::V;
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
    Plus(i64),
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

impl Stl {
    /// Says whether the block ends here.
    pub fn run(&self, cpu: &mut Cpu, prog: &Program) -> Result<bool, Halt> {
        cpu.set_line(self.net, 0);
        cpu.stl.open = true;
        let mut at = 0;
        let mut inner: Vec<&Step> = Vec::new();
        loop {
            // Steps that belong together run before the next line.
            let step = match inner.pop() {
                Some(step) => step,
                None => {
                    let Some(step) = self.steps.get(at) else {
                        break;
                    };
                    at += 1;
                    step
                }
            };
            match step {
                Step::Many(all) => inner.extend(all.iter().rev()),
                Step::Push2 => cpu.stl.aside = (cpu.stl.a1, cpu.stl.a2),
                Step::Pop2 => (cpu.stl.a1, cpu.stl.a2) = cpu.stl.aside,
                Step::Line(line) => cpu.set_line(self.net, *line),
                Step::Bit(op, not, e) => {
                    let bit = cpu.eval(e, prog)?.bool() != *not;
                    cpu.stl.join(*op, bit);
                }
                Step::Open(op, not) => {
                    let s = &mut cpu.stl;
                    s.nest.push((s.rlo, s.open, s.before, *op, *not));
                    (s.rlo, s.open, s.before) = (true, true, false);
                }
                Step::Close => {
                    let s = &mut cpu.stl;
                    let inner = s.take();
                    if let Some((rlo, open, before, op, not)) = s.nest.pop() {
                        (s.rlo, s.open, s.before) = (rlo, open, before);
                        s.join(op, inner != not);
                    }
                }
                Step::Or => {
                    let s = &mut cpu.stl;
                    s.before |= s.rlo;
                    s.rlo = false;
                    s.open = true;
                }
                Step::Rlo(reg, then) => {
                    let rlo = cpu.stl.take();
                    cpu.set_reg(*reg, V::B(rlo));
                    cpu.list(then, prog)?;
                    cpu.stl.open = true;
                }
                Step::Edge(rising, bit) => {
                    let rlo = cpu.stl.take();
                    let f = if *rising { F::Rise } else { F::Fall };
                    let e = E::Fun(f, Elem::Bool, vec![bit.clone(), E::Const(V::B(rlo))]);
                    cpu.stl.rlo = cpu.eval(&e, prog)?.bool();
                }
                Step::Block(second, e) => {
                    let n = cpu.eval(e, prog)?.int() as u32;
                    let area = prog.db_numbers.get(&n).map(|area| (*area, n));
                    if let Some(b) = cpu.stl.blocks.get_mut(usize::from(*second)) {
                        *b = area;
                    }
                }
                Step::BlockFacts(second, length) => {
                    let block = cpu.stl.blocks.get(usize::from(*second)).copied().flatten();
                    let v = match (block, length) {
                        (Some((area, _)), true) => {
                            cpu.mem.get(area as usize).map_or(0, |m| m.len() as u32)
                        }
                        (Some((_, n)), false) => n,
                        _ => 0,
                    };
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, v);
                }
                Step::Address(e, base) => {
                    let at = cpu.eval(e, prog)?.ptr().unwrap_or_default();
                    let code = match at.area {
                        super::ir::INPUTS => 0x81,
                        super::ir::OUTPUTS => 0x82,
                        super::ir::MARKERS => 0x83,
                        super::ir::LOCALS => 0x86,
                        _ => 0x84,
                    };
                    let own = if code == 0x86 {
                        cpu.frame_begin() + base
                    } else {
                        0
                    };
                    let raw = code << 24 | at.bit.wrapping_sub(own) & 0x00FF_FFFF;
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, raw);
                }
                Step::ToAr(second) => {
                    let v = cpu.stl.a1;
                    if let Some(ar) = cpu.stl.ar.get_mut(usize::from(*second)) {
                        *ar = v;
                    }
                }
                Step::FromAr(second) => {
                    let v = cpu.stl.address(*second);
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, v);
                }
                Step::SwapAr => cpu.stl.ar.swap(0, 1),
                Step::AddAr(second, n) => {
                    let n = n.unwrap_or(cpu.stl.a1 as u16 as i16 as i32 as u32);
                    if let Some(ar) = cpu.stl.ar.get_mut(usize::from(*second)) {
                        *ar = *ar & 0xFF00_0000 | ar.wrapping_add(n) & 0x00FF_FFFF;
                    }
                }
                Step::List(count) => {
                    let n = (cpu.stl.a1 & 0xFF) as usize;
                    // Behind every jump stands the line of the next one.
                    at += 2 * n.min(*count);
                }
                Step::Not => {
                    let rlo = cpu.stl.take();
                    cpu.stl.rlo = !rlo;
                }
                Step::Set(on) => {
                    cpu.stl.before = false;
                    (cpu.stl.rlo, cpu.stl.open) = (*on, true);
                }
                Step::Save => {
                    cpu.stl.saved = cpu.stl.take();
                    // BR is ENO for the one who calls.
                    cpu.set_eno(cpu.stl.saved);
                }
                Step::Load(e, elem) => {
                    let v = cpu.eval(e, prog)?;
                    let raw = match v {
                        V::S(text) => text.chars().fold(0u32, |n, c| n << 8 | u32::from(c as u8)),
                        v => super::exec::cast(&v, *elem, Elem::DWord).int() as u32,
                    };
                    let bits = elem.bits();
                    let raw = if bits < 32 {
                        raw & ((1 << bits) - 1)
                    } else {
                        raw
                    };
                    (cpu.stl.a2, cpu.stl.a1) = (cpu.stl.a1, raw);
                }
                Step::Transfer(reg, then) => {
                    cpu.set_reg(*reg, V::I(i64::from(cpu.stl.a1)));
                    cpu.list(then, prog)?;
                }
                Step::Math(op, num) => {
                    let s = &mut cpu.stl;
                    let (v, over) = number(*op, *num, &s.value(s.a2, *num), &s.value(s.a1, *num));
                    s.judge(&v, over);
                    if *num != Num::R && matches!(op, Op::Div | Op::Mod) && over && v.int() == 0 {
                        // Divided by zero: neither more nor less nor equal.
                        s.order = 2;
                    }
                    s.stored |= over;
                    s.a1 = match &v {
                        V::F(f) => (*f as f32).to_bits(),
                        v if *num == Num::I && matches!(op, Op::Add | Op::Sub) => {
                            s.a1 & 0xFFFF_0000 | u32::from(v.int() as u16)
                        }
                        v => v.int() as u32,
                    };
                }
                Step::Plus(n) => {
                    let s = &mut cpu.stl;
                    if i16::try_from(*n).is_ok() {
                        s.a1 =
                            s.a1 & 0xFFFF_0000 | u32::from((s.a1 as u16).wrapping_add(*n as u16));
                    } else {
                        s.a1 = s.a1.wrapping_add(*n as u32);
                    }
                }
                Step::Compare(op, num) => {
                    let s = &mut cpu.stl;
                    let (a, b) = (s.value(s.a2, *num), s.value(s.a1, *num));
                    let order = a.float().partial_cmp(&b.float());
                    s.order = order.map_or(2, |o| o as i8);
                    let yes = match op {
                        Op::Eq => s.order == 0,
                        Op::Ne => s.order != 0,
                        Op::Lt => s.order == -1,
                        Op::Le => matches!(s.order, 0 | -1),
                        Op::Gt => s.order == 1,
                        _ => matches!(s.order, 0 | 1),
                    };
                    (s.rlo, s.open, s.before) = (yes, false, false);
                }
                Step::Word(op, double, with) => {
                    let other = match with {
                        Some(e) => cpu.eval(e, prog)?.int() as u32,
                        None => cpu.stl.a2,
                    };
                    let s = &mut cpu.stl;
                    let out = match op {
                        Op::And => s.a1 & other,
                        Op::Or => s.a1 | other,
                        _ => s.a1 ^ other,
                    };
                    s.a1 = if *double {
                        out
                    } else {
                        s.a1 & 0xFFFF_0000 | out & 0xFFFF
                    };
                    let part = if *double { s.a1 } else { s.a1 & 0xFFFF };
                    s.order = i8::from(part != 0);
                }
                Step::Shift(f, elem, n) => {
                    let s = &cpu.stl;
                    let n = n.unwrap_or(s.a2 & 0xFF);
                    let x = if elem.signed() {
                        s.value(s.a1, if elem.bits() == 16 { Num::I } else { Num::D })
                    } else {
                        V::I(i64::from(s.a1))
                    };
                    let e = E::Fun(*f, *elem, vec![E::Const(x), E::Const(V::I(i64::from(n)))]);
                    let out = cpu.eval(&e, prog)?.int() as u32;
                    let s = &mut cpu.stl;
                    if n > 0 {
                        // CC 1 holds the bit that went last.
                        let size = elem.bits();
                        let from = if matches!(f, F::Shl | F::Rol) {
                            size.checked_sub(n)
                        } else {
                            Some(n - 1)
                        };
                        let bit = from.is_some_and(|i| i < 32 && s.a1 >> i & 1 == 1);
                        (s.order, s.over) = (i8::from(bit), false);
                    }
                    s.a1 = if elem.bits() == 16 {
                        s.a1 & 0xFFFF_0000 | out & 0xFFFF
                    } else {
                        out
                    };
                }
                Step::Convert(kind) => {
                    let s = &mut cpu.stl;
                    let real = |n: u32| f64::from(f32::from_bits(n));
                    let bits = |f: f64| (f as f32).to_bits();
                    let bcd = |n: u32, digits: u32| {
                        (0..digits)
                            .rev()
                            .fold(0i64, |all, i| all * 10 + i64::from(n >> (4 * i) & 15))
                    };
                    let digits = |n: u64, count: u32| {
                        (0..count).fold(0u32, |all, i| {
                            all | ((n / 10u64.pow(i) % 10) as u32 * 16u32.pow(i))
                        })
                    };
                    let low = |s: &State, n: u32| s.a1 & 0xFFFF_0000 | n & 0xFFFF;
                    s.a1 = match *kind {
                        "ITD" => s.a1 as u16 as i16 as i32 as u32,
                        "DTR" => bits(f64::from(s.a1 as i32)),
                        "RND" => real(s.a1).round_ties_even() as i32 as u32,
                        "TRUNC" => real(s.a1).trunc() as i32 as u32,
                        "RND+" => real(s.a1).ceil() as i32 as u32,
                        "RND-" => real(s.a1).floor() as i32 as u32,
                        "BTI" => {
                            let n = bcd(s.a1, 3);
                            low(s, if s.a1 >> 15 & 1 == 1 { -n } else { n } as u32)
                        }
                        "BTD" => {
                            let n = bcd(s.a1, 7);
                            if s.a1 >> 31 == 1 {
                                -n as u32
                            } else {
                                n as u32
                            }
                        }
                        "ITB" => {
                            let n = s.a1 as u16 as i16;
                            low(
                                s,
                                digits(u64::from(n.unsigned_abs()), 3)
                                    | if n < 0 { 0xF000 } else { 0 },
                            )
                        }
                        "DTB" => {
                            let n = s.a1 as i32;
                            digits(u64::from(n.unsigned_abs()), 7)
                                | if n < 0 { 0xF000_0000 } else { 0 }
                        }
                        "INVI" => low(s, !s.a1),
                        "INVD" => !s.a1,
                        "NEGI" => low(s, (s.a1 as u16 as i16).wrapping_neg() as u32),
                        "NEGD" => (s.a1 as i32).wrapping_neg() as u32,
                        "NEGR" => bits(-real(s.a1)),
                        "ABS" => bits(real(s.a1).abs()),
                        "SQR" => bits(real(s.a1).powi(2)),
                        "SQRT" => bits(real(s.a1).sqrt()),
                        "LN" => bits(real(s.a1).ln()),
                        "EXP" => bits(real(s.a1).exp()),
                        "SIN" => bits(real(s.a1).sin()),
                        "COS" => bits(real(s.a1).cos()),
                        "TAN" => bits(real(s.a1).tan()),
                        "CAW" => low(s, u32::from((s.a1 as u16).swap_bytes())),
                        _ => s.a1.swap_bytes(),
                    };
                }
                Step::Swap => std::mem::swap(&mut cpu.stl.a1, &mut cpu.stl.a2),
                Step::Push => cpu.stl.a2 = cpu.stl.a1,
                Step::Pop => cpu.stl.a1 = cpu.stl.a2,
                Step::Count(n) => {
                    let s = &mut cpu.stl;
                    s.a1 = s.a1 & 0xFFFF_FF00 | u32::from((s.a1 as u8).wrapping_add(*n as u8));
                }
                Step::Jump(when, to) => {
                    if cpu.stl.jumps(*when) {
                        cpu.burn()?;
                        cpu.stl.open = true;
                        at = *to;
                    }
                }
                Step::End(always) => {
                    if *always || cpu.stl.take() {
                        return Ok(true);
                    }
                    (cpu.stl.rlo, cpu.stl.open) = (true, true);
                }
                Step::Run(then) => {
                    cpu.list(then, prog)?;
                    cpu.stl.open = true;
                }
                Step::Counter(n, what) => {
                    let rlo = cpu.stl.take();
                    let word = i64::from(cpu.stl.a1 & 0xFFF);
                    let preset = (word >> 8) * 100 + (word >> 4 & 15) * 10 + (word & 15);
                    cpu.count_edge(i64::from(*n), *what, rlo, preset);
                    cpu.stl.open = true;
                }
                Step::Timer(n, kind) => {
                    let rlo = cpu.stl.take();
                    let ms = super::value::s5_ms(cpu.stl.a1 as u16);
                    let c = |n: i64| E::Const(V::I(n));
                    let reset = *kind < 0;
                    let args = vec![
                        c(i64::from(*n)),
                        c((*kind).max(0)),
                        E::Const(V::B(rlo && !reset)),
                        c(ms),
                        E::Const(V::B(rlo && reset)),
                    ];
                    if !reset || rlo {
                        cpu.eval(&E::Fun(F::S5, Elem::Bool, args), prog)?;
                    }
                    cpu.stl.open = true;
                }
            }
        }
        Ok(false)
    }
}

/// A line without its label and comment: instruction and operand.
fn split(line: &str) -> (Option<&str>, &str, &str) {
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
    let line = line.get(..end).unwrap_or_default().trim();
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

impl Low<'_, '_> {
    fn stl_address(&mut self, text: &str) -> Res<E> {
        let text = if text.starts_with(['#', '"', '%']) {
            text.to_string()
        } else {
            format!("%{text}")
        };
        match self.path(&path_of(&text)?)? {
            Target::At(place, ty) => Ok(E::Addr(Box::new(place), ty)),
            Target::Value(_) => Err(text),
        }
    }

    pub fn stl(&mut self, text: &str, _nth: u32) {
        self.code.stl = true;
        let mut labels: HashMap<String, usize> = HashMap::new();
        let mut steps: Vec<Step> = Vec::new();
        let mut jumps: Vec<(usize, String)> = Vec::new();
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while let Some(line) = lines.get(i) {
            let number = i as u32 + 1;
            i += 1;
            let (label, op, operand) = split(line);
            if let Some(label) = label {
                labels.insert(label.to_lowercase(), steps.len());
            }
            if op.is_empty() {
                continue;
            }
            steps.push(Step::Line(number));
            // The parameters of a call stand in the lines below it.
            let mut args = Vec::new();
            if op == "CALL" {
                while let Some((name, value)) = lines.get(i).and_then(|l| {
                    let (_, a, b) = split(l);
                    let whole = l.split("//").next().unwrap_or_default();
                    let _ = (a, b);
                    whole.split_once(":=")
                }) {
                    args.push((
                        name.trim().trim_matches('"').to_string(),
                        value.trim().trim_end_matches(',').to_string(),
                    ));
                    i += 1;
                }
            }
            match self.stl_step(op, operand, args, number) {
                Ok(Some(step)) => {
                    if let Step::Jump(..) = step {
                        jumps.push((steps.len(), operand.to_lowercase()));
                    }
                    steps.push(step);
                }
                Ok(None) => {}
                Err(e) => self.note("instruction", format!("{number}: {op} {e}")),
            }
        }
        // How many jumps stand behind a list of them.
        for i in 0..steps.len() {
            if matches!(steps.get(i), Some(Step::List(_))) {
                let rest = steps.get(i + 1..).unwrap_or_default().chunks(2);
                let jump = |c: &&[Step]| matches!(c, [Step::Line(_), Step::Jump(When::Always, _)]);
                let count = rest.take_while(jump).count();
                if let Some(Step::List(n)) = steps.get_mut(i) {
                    *n = count;
                }
            }
        }
        for (at, label) in jumps {
            let to = labels.get(&label).copied();
            if to.is_none() {
                self.note("structure", format!("label {label}"));
            }
            if let Some(Step::Jump(_, target)) = steps.get_mut(at) {
                *target = to.unwrap_or(at + 1);
            }
        }
        self.out.push(S::Stl(Box::new(Stl {
            net: self.net,
            steps,
        })));
    }

    /// An operand that a pointer leads to, such as `DBW[#pointer]` or `LW[AR1, P#2.0]`.
    fn stl_far(&mut self, text: &str) -> Res<Option<(Place, u32)>> {
        let Some((head, inner)) = text.strip_suffix(']').and_then(|t| t.split_once('[')) else {
            return Ok(None);
        };
        const KINDS: [(&str, char); 7] = [
            ("DB", 'D'),
            ("DI", 'N'),
            ("L", 'L'),
            ("M", 'M'),
            ("I", 'I'),
            ("Q", 'Q'),
            ("", ' '),
        ];
        let found = KINDS.iter().find_map(|(name, area)| {
            let elem = match head.strip_prefix(name)? {
                "" | "X" => Elem::Bool,
                "B" => Elem::Byte,
                "W" => Elem::Word,
                "D" => Elem::DWord,
                _ => return None,
            };
            Some((*area, elem))
        });
        let Some((area, elem)) = found else {
            return Ok(None);
        };
        let (from, bit) = match inner.split_once(',') {
            Some((register, off)) => {
                let off = pointer(off.trim()).ok_or(text)?;
                (Ok(register.trim().eq_ignore_ascii_case("AR2")), off)
            }
            None => {
                let x = self.stl_value(inner, 0)?;
                (Err(self.conv(x, Elem::DWord)?), 0)
            }
        };
        let far = Far {
            area,
            from,
            temps: self.temps(),
        };
        let ty = self.elem_id(elem);
        Ok(Some((
            Place {
                base: Base::Far(Box::new(far)),
                bit,
                idx: vec![],
            },
            ty,
        )))
    }

    fn stl_value(&mut self, text: &str, line: u32) -> Res<X> {
        if let Some((place, ty)) = self.stl_far(text)? {
            return Ok(self.load(place, ty));
        }
        let mut ex = Parser::operand(text)?;
        if let Ex::Var(path) = &mut ex {
            path.at.0 = line;
        }
        self.ex(&ex)
    }

    /// Statements that work with the value of a register.
    fn stl_then(
        &mut self,
        text: &str,
        elem: Elem,
        line: u32,
        make: impl Fn(u32) -> E,
    ) -> Res<(u32, Vec<S>)> {
        if let Some((place, ty)) = self.stl_far(text)? {
            let reg = self.reg(Some(elem));
            let mut worked = Ok(());
            let then = self.inside(|s| worked = s.put(place, ty, X::el(make(reg), elem)));
            return worked.map(|()| (reg, then));
        }
        let mut path = path_of(text)?;
        path.at.0 = line;
        let reg = self.reg(Some(elem));
        let mut worked = Ok(());
        let then = self.inside(|s| worked = s.assign(&path, X::el(make(reg), elem)));
        worked?;
        Ok((reg, then))
    }

    fn stl_step(
        &mut self,
        op: &str,
        operand: &str,
        args: Vec<(String, String)>,
        line: u32,
    ) -> Res<Option<Step>> {
        let upper = op.to_ascii_uppercase();
        let logic = |text: &str| -> Option<(Op, bool)> {
            Some(match text {
                "A" => (Op::And, false),
                "AN" => (Op::And, true),
                "O" => (Op::Or, false),
                "ON" => (Op::Or, true),
                "X" => (Op::Xor, false),
                "XN" => (Op::Xor, true),
                _ => return None,
            })
        };
        if let Some((op, not)) = upper.strip_suffix('(').and_then(logic) {
            return Ok(Some(Step::Open(op, not)));
        }
        if let Some((op, not)) = logic(&upper) {
            if operand.is_empty() {
                return Ok(Some(Step::Or));
            }
            let x = self.stl_value(operand, line)?;
            let e = self.conv(x, Elem::Bool)?;
            return Ok(Some(Step::Bit(op, not, e)));
        }
        let num = |c: Option<char>| match c {
            Some('I') => Some(Num::I),
            Some('D') => Some(Num::D),
            Some('R') => Some(Num::R),
            _ => None,
        };
        if let Some(kind) = num(upper.chars().last()) {
            let sign = upper.get(..upper.len() - 1).unwrap_or_default();
            if let Some(op) = super::lib::relation(sign) {
                return Ok(Some(Step::Compare(op, kind)));
            }
            let op = match sign {
                "+" => Some(Op::Add),
                "-" => Some(Op::Sub),
                "*" => Some(Op::Mul),
                "/" => Some(Op::Div),
                _ => None,
            };
            if let Some(op) = op {
                return Ok(Some(Step::Math(op, kind)));
            }
        }
        let count = || operand.parse::<u32>().ok();
        let shift = |f, e| Ok(Some(Step::Shift(f, e, count())));
        let bool_reg = |reg: u32| E::Reg(reg);
        Ok(Some(match upper.as_str() {
            ")" => Step::Close,
            "=" => {
                let (reg, then) = self.stl_then(operand, Elem::Bool, line, bool_reg)?;
                Step::Rlo(reg, then)
            }
            "CU" | "CD" | "S" | "R"
                if matches!(
                    path_of(operand).and_then(|p| self.path(&p)),
                    Ok(Target::Value(X {
                        t: T::Counter(_),
                        ..
                    }))
                ) =>
            {
                let Ok(Target::Value(X {
                    t: T::Counter(n), ..
                })) = path_of(operand).and_then(|p| self.path(&p))
                else {
                    return Err(operand.into());
                };
                let what = match upper.as_str() {
                    "CU" => Count::Up,
                    "CD" => Count::Down,
                    "S" => Count::Set,
                    _ => Count::Reset,
                };
                Step::Counter(n, what)
            }
            "S" | "R" => {
                let on = upper == "S";
                if let Ok(Target::Value(X { t: T::Timer(n), .. })) =
                    path_of(operand).and_then(|p| self.path(&p))
                {
                    return if on {
                        Err("a counter".into())
                    } else {
                        Ok(Some(Step::Timer(n, -1)))
                    };
                }
                let (reg, then) =
                    self.stl_then(operand, Elem::Bool, line, |_| E::Const(V::B(on)))?;
                Step::Rlo(reg, vec![S::If(vec![(E::Reg(reg), then)], vec![])])
            }
            "FP" | "FN" => {
                let (place, ty) = match self.stl_far(operand)? {
                    Some(found) => found,
                    None => match self.path(&path_of(operand)?)? {
                        Target::At(place, ty) => (place, ty),
                        Target::Value(_) => return Err(operand.into()),
                    },
                };
                Step::Edge(upper == "FP", E::Addr(Box::new(place), ty))
            }
            "NOT" => Step::Not,
            "SET" => Step::Set(true),
            "CLR" => Step::Set(false),
            "SAVE" => Step::Save,
            "OPN" | "OPNDI" | "AUF" => {
                let x = match address(operand) {
                    _ if operand.is_empty() => return Err("".into()),
                    None if !operand.contains('.')
                        && operand.to_ascii_uppercase().starts_with("%DB") =>
                    {
                        X::int(
                            operand
                                .get(3..)
                                .and_then(|n| n.parse().ok())
                                .ok_or(operand)?,
                        )
                    }
                    _ => self.stl_value(operand, line)?,
                };
                Step::Block(upper == "OPNDI", self.conv(x, Elem::UInt)?)
            }
            "L" if ["DBLG", "DBNO", "DILG", "DINO"].contains(&operand) => {
                Step::BlockFacts(operand.starts_with("DI"), operand.ends_with("LG"))
            }
            "L" | "LAR1" | "LAR2"
                if operand.starts_with("P##")
                    || operand.starts_with("P#") && !pointer_free(operand) =>
            {
                let e = self.stl_address(operand.trim_start_matches("P#"))?;
                let load = Step::Address(e, self.temps());
                match upper.as_str() {
                    "L" => load,
                    ar => Step::Many(vec![
                        Step::Push2,
                        load,
                        Step::ToAr(ar == "LAR2"),
                        Step::Pop2,
                    ]),
                }
            }
            "L" if operand.starts_with("P#") => Step::Load(
                E::Const(V::I(i64::from(pointer(operand).ok_or(operand)?))),
                Elem::DWord,
            ),
            "LAR1" | "LAR2" => {
                let second = upper == "LAR2";
                match operand {
                    "" => Step::ToAr(second),
                    "AR2" | "AR1" => Step::Many(vec![
                        Step::Push2,
                        Step::FromAr(operand == "AR2"),
                        Step::ToAr(second),
                        Step::Pop2,
                    ]),
                    text => {
                        let load = match pointer(text).filter(|_| text.starts_with("P#")) {
                            Some(n) => Step::Load(E::Const(V::I(i64::from(n))), Elem::DWord),
                            None => {
                                let x = self.stl_value(text, line)?;
                                let e = x.elem().filter(|e| e.bits() <= 32).ok_or(operand)?;
                                Step::Load(x.e, e)
                            }
                        };
                        Step::Many(vec![Step::Push2, load, Step::ToAr(second), Step::Pop2])
                    }
                }
            }
            "TAR1" | "TAR2" => {
                let second = upper == "TAR2";
                match operand {
                    "" => Step::FromAr(second),
                    "AR2" => Step::Many(vec![
                        Step::Push2,
                        Step::FromAr(false),
                        Step::ToAr(true),
                        Step::Pop2,
                    ]),
                    text => {
                        let (reg, then) = self.stl_then(text, Elem::DWord, line, bool_reg)?;
                        Step::Many(vec![
                            Step::Push2,
                            Step::FromAr(second),
                            Step::Transfer(reg, then),
                            Step::Pop2,
                        ])
                    }
                }
            }
            "CAR" => Step::SwapAr,
            "+AR1" | "+AR2" => {
                let n = if operand.is_empty() {
                    None
                } else {
                    Some(pointer(operand).ok_or(operand)?)
                };
                Step::AddAr(upper == "+AR2", n)
            }
            "JL" => Step::List(0),
            "L" | "LC"
                if matches!(
                    path_of(operand).and_then(|p| self.path(&p)),
                    Ok(Target::Value(X {
                        t: T::Timer(_) | T::Counter(_),
                        ..
                    }))
                ) =>
            {
                let bcd = upper == "LC";
                let e = match path_of(operand).and_then(|p| self.path(&p))? {
                    Target::Value(X { t: T::Timer(n), .. }) => {
                        let ms =
                            E::Fun(F::S5Rest, Elem::S5Time, vec![E::Const(V::I(i64::from(n)))]);
                        let word = E::Cast(Elem::S5Time, Elem::Word, Box::new(ms));
                        if bcd {
                            word
                        } else {
                            super::lib::bcd(word)
                        }
                    }
                    Target::Value(X {
                        t: T::Counter(n), ..
                    }) => E::Fun(
                        F::CounterValue,
                        Elem::Word,
                        vec![E::Const(V::I(i64::from(n)))],
                    ),
                    _ => return Err(operand.into()),
                };
                Step::Load(e, Elem::Word)
            }
            "L" => {
                let x = self.stl_value(operand, line)?;
                match x.t {
                    T::Text => Step::Load(x.e, Elem::DWord),
                    _ => {
                        let e = x.elem().ok_or(operand)?;
                        if e.bits() > 32 {
                            return Err(operand.into());
                        }
                        Step::Load(x.e, e)
                    }
                }
            }
            "T" => {
                let (reg, then) = self.stl_then(operand, Elem::DWord, line, bool_reg)?;
                Step::Transfer(reg, then)
            }
            "+" => Step::Plus(super::value::literal(operand).ok_or(operand)?.0.int()),
            "MOD" => Step::Math(Op::Mod, Num::D),
            "AW" | "OW" | "XOW" | "AD" | "OD" | "XOD" => {
                let double = upper.ends_with('D');
                let op = match upper.as_str() {
                    "AW" | "AD" => Op::And,
                    "OW" | "OD" => Op::Or,
                    _ => Op::Xor,
                };
                let with = match operand {
                    "" => None,
                    text => {
                        let x = self.stl_value(text, line)?;
                        Some(self.conv(x, Elem::DWord)?)
                    }
                };
                Step::Word(op, double, with)
            }
            "SLW" => return shift(F::Shl, Elem::Word),
            "SRW" => return shift(F::Shr, Elem::Word),
            "SLD" => return shift(F::Shl, Elem::DWord),
            "SRD" => return shift(F::Shr, Elem::DWord),
            "SSI" => return shift(F::Shr, Elem::Int),
            "SSD" => return shift(F::Shr, Elem::DInt),
            "RLD" => return shift(F::Rol, Elem::DWord),
            "RRD" => return shift(F::Ror, Elem::DWord),
            "TAK" => Step::Swap,
            "PUSH" => Step::Push,
            "POP" => Step::Pop,
            "INC" => Step::Count(operand.parse().map_err(|_| operand)?),
            "DEC" => Step::Count(-operand.parse::<i64>().map_err(|_| operand)?),
            "BE" | "BEU" => Step::End(true),
            "BEC" => Step::End(false),
            "NOP" | "BLD" => return Ok(None),
            "SP" | "SE" | "SD" | "SS" | "SF" => {
                let kind = ["SP", "SE", "SD", "SS", "SF"]
                    .iter()
                    .position(|k| *k == upper)
                    .unwrap_or(0);
                match self.path(&path_of(operand)?)? {
                    Target::Value(X { t: T::Timer(n), .. }) => Step::Timer(n, kind as i64),
                    _ => return Err(operand.into()),
                }
            }
            "CALL" | "UC" | "CC" => {
                let when = upper == "CC";
                let body = self.stl_call(operand, args)?;
                if when {
                    let reg = self.reg(Some(Elem::Bool));
                    Step::Rlo(reg, vec![S::If(vec![(E::Reg(reg), body)], vec![])])
                } else {
                    Step::Run(body)
                }
            }
            other => {
                const JUMPS: [(&str, When); 17] = [
                    ("JU", When::Always),
                    ("JC", When::On),
                    ("JCN", When::Off),
                    ("JCB", When::OnSaved),
                    ("JNB", When::OffSaved),
                    ("JBI", When::Saved),
                    ("JNBI", When::NotSaved),
                    ("JZ", When::Zero),
                    ("JN", When::NotZero),
                    ("JP", When::Plus),
                    ("JM", When::Minus),
                    ("JPZ", When::PlusZero),
                    ("JMZ", When::MinusZero),
                    ("JO", When::Over),
                    ("JOS", When::Stored),
                    ("JUO", When::Unordered),
                    ("LOOP", When::Loop),
                ];
                if let Some((_, when)) = JUMPS.iter().find(|(n, _)| *n == other) {
                    return Ok(Some(Step::Jump(*when, 0)));
                }
                const CONVERTS: [&str; 22] = [
                    "ITD", "DTR", "RND", "TRUNC", "RND+", "RND-", "BTI", "BTD", "ITB", "DTB",
                    "INVI", "INVD", "NEGI", "NEGD", "NEGR", "ABS", "SQR", "SQRT", "LN", "EXP",
                    "CAW", "CAD",
                ];
                match CONVERTS
                    .iter()
                    .chain(&["SIN", "COS", "TAN"])
                    .find(|k| **k == other)
                {
                    Some(kind) => Step::Convert(kind),
                    None => return Err(operand.into()),
                }
            }
        }))
    }

    /// `CALL  Name , "instance"` with its parameters.
    fn stl_call(&mut self, operand: &str, args: Vec<(String, String)>) -> Res<Vec<S>> {
        let (name, inst) = match operand.rsplit_once(',') {
            Some((name, inst)) => (name.trim(), Some(inst.trim())),
            None => (operand.trim(), None),
        };
        let bare = name.trim_matches('"');
        let params = self.b.program.code_names.get(&bare.to_lowercase()).copied();
        let params = params
            .and_then(|i| self.b.program.codes.get(i as usize))
            .map(|c| c.params.clone());
        let mut named = Vec::new();
        for (key, value) in args.into_iter().filter(|(_, v)| !v.is_empty()) {
            let section = params
                .iter()
                .flatten()
                .find(|p| p.name.eq_ignore_ascii_case(&key))
                .map(|p| p.section.as_str());
            let mut ex = Parser::operand(&value)?;
            if let Ex::Var(path) = &mut ex {
                path.at = (0, 0);
            }
            let out =
                matches!(section, Some("Output" | "Return")) || key.eq_ignore_ascii_case("RET_VAL");
            named.push(Named {
                name: key,
                out,
                a: A::Ex(ex),
            });
        }
        let mut worked = Ok(());
        let known = params.is_some();
        let body = self.inside(|s| {
            worked = (|| {
                if !known {
                    return match inst {
                        Some(inst) => s.instance_call(&path_of(inst)?, Some(bare.into()), named),
                        None if name.starts_with('#') => {
                            s.instance_call(&path_of(name)?, None, named)
                        }
                        None => s.instruction(bare, &named, &[]).map(|_| ()),
                    };
                }
                let place = match inst {
                    Some(inst) => match s.path(&path_of(inst)?)? {
                        Target::At(place, _) => Some(place),
                        Target::Value(_) => None,
                    },
                    None => None,
                };
                let x = s.block_call(bare, place, named)?;
                if let Some(x) = x {
                    s.out.push(S::Eval(x.e));
                }
                Ok(())
            })();
        });
        worked.map(|()| body)
    }
}
