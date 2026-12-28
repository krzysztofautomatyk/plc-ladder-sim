//! The code that runs most of the time: a flat list of small steps with one bit at hand,
//! much like the machine code of a CPU of Siemens. Everything rare stays a statement and
//! is run as one, so both ways do the same.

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

/// A call inside of a value: its frame would lie where the parameters already are.
fn calls(e: &E) -> bool {
    let mut found = false;
    super::lean::in_value(&mut e.clone(), &mut |e| found |= matches!(e, E::Call(_)));
    found
}

fn within(body: &[S]) -> bool {
    let mut found = false;
    for s in &mut body.to_vec() {
        super::lean::in_statement(s, &mut |e| found |= matches!(e, E::Call(_)));
    }
    found
}

fn leaves(body: &[S]) -> bool {
    body.iter().any(|s| match s {
        S::Exit | S::Continue => true,
        S::If(ways, or) => ways.iter().any(|(_, b)| leaves(b)) || leaves(or),
        S::Case(_, ways, or) => ways.iter().any(|(_, b)| leaves(b)) || leaves(or),
        _ => false,
    })
}

impl Maker<'_> {
    fn op(&mut self, op: Op) -> usize {
        let last = self
            .out
            .ops
            .len()
            .checked_sub(1)
            .filter(|i| *i >= self.barrier);
        if let Some(before) = last.and_then(|i| self.out.ops.get_mut(i)) {
            match (op, *before) {
                // What was just written is still at hand.
                (Op::Load(a), Op::Store(b) | Op::MoveBit(_, b)) if a == b => {
                    return self.out.ops.len() - 1;
                }
                (Op::Store(b), Op::Load(a)) => {
                    *before = Op::MoveBit(a, b);
                    return self.out.ops.len() - 1;
                }
                _ => {}
            }
        }
        self.out.ops.push(op);
        self.out.lines.push(self.line);
        self.out.ops.len() - 1
    }

    /// The next step can be reached from elsewhere, so nothing is at hand there.
    fn here(&mut self) -> u32 {
        self.barrier = self.out.ops.len();
        self.out.ops.len() as u32
    }

    fn aim(&mut self, at: usize, to: u32) {
        if let Some(Op::Go(goal) | Op::GoIf(goal) | Op::GoIfNot(goal)) = self.out.ops.get_mut(at) {
            *goal = to;
        }
    }

    fn at(&self, spot: Spot, bits: u32) -> Option<At> {
        let (base, off) = match spot {
            Spot::Area(area, bit) => {
                if bit.checked_add(bits)? > self.mem.bits(area) {
                    return None;
                }
                return At::new(ALL, self.mem.begin(area)?.checked_add(bit)?);
            }
            Spot::Local(bit) => (FRAME, bit),
            Spot::Inst(bit) => (INSTANCE, bit),
        };
        At::new(base, off)
    }

    fn place(&self, p: &Place, bits: u32) -> Option<At> {
        if let Some(spot) = Spot::of(p) {
            return self.at(spot, bits);
        }
        match p.base {
            Base::Ref(n) if p.idx.is_empty() && (n as usize) < BASES - REFS as usize => {
                let at = At::new(REFS + n as u16, p.bit)?;
                let mut reach = self.reach.borrow_mut();
                let need = reach.len().max(n as usize + 1);
                reach.resize(need, 0);
                if let Some(r) = reach.get_mut(n as usize) {
                    *r = (*r).max(p.bit.checked_add(bits)?);
                }
                Some(at)
            }
            _ => None,
        }
    }

    /// A variable, where nothing has to be worked out to find it.
    fn variable(&self, e: &E, elem: Elem) -> Option<At> {
        match e {
            E::At(spot, own) if *own == elem => self.at(*spot, elem.bits()),
            E::Load(p, own) if *own == elem => self.place(p, elem.bits()),
            _ => None,
        }
    }

    fn test(&mut self, e: &E) {
        self.out.tests.push(e.clone());
        let n = self.out.tests.len() as u32 - 1;
        self.op(Op::Test(n));
    }

    /// The value of a condition as the bit at hand.
    fn bit(&mut self, e: &E) {
        if let Some(at) = self.variable(e, Elem::Bool) {
            self.op(Op::Load(at));
            return;
        }
        match e {
            E::Const(v) => {
                self.op(Op::Is(v.bool()));
            }
            E::Good => {
                self.op(Op::Good);
            }
            E::Not(inner) => match self.variable(inner, Elem::Bool) {
                Some(at) => {
                    self.op(Op::LoadNot(at));
                }
                None => {
                    self.bit(inner);
                    self.op(Op::Not);
                }
            },
            E::All(all) | E::Any(all) | E::Odd(all) if !all.is_empty() && self.depth < 60 => {
                let kind = match e {
                    E::All(_) => 0,
                    E::Any(_) => 1,
                    _ => 2,
                };
                for (i, x) in all.iter().enumerate() {
                    if i == 0 {
                        self.bit(x);
                        continue;
                    }
                    let not = match x {
                        E::Not(inner) => self.variable(inner, Elem::Bool),
                        _ => None,
                    };
                    let one = match (kind, self.variable(x, Elem::Bool), not) {
                        (0, Some(at), _) => Some(Op::And(at)),
                        (1, Some(at), _) => Some(Op::Or(at)),
                        (2, Some(at), _) => Some(Op::Xor(at)),
                        (0, _, Some(at)) => Some(Op::AndNot(at)),
                        (1, _, Some(at)) => Some(Op::OrNot(at)),
                        _ => None,
                    };
                    if let Some(op) = one {
                        self.op(op);
                        continue;
                    }
                    self.op(Op::Push);
                    self.depth += 1;
                    self.bit(x);
                    self.depth -= 1;
                    self.op([Op::PopAnd, Op::PopOr, Op::PopXor][kind]);
                }
            }
            E::Fun(f @ (F::Rise | F::Fall), _, args) => {
                let memory = match args.first() {
                    Some(E::Addr(p, _)) => self.place(p, 1),
                    _ => None,
                };
                match (memory, args.get(1)) {
                    (Some(at), Some(x)) => {
                        self.bit(x);
                        self.op(if *f == F::Rise {
                            Op::Rise(at)
                        } else {
                            Op::Fall(at)
                        });
                    }
                    _ => self.test(e),
                }
            }
            E::Bin(sign, elem, a, b) => {
                use Sign::*;
                let whole =
                    Whole::of(*elem).filter(|_| matches!(sign, Eq | Ne | Lt | Le | Gt | Ge));
                let pair = whole.and_then(|w| Some((w, self.variable(a, *elem)?)));
                let Some((w, a)) = pair else {
                    return self.test(e);
                };
                match (self.variable(b, *elem), b.as_ref()) {
                    (Some(b), _) => {
                        self.op(Op::Compare(*sign, w, a, b));
                    }
                    (_, E::Const(V::I(n))) if i32::try_from(*n).is_ok() => {
                        self.op(Op::CompareTo(*sign, w, a, *n as i32));
                    }
                    _ => self.test(e),
                }
            }
            _ => self.test(e),
        }
    }

    fn plain(&mut self, s: &S) {
        self.out.does.push(s.clone());
        let n = self.out.does.len() as u32 - 1;
        self.op(Op::Do(n));
    }

    /// Writes a value, or says that it needs the long way.
    fn put(&mut self, to: Option<At>, elem: Elem, e: &E) -> bool {
        let Some(to) = to else { return false };
        if elem == Elem::Bool {
            match e {
                E::Const(v) => {
                    self.op(if v.bool() { Op::On(to) } else { Op::Off(to) });
                }
                _ => {
                    self.bit(e);
                    self.op(Op::Store(to));
                }
            }
            return true;
        }
        if let E::Const(v) = e {
            let mut raw = [0u8; 8];
            if value::store(&mut raw, 0, elem, v).is_none() {
                return false;
            }
            let [a, b, c, d, ..] = raw;
            let op = match elem.bits() {
                8 => Op::Put8(to, a),
                16 => Op::Put16(to, u16::from_be_bytes([a, b])),
                32 => Op::Put32(to, u32::from_be_bytes([a, b, c, d])),
                _ => return false,
            };
            self.op(op);
            return true;
        }
        let Some(from) = self
            .variable(e, elem)
            .filter(|_| !matches!(elem, Elem::S5Time | Elem::Dt))
        else {
            return false;
        };
        let op = match elem.bits() {
            8 => Op::Move8(from, to),
            16 => Op::Move16(from, to),
            32 => Op::Move32(from, to),
            64 => Op::Move64(from, to),
            _ => return false,
        };
        self.op(op);
        true
    }

    fn statement(&mut self, s: &S) {
        match s {
            S::Line(net, line) => self.line = (*net, *line),
            S::Fresh => {
                self.op(Op::Fresh);
            }
            S::Return => {
                self.op(Op::End);
            }
            S::Put(spot, elem, e) => {
                let to = self.at(*spot, elem.bits());
                if !self.put(to, *elem, e) {
                    self.plain(s);
                }
            }
            S::Set(p, elem, e) => {
                let to = self.place(p, elem.bits());
                if !self.put(to, *elem, e) {
                    self.plain(s);
                }
            }
            S::If(ways, or) if !leaves(std::slice::from_ref(s)) => {
                let mut ends = Vec::new();
                let line = self.line;
                for (i, (when, body)) in ways.iter().enumerate() {
                    self.line = line;
                    self.bit(when);
                    let past = self.op(Op::GoIfNot(0));
                    body.iter().for_each(|s| self.statement(s));
                    if i + 1 < ways.len() || !or.is_empty() {
                        ends.push(self.op(Op::Go(0)));
                    }
                    let next = self.here();
                    self.aim(past, next);
                }
                or.iter().for_each(|s| self.statement(s));
                let end = self.here();
                ends.into_iter().for_each(|at| self.aim(at, end));
            }
            S::Eval(E::Call(call)) => {
                if !self.call(call) {
                    self.plain(s);
                }
            }
            _ => self.plain(s),
        }
    }

    fn goal(&self, e: &E) -> Goal {
        let E::Addr(p, ty) = e else {
            return Goal::Value(e.clone());
        };
        if !p.idx.is_empty() {
            return Goal::Value(e.clone());
        }
        match p.base {
            Base::Area(area) => Goal::Area(Ptr {
                area,
                bit: p.bit,
                ty: *ty,
            }),
            Base::Local => Goal::Frame(p.bit, *ty),
            Base::Inst => Goal::Instance(p.bit, *ty),
            Base::Ref(n) => Goal::Ref(n, p.bit, *ty),
            _ => Goal::Value(e.clone()),
        }
    }

    fn call(&mut self, call: &Call) -> bool {
        // An output without a place in the frame, or one whose goal needs a call that would
        // lie where the block still has its outputs.
        if call
            .outs
            .iter()
            .any(|o| o.reg & SLOT == 0 || o.reg >= SHOWN || within(&o.then))
        {
            return false;
        }
        let Some(code) = self.program.codes.get(call.code as usize) else {
            return false;
        };
        let inst = match &call.inst {
            Some(p) => {
                let bits = self.program.types.info(code.inst).bits;
                let Some(at) = self.place(p, bits) else {
                    return false;
                };
                Some((at, self.goal(&E::Addr(Box::new(p.clone()), code.inst))))
            }
            None => None,
        };
        // Parameters go to where the frame of the block will be.
        let slot = |slot: Slot| match (slot, inst.as_ref()) {
            (Slot::Local(off), _) => At::new(FRAME, self.frame + off),
            (Slot::Inst(off), Some((at, _))) => at.on(off),
            _ => None,
        };
        let mut puts = Vec::new();
        let mut refs = Vec::new();
        for i in &call.ins {
            match i {
                // What a value changes must not move a goal that was found before it.
                In::El(..) if refs.iter().any(|(_, g)| matches!(g, Goal::Value(_))) => {
                    return false
                }
                In::El(to, elem, e) if !calls(e) => {
                    let Some(to) = slot(*to) else { return false };
                    puts.push((to, *elem, e));
                }
                In::Ref(n, e) if !calls(e) => refs.push((*n, self.goal(e))),
                _ => return false,
            }
        }
        let outs: Option<Vec<(At, &Out)>> =
            call.outs.iter().map(|o| Some((slot(o.from)?, o))).collect();
        let Some(outs) = outs else { return false };
        // A parameter that needs the long way is worked out into the frame by a statement,
        // and for that its place has to have a name.
        let named = |to: &Slot| match (to, &call.inst) {
            (Slot::Local(off), _) => Some(Spot::Local(self.frame + off)),
            (Slot::Inst(off), Some(p)) => Spot::of(&Place {
                bit: p.bit + off,
                ..p.clone()
            }),
            _ => None,
        };
        let mut long = Vec::new();
        for i in &call.ins {
            if let In::El(to, elem, e) = i {
                long.push((named(to), *elem, e));
            }
        }
        let begin = self.out.ops.len();
        let lists = (self.out.tests.len(), self.out.does.len());
        let n = self.out.targets.len() as u32;
        self.op(Op::Enter(n));
        for ((to, elem, e), (name, ..)) in puts.into_iter().zip(long) {
            if self.put(Some(to), elem, e) {
                continue;
            }
            let Some(name) = name else {
                self.out.ops.truncate(begin);
                self.out.lines.truncate(begin);
                self.out.tests.truncate(lists.0);
                self.out.does.truncate(lists.1);
                return false;
            };
            self.plain(&S::Put(name, elem, e.clone()));
        }
        self.out.targets.push(Target {
            code: call.code,
            net: call.net,
            site: call.site,
            inst,
            refs,
        });
        self.op(Op::Call(n));
        for (from, o) in outs {
            let Some(at) = o.reg.checked_sub(SLOT) else {
                continue;
            };
            let Some(to) = At::new(FRAME, at & !WIDE) else {
                continue;
            };
            let op = match o.elem.bits() {
                1 => {
                    self.op(Op::Load(from));
                    Op::Store(to)
                }
                8 => Op::Move8(from, to),
                16 => Op::Move16(from, to),
                32 => Op::Move32(from, to),
                _ => Op::Move64(from, to),
            };
            self.op(op);
            o.then.iter().for_each(|s| self.statement(s));
        }
        true
    }
}

pub fn make(program: &Program, mem: &Mem, body: &[S], frame: u32) -> Fast {
    let mut m = Maker {
        program,
        mem,
        frame,
        out: Fast::default(),
        line: (0, 0),
        depth: 0,
        barrier: 0,
        reach: Default::default(),
    };
    let mut begins = Vec::with_capacity(body.len() + 1);
    let mut jumps = Vec::new();
    let goals: std::collections::HashSet<u32> = body
        .iter()
        .filter_map(|s| {
            if let S::Jump(_, to) = s {
                Some(*to)
            } else {
                None
            }
        })
        .collect();
    for (i, s) in body.iter().enumerate() {
        begins.push(if goals.contains(&(i as u32)) {
            m.here()
        } else {
            m.out.ops.len() as u32
        });
        match s {
            S::Jump(_, u32::MAX) => {}
            S::Jump(when, to) => {
                m.bit(when);
                jumps.push((m.op(Op::GoIf(0)), *to));
            }
            s => m.statement(s),
        }
    }
    begins.push(m.here());
    for (at, to) in jumps {
        let to = begins
            .get(to as usize)
            .copied()
            .unwrap_or(m.out.ops.len() as u32);
        m.aim(at, to);
    }
    m.out.reach = m.reach.into_inner();
    m.out
}

fn order(sign: Sign, a: i64, b: i64) -> bool {
    match sign {
        Sign::Eq => a == b,
        Sign::Ne => a != b,
        Sign::Lt => a < b,
        Sign::Le => a <= b,
        Sign::Gt => a > b,
        _ => a >= b,
    }
}

impl Mem {
    #[inline(always)]
    fn test(&self, bit: u32) -> Option<bool> {
        self.bytes
            .get((bit >> 3) as usize)
            .map(|b| b >> (bit & 7) & 1 != 0)
    }

    #[inline(always)]
    fn mark(&mut self, bit: u32, on: bool) -> Option<()> {
        let byte = self.bytes.get_mut((bit >> 3) as usize)?;
        let at = bit & 7;
        *byte = *byte & !(1 << at) | u8::from(on) << at;
        Some(())
    }

    #[inline(always)]
    fn some<const N: usize>(&self, bit: u32) -> Option<[u8; N]> {
        let at = (bit >> 3) as usize;
        self.bytes.get(at..at + N)?.try_into().ok()
    }

    #[inline(always)]
    fn lay<const N: usize>(&mut self, bit: u32, value: [u8; N]) -> Option<()> {
        let at = (bit >> 3) as usize;
        self.bytes.get_mut(at..at + N)?.copy_from_slice(&value);
        Some(())
    }

    #[inline(always)]
    fn whole(&self, kind: Whole, bit: u32) -> Option<i64> {
        Some(match kind {
            Whole::I8 => i64::from(i8::from_be_bytes(self.some(bit)?)),
            Whole::U8 => i64::from(u8::from_be_bytes(self.some(bit)?)),
            Whole::I16 => i64::from(i16::from_be_bytes(self.some(bit)?)),
            Whole::U16 => i64::from(u16::from_be_bytes(self.some(bit)?)),
            Whole::I32 => i64::from(i32::from_be_bytes(self.some(bit)?)),
            Whole::U32 => i64::from(u32::from_be_bytes(self.some(bit)?)),
        })
    }
}

impl Cpu {
    /// Whether the operands of the block that is called last are all there.
    #[inline]
    pub(super) fn reaches(&self, fast: &Fast, refs: usize) -> bool {
        fast.reach.iter().enumerate().all(|(n, need)| {
            *need == 0
                || self.refs.get(refs + n).copied().flatten().is_some_and(|p| {
                    p.bit
                        .checked_add(*need)
                        .is_some_and(|end| end <= self.mem.bits(p.area))
                })
        })
    }

    /// Runs a block that nobody watches; its frame is the one that is set.
    pub(super) fn fast(&mut self, fast: &Fast, prog: &Program) -> Result<(), Halt> {
        let own = self.f;
        let mut bases = [NOWHERE; BASES];
        let begin = self.mem.begin(LOCALS).unwrap_or(NOWHERE);
        bases[ALL as usize] = 0;
        bases[FRAME as usize] = begin + own.local;
        if let Some(first) = self.mem.begin(own.inst.area) {
            bases[INSTANCE as usize] = first.wrapping_add(own.inst.bit);
        }
        let refs = self.refs.get(own.refs..).unwrap_or_default();
        for (base, r) in bases.iter_mut().skip(REFS as usize).zip(refs) {
            let Some(p) = r else { continue };
            *base = self
                .mem
                .begin(p.area)
                .map_or(NOWHERE, |first| first + p.bit);
        }
        let place = |at: At| bases[(at.0 >> 27) as usize].wrapping_add(at.0 & (FAR - 1));
        let mut bit = false;
        let mut aside = 0u64;
        let mut at = 0usize;
        while let Some(op) = fast.ops.get(at) {
            at += 1;
            // `None` is a place that is not there.
            let done = match *op {
                Op::Load(a) => self.mem.test(place(a)).map(|b| bit = b),
                Op::LoadNot(a) => self.mem.test(place(a)).map(|b| bit = !b),
                Op::And(a) => self.mem.test(place(a)).map(|b| bit &= b),
                Op::AndNot(a) => self.mem.test(place(a)).map(|b| bit &= !b),
                Op::Or(a) => self.mem.test(place(a)).map(|b| bit |= b),
                Op::OrNot(a) => self.mem.test(place(a)).map(|b| bit |= !b),
                Op::Xor(a) => self.mem.test(place(a)).map(|b| bit ^= b),
                Op::Store(a) => self.mem.mark(place(a), bit),
                Op::On(a) => self.mem.mark(place(a), true),
                Op::Off(a) => self.mem.mark(place(a), false),
                Op::Not => {
                    bit = !bit;
                    Some(())
                }
                Op::Is(on) => {
                    bit = on;
                    Some(())
                }
                Op::Push => {
                    aside = aside << 1 | u64::from(bit);
                    Some(())
                }
                Op::PopAnd => {
                    bit &= aside & 1 != 0;
                    aside >>= 1;
                    Some(())
                }
                Op::PopOr => {
                    bit |= aside & 1 != 0;
                    aside >>= 1;
                    Some(())
                }
                Op::PopXor => {
                    bit ^= aside & 1 != 0;
                    aside >>= 1;
                    Some(())
                }
                Op::Rise(a) => {
                    let was = self.mem.test(place(a));
                    let done = self.mem.mark(place(a), bit);
                    bit &= !was.unwrap_or(true);
                    done
                }
                Op::Fall(a) => {
                    let was = self.mem.test(place(a));
                    let done = self.mem.mark(place(a), bit);
                    bit = !bit && was.unwrap_or(false);
                    done
                }
                Op::Go(to) => {
                    at = to as usize;
                    Some(())
                }
                Op::GoIf(to) => {
                    if bit {
                        self.line(fast, at);
                        self.burn()?;
                        at = to as usize;
                    }
                    Some(())
                }
                Op::GoIfNot(to) => {
                    if !bit {
                        at = to as usize;
                    }
                    Some(())
                }
                Op::MoveBit(a, b) => {
                    let v = self.mem.test(place(a));
                    v.and_then(|v| {
                        bit = v;
                        self.mem.mark(place(b), v)
                    })
                }
                Op::Move64(a, b) => self
                    .mem
                    .some::<8>(place(a))
                    .and_then(|v| self.mem.lay(place(b), v)),
                Op::Move8(a, b) => self
                    .mem
                    .some::<1>(place(a))
                    .and_then(|v| self.mem.lay(place(b), v)),
                Op::Move16(a, b) => self
                    .mem
                    .some::<2>(place(a))
                    .and_then(|v| self.mem.lay(place(b), v)),
                Op::Move32(a, b) => self
                    .mem
                    .some::<4>(place(a))
                    .and_then(|v| self.mem.lay(place(b), v)),
                Op::Put8(a, v) => self.mem.lay(place(a), [v]),
                Op::Put16(a, v) => self.mem.lay(place(a), v.to_be_bytes()),
                Op::Put32(a, v) => self.mem.lay(place(a), v.to_be_bytes()),
                Op::Compare(sign, kind, a, b) => {
                    let pair = self
                        .mem
                        .whole(kind, place(a))
                        .zip(self.mem.whole(kind, place(b)));
                    pair.map(|(a, b)| bit = order(sign, a, b))
                }
                Op::CompareTo(sign, kind, a, b) => {
                    let a = self.mem.whole(kind, place(a));
                    a.map(|a| bit = order(sign, a, i64::from(b)))
                }
                Op::Fresh => {
                    self.f.good = true;
                    Some(())
                }
                Op::Good => {
                    bit = self.f.good;
                    Some(())
                }
                Op::Test(n) => {
                    self.line(fast, at);
                    if let Some(e) = fast.tests.get(n as usize) {
                        bit = self.test(e, prog)?;
                    }
                    Some(())
                }
                Op::Do(n) => {
                    self.line(fast, at);
                    if let Some(s) = fast.does.get(n as usize) {
                        if self.step(s, prog)? == Flow::Return {
                            return Ok(());
                        }
                    }
                    Some(())
                }
                Op::Enter(n) => {
                    self.line(fast, at);
                    self.burn()?;
                    if let Some(target) = fast.targets.get(n as usize) {
                        self.enter(target, prog)?;
                    }
                    Some(())
                }
                Op::Call(n) => {
                    self.line(fast, at);
                    if let Some(target) = fast.targets.get(n as usize) {
                        self.go(target, prog)?;
                    }
                    Some(())
                }
                Op::End => return Ok(()),
            };
            if done.is_none() {
                self.line(fast, at);
                self.wrong("pointer", "")?;
                // Only a program that does not fit its data comes here.
                bit = false;
            }
        }
        Ok(())
    }

    #[inline]
    fn line(&mut self, fast: &Fast, at: usize) {
        if let Some((net, line)) = at.checked_sub(1).and_then(|at| fast.lines.get(at)) {
            self.set_line(*net, *line);
        }
    }

    /// Makes the frame of a block that is called next; its parameters follow.
    #[inline]
    fn enter(&mut self, target: &Target, prog: &Program) -> Result<(), Halt> {
        let Some(code) = prog.codes.get(target.code as usize) else {
            return Ok(());
        };
        let from = (self.top / 8) as usize;
        let to = from + (code.frame / 8) as usize + 8;
        if self.depth >= DEPTH || to > STACK {
            return self.halt("depth", &code.name);
        }
        let own = self
            .mem
            .get_mut(LOCALS as usize)
            .and_then(|m| m.get_mut(from..to));
        own.into_iter().for_each(|m| m.fill(0));
        Ok(())
    }

    fn follow(&mut self, goal: &Goal, prog: &Program) -> Result<Option<Ptr>, Halt> {
        Ok(match goal {
            Goal::Area(p) => Some(*p),
            Goal::Frame(bit, ty) => Some(Ptr {
                area: LOCALS,
                bit: self.f.local + bit,
                ty: *ty,
            }),
            Goal::Instance(bit, ty) => Some(Ptr {
                bit: self.f.inst.bit + bit,
                ty: *ty,
                ..self.f.inst
            }),
            Goal::Ref(n, bit, ty) => {
                match self.refs.get(self.f.refs + *n as usize).copied().flatten() {
                    // The whole operand brings its own type along.
                    Some(p) if *bit == 0 && p.ty != 0 => Some(p),
                    Some(p) => Some(Ptr {
                        bit: p.bit + bit,
                        ty: *ty,
                        ..p
                    }),
                    None => self.wrong("pointer", "")?.ptr(),
                }
            }
            Goal::Value(e) => self.eval(e, prog)?.ptr(),
        })
    }

    fn go(&mut self, target: &Target, prog: &Program) -> Result<(), Halt> {
        let Some(code) = prog.codes.get(target.code as usize) else {
            return Ok(());
        };
        let mut inst = Ptr::default();
        if let Some((_, goal)) = &target.inst {
            match self.follow(goal, prog)? {
                Some(p) => inst = Ptr { ty: code.inst, ..p },
                None => return Ok(()),
            }
        }
        let first = self.refs.len();
        // Worked out while the frame is still that of the one who calls.
        self.refs.resize(first + code.refs as usize, None);
        for (n, goal) in &target.refs {
            let p = self.follow(goal, prog)?;
            if let Some(r) = self.refs.get_mut(first + *n as usize) {
                *r = p;
            }
        }
        let mine = self.f;
        let top = self.top;
        let callee = Frame {
            code: target.code,
            inst,
            local: top,
            refs: first,
            regs: self.regs.len(),
            shown: self.shown.len(),
            watched: self.watch.code == Some(target.code),
            good: true,
            eno: true,
            net: 0,
            line: 0,
        };
        self.top = top + code.frame;
        let way = Way {
            caller: mine.code,
            net: target.net,
            site: target.site,
            inst,
        };
        let eno = self.run(callee, way, prog)?;
        self.f = mine;
        self.f.good &= eno;
        self.top = top;
        self.refs.truncate(first);
        Ok(())
    }
}
