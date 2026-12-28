//! Runs a program: one scan after the other, always to an end, never with a panic.

mod functions;
mod moves;
mod sequence;
mod system;

use super::ir::*;
use super::mem::{Mem, STACK};
use super::scl::Op;
use super::seq::{Sequencer, Step};
use super::stl::State;
use super::types::{Elem, Ty};
use super::value::{self, moment, nanos, wrap, Ptr, DAY_MS, V};
use chrono::{NaiveTime, Timelike};
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// Rounds of loops, jumps and calls that one scan may take.
const FUEL: u64 = 20_000_000;
pub(super) const DEPTH: u32 = 48;
/// Calls of the watched block that are kept apart.
const PLACES: usize = 2000;

/// Instructions with an instance that the simulator really runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Ton,
    Tof,
    Tp,
    Tonr,
    Ctu,
    Ctd,
    Ctud,
    Rise,
    Fall,
    Estop,
    Feedback,
    Door,
    TwoHand,
    TwoOfTwo,
    Confirm,
    Nothing,
}

/// What is asked of an old counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Set,
    Up,
    Down,
    Reset,
}

impl System {
    const ALL: [(&'static str, System); 17] = [
        ("TON", System::Ton),
        ("TOF", System::Tof),
        ("TP", System::Tp),
        ("TONR", System::Tonr),
        ("CTU", System::Ctu),
        ("CTD", System::Ctd),
        ("CTUD", System::Ctud),
        ("R_TRIG", System::Rise),
        ("F_TRIG", System::Fall),
        ("ESTOP1", System::Estop),
        ("FDBACK", System::Feedback),
        ("SFDOOR", System::Door),
        ("TWO_HAND", System::TwoHand),
        ("TWO_H_EN", System::TwoHand),
        ("ACK_OP", System::Confirm),
        ("EV1oo2DI", System::TwoOfTwo),
        ("ACK_GL", System::Nothing),
    ];

    pub fn by_name(name: &str) -> Option<System> {
        Self::ALL
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, s)| *s)
    }

    pub fn is_timer(self) -> bool {
        matches!(self, Self::Ton | Self::Tof | Self::Tp | Self::Tonr)
    }

    fn by_number(n: i64) -> Option<System> {
        Self::ALL.iter().map(|(_, s)| *s).find(|s| *s as i64 == n)
    }
}

/// Why the CPU has stopped, or an error that an organization block has taken.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Event {
    /// `index`, `pointer`, `block`, `depth`, `time`, `structure`, `start` or `stop`.
    pub kind: String,
    pub text: String,
    pub block: String,
    pub item: usize,
    pub network: u32,
    pub line: u32,
    pub at_ms: i64,
    pub stopped: bool,
    pub times: u32,
}

/// Ends the scan.
#[derive(Debug, Clone, PartialEq)]
pub struct Halt;

type Ran<X> = Result<X, Halt>;

/// The memory with its start values.
pub fn memory(program: &Program) -> Mem {
    // Inputs, outputs and markers have 32 KB each in the biggest CPU.
    let own = [
        vec![0; 32768],
        vec![0; 32768],
        vec![0; 65536],
        vec![0; STACK],
    ];
    let blocks = program.blocks.iter().map(|b| b.bytes.as_slice());
    Mem::new(own.iter().map(Vec::as_slice).chain(blocks))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Flow {
    Next,
    Exit,
    Continue,
    Return,
    Jump(u32),
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Frame {
    pub(super) code: u32,
    pub(super) inst: Ptr,
    /// Bits from the begin of the stack.
    pub(super) local: u32,
    pub(super) refs: usize,
    pub(super) regs: usize,
    pub(super) shown: usize,
    /// Somebody looks at this block.
    pub(super) watched: bool,
    pub(super) good: bool,
    pub(super) eno: bool,
    pub(super) net: u32,
    pub(super) line: u32,
}

/// A counter of STEP 7: 0 to 999, with the inputs of the call before.
#[derive(Debug, Clone, Copy, Default)]
struct OldCounter {
    value: i64,
    up: bool,
    down: bool,
    set: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct OldTimer {
    kind: i64,
    begin: i64,
    span: i64,
    runs: bool,
    done: bool,
    was: bool,
}

/// One way in which the watched block is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Way {
    pub caller: u32,
    pub net: u32,
    pub site: u32,
    pub inst: Ptr,
}

/// What the watched block has left behind when it ran last.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub scan: u64,
    pub regs: Vec<V>,
    /// Registers from [`SHOWN`] on.
    pub shown: Vec<V>,
}

#[derive(Debug, Clone, Default)]
pub struct Watch {
    pub code: Option<u32>,
    pub ways: BTreeMap<Way, Seen>,
}

#[derive(Debug, Clone)]
pub struct Force {
    pub at: Ptr,
    pub elem: Elem,
    pub value: V,
}

pub struct Cpu {
    pub program: Arc<Program>,
    pub mem: Mem,
    pub(super) top: u32,
    pub(super) refs: Vec<Option<Ptr>>,
    pub(super) regs: Vec<V>,
    pub(super) shown: Vec<V>,
    pub(super) f: Frame,
    pub(super) depth: u32,
    fuel: u64,
    pub stl: State,
    old: Vec<OldTimer>,
    counts: Vec<OldCounter>,
    /// What sequences remember, by the place of their instance.
    marks: BTreeMap<(u32, u32), sequence::Marks>,
    /// The organization block for errors runs.
    erring: bool,
    /// Milliseconds since the start, in steps of whole scans.
    pub now: i64,
    pub scans: u64,
    /// Nanoseconds since 1970 when the clock began to run.
    pub clock: i64,
    pub zone: i64,
    pub cycle: i64,
    due: Vec<i64>,
    begun: bool,
    pub watch: Watch,
    pub forces: BTreeMap<String, Force>,
    pub events: VecDeque<Event>,
    pub halted: bool,
    /// Goes the long way, which the short one is measured by.
    #[cfg(test)]
    pub plain: bool,
    /// Runs every scan both ways and compares what comes out.
    #[cfg(test)]
    pub twice: bool,
}

/// A saved state of the memory, to go back to.
#[derive(Clone)]
pub struct Saved {
    mem: Mem,
    old: Vec<OldTimer>,
    counts: Vec<OldCounter>,
    marks: BTreeMap<(u32, u32), sequence::Marks>,
    now: i64,
    due: Vec<i64>,
    begun: bool,
    scans: u64,
}

pub fn cast(v: &V, from: Elem, to: Elem) -> V {
    use Elem::*;
    if from == to {
        return v.clone();
    }
    match (from, to) {
        // The lowest bit decides, and not whether there is any.
        (f, Bool) if !f.float() => V::B(v.int() & 1 == 1),
        (_, Bool) => V::B(v.bool()),
        (f, t) if f.float() && t.float() => V::F(if t == Real {
            f64::from(v.float() as f32)
        } else {
            v.float()
        }),
        // The bits stay as they are.
        (Real, t) if t.pattern() => V::I(wrap(i64::from((v.float() as f32).to_bits()), t)),
        (LReal, t) if t.pattern() => V::I(wrap(v.float().to_bits() as i64, t)),
        (f, Real) if f.pattern() => V::F(f64::from(f32::from_bits(v.int() as u32))),
        (f, LReal) if f.pattern() => V::F(f64::from_bits(v.int() as u64)),
        (f, _) if f.float() => V::I(wrap(v.float().round_ties_even() as i64, to)),
        (ULInt, t) if t.float() => V::F(v.int() as u64 as f64),
        (_, t) if t.float() => V::F(if t == Real {
            f64::from(v.int() as f32)
        } else {
            v.int() as f64
        }),
        (LTime, Time | S5Time) | (LTod, Tod) => V::I(wrap(v.int() / 1_000_000, to)),
        (Time | S5Time, LTime) | (Tod, LTod) => V::I(v.int().saturating_mul(1_000_000)),
        (Tod, LTime) => V::I(v.int().saturating_mul(1_000_000)),
        (LTod, Time) => V::I(v.int() / 1_000_000),
        (Dt, Ldt) | (Ldt, Dt) => v.clone(),
        (Dt | Ldt, Tod | LTod) => {
            let ns = v.int().rem_euclid(DAY_MS * 1_000_000);
            V::I(if to == Tod { ns / 1_000_000 } else { ns })
        }
        (Dt | Ldt, Date) => V::I((v.int().div_euclid(DAY_MS * 1_000_000) - 7305).max(0)),
        (Date, Dt | Ldt) => V::I((v.int() + 7305).saturating_mul(DAY_MS * 1_000_000)),
        // As the word in memory: with its base and three digits.
        (S5Time, t) if t.pattern() => V::I(i64::from(value::s5_word(v.int()))),
        (f, S5Time) if f.pattern() => V::I(value::s5_ms(v.int() as u16)),
        (LTod, Ldt) | (LTime, Ldt) => v.clone(),
        _ => V::I(wrap(v.int(), to)),
    }
}

impl Cpu {
    pub fn new(program: Arc<Program>, clock: i64, zone: i64) -> Self {
        let mut out = Self {
            mem: Mem::default(),
            top: 0,
            refs: vec![],
            regs: vec![],
            shown: vec![],
            f: Frame::default(),
            depth: 0,
            fuel: 0,
            stl: State::default(),
            old: vec![OldTimer::default(); 2048],
            counts: vec![OldCounter::default(); 2048],
            marks: BTreeMap::new(),
            erring: false,
            now: 0,
            scans: 0,
            clock,
            zone,
            cycle: 10,
            due: vec![0; program.cyclic.len()],
            begun: false,
            watch: Watch::default(),
            forces: BTreeMap::new(),
            events: VecDeque::new(),
            halted: false,
            #[cfg(test)]
            plain: false,
            #[cfg(test)]
            twice: true,
            program,
        };
        out.fresh(false);
        out
    }

    /// Start values into the memory; what is retentive can stay.
    pub fn fresh(&mut self, warm: bool) {
        let before = std::mem::take(&mut self.mem);
        self.mem = memory(&self.program);
        if warm {
            if let (Some(now), Some(old)) = (
                self.mem.get_mut(INPUTS as usize),
                before.get(INPUTS as usize),
            ) {
                now.copy_from_slice(old);
            }
            for (i, block) in self.program.blocks.iter().enumerate() {
                let area = BLOCKS as usize + i;
                let (Some(now), Some(old)) = (self.mem.get_mut(area), before.get(area)) else {
                    continue;
                };
                for (bit, bits) in &block.retain {
                    copy_bits(old, *bit, now, *bit, *bits);
                }
            }
        }
        self.old.fill(OldTimer::default());
        self.counts.fill(OldCounter::default());
        self.marks.clear();
        self.now = 0;
        self.scans = 0;
        self.due.fill(0);
        self.begun = false;
        self.halted = false;
        self.watch.ways.clear();
    }

    pub fn save(&self) -> Saved {
        Saved {
            mem: self.mem.clone(),
            old: self.old.clone(),
            counts: self.counts.clone(),
            marks: self.marks.clone(),
            now: self.now,
            due: self.due.clone(),
            begun: self.begun,
            scans: self.scans,
        }
    }

    pub fn restore(&mut self, saved: &Saved) {
        // Another program has other blocks.
        if saved.mem.len() != self.mem.len() {
            return;
        }
        self.mem.clone_from(&saved.mem);
        self.old.clone_from(&saved.old);
        self.counts.clone_from(&saved.counts);
        self.marks.clone_from(&saved.marks);
        self.now = saved.now;
        self.due.clone_from(&saved.due);
        self.begun = saved.begun;
        self.scans = saved.scans;
        self.halted = false;
        self.watch.ways.clear();
    }

    // -----------------------------------------------------------------------
    // Events
    // -----------------------------------------------------------------------

    pub fn event(&mut self, kind: &str, text: String, stopped: bool) {
        let code = self.program.codes.get(self.f.code as usize);
        let inside = self.depth > 0;
        let event = Event {
            kind: kind.into(),
            text,
            block: code
                .filter(|_| inside)
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            item: code.filter(|_| inside).map_or(0, |c| c.item),
            network: if inside { self.f.net } else { 0 },
            line: if inside { self.f.line } else { 0 },
            at_ms: self.now,
            stopped,
            times: 1,
        };
        // The same error in every scan is one entry.
        let same = self.events.iter_mut().find(|e| {
            (&e.kind, &e.text, e.item, e.network, e.line, e.stopped)
                == (
                    &event.kind,
                    &event.text,
                    event.item,
                    event.network,
                    event.line,
                    event.stopped,
                )
        });
        if let Some(same) = same {
            same.times = same.times.saturating_add(1);
            same.at_ms = event.at_ms;
            return;
        }
        if self.events.len() >= 200 {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    /// An error of the program: without an organization block for it the CPU stops.
    #[inline(never)]
    pub(super) fn wrong(&mut self, kind: &str, text: impl Into<String>) -> Ran<V> {
        let Some(ob) = self.program.error_ob else {
            self.event(kind, text.into(), true);
            self.f.good = false;
            return Err(Halt);
        };
        self.event(kind, text.into(), false);
        self.f.good = false;
        // An error in the block for errors has no block of its own.
        if !self.erring && self.depth < DEPTH {
            self.erring = true;
            let call = Call {
                code: ob,
                site: 0,
                net: 0,
                inst: None,
                ins: vec![],
                outs: vec![],
                ret: None,
            };
            let (mine, stl) = (self.f, std::mem::take(&mut self.stl));
            // Behind everything that the block that failed has on the stack.
            let top = self.top;
            self.top += 1 << 16;
            let prog = Arc::clone(&self.program);
            let done = self.call(&call, &prog);
            (self.f, self.stl, self.top) = (mine, stl, top);
            self.erring = false;
            done?;
        }
        Ok(V::None)
    }

    pub(super) fn halt<X>(&mut self, kind: &str, text: impl Into<String>) -> Ran<X> {
        self.event(kind, text.into(), true);
        Err(Halt)
    }

    pub fn burn(&mut self) -> Ran<()> {
        match self.fuel.checked_sub(1) {
            Some(rest) => {
                self.fuel = rest;
                Ok(())
            }
            None => self.halt("time", ""),
        }
    }

    // -----------------------------------------------------------------------
    // Places
    // -----------------------------------------------------------------------

    #[inline(never)]
    fn ptr(&mut self, p: &Place, prog: &Program) -> Ran<Option<Ptr>> {
        let mut open = None;
        let base = match &p.base {
            Base::Area(area) => Ptr {
                area: *area,
                bit: 0,
                ty: 0,
            },
            Base::Local => Ptr {
                area: LOCALS,
                bit: self.f.local,
                ty: 0,
            },
            Base::Inst => self.f.inst,
            Base::Ref(n) => match self.refs.get(self.f.refs + *n as usize).copied().flatten() {
                Some(at) => {
                    open = Some(at.ty);
                    at
                }
                None => {
                    self.wrong("pointer", "")?;
                    return Ok(None);
                }
            },
            Base::Opened(second) => match self.stl.opened(*second) {
                Some(area) => Ptr {
                    area,
                    bit: 0,
                    ty: 0,
                },
                None => {
                    self.wrong("block", "DB0")?;
                    return Ok(None);
                }
            },
            Base::Far(far) => {
                let raw = match &far.from {
                    Ok(second) => self.stl.address(*second),
                    Err(e) => self.eval(e, prog)?.int() as u32,
                };
                // Sixteen bits of a word are a pointer too, in the double word.
                let bit = raw & 0x00FF_FFFF;
                let area = match (far.area, raw >> 24) {
                    ('L', _) | (' ', 0x86 | 0x87) => Some(LOCALS),
                    ('I', _) | (' ', 0x81) => Some(INPUTS),
                    ('Q', _) | (' ', 0x82) => Some(OUTPUTS),
                    ('M', _) | (' ', 0x83) => Some(MARKERS),
                    ('D', _) | (' ', 0x84) => self.stl.opened(false),
                    ('N', _) | (' ', 0x85) => self.stl.opened(true),
                    _ => None,
                };
                match area {
                    Some(LOCALS) => Ptr {
                        area: LOCALS,
                        bit: self.f.local + far.temps + bit,
                        ty: 0,
                    },
                    Some(area) => Ptr { area, bit, ty: 0 },
                    None => {
                        self.wrong("pointer", format!("16#{raw:08X}"))?;
                        return Ok(None);
                    }
                }
            }
            Base::Number(e) => {
                let n = self.eval(e, prog)?.int();
                let area = u32::try_from(n).ok().and_then(|n| prog.db_numbers.get(&n));
                match area {
                    Some(area) => Ptr {
                        area: *area,
                        bit: 0,
                        ty: 0,
                    },
                    None => {
                        self.wrong("block", format!("DB{n}"))?;
                        return Ok(None);
                    }
                }
            }
        };
        let mut bit = base.bit.wrapping_add(p.bit);
        for idx in &p.idx {
            let n = self.eval(&idx.e, prog)?.int();
            let (mut low, mut high) = (idx.low, idx.high);
            if idx.open {
                if let Some(Ty::Array { dims, .. }) = open.map(|ty| &prog.types.info(ty).ty) {
                    (low, high) = dims.first().copied().unwrap_or((0, 0));
                }
            }
            if n < low || n > high {
                self.wrong("index", format!("[{n}] {low}..{high}"))?;
                return Ok(None);
            }
            bit = bit.wrapping_add(((n - low) as u32).wrapping_mul(idx.stride));
        }
        Ok(Some(Ptr {
            area: base.area,
            bit,
            ty: open.unwrap_or(0),
        }))
    }

    pub fn read(&self, at: Ptr, elem: Elem) -> Option<V> {
        value::load(self.mem.get(at.area as usize)?, at.bit, elem)
    }

    pub fn write(&mut self, at: Ptr, elem: Elem, v: &V) -> Option<()> {
        value::store(self.mem.get_mut(at.area as usize)?, at.bit, elem, v)
    }

    fn bit(&self, at: Ptr, off: u32) -> bool {
        self.read(
            Ptr {
                bit: at.bit + off,
                ..at
            },
            Elem::Bool,
        )
        .is_some_and(|v| v.bool())
    }

    fn set_bit(&mut self, at: Ptr, off: u32, on: bool) {
        self.write(
            Ptr {
                bit: at.bit + off,
                ..at
            },
            Elem::Bool,
            &V::B(on),
        );
    }

    /// Room for characters behind a pointer; a parameter `String` takes that of its operand.
    fn text_room(&self, p: &Place, at: Ptr, max: u32, prog: &Program) -> u32 {
        match (&p.base, &prog.types.info(at.ty).ty) {
            (Base::Ref(_), Ty::Text { max, .. }) if p.bit == 0 && p.idx.is_empty() => *max,
            _ => max,
        }
    }

    pub fn copy(&mut self, from: Ptr, to: Ptr, bits: u32) -> Option<()> {
        if from.bit.is_multiple_of(8) && to.bit.is_multiple_of(8) && bits.is_multiple_of(8) {
            let place = |p: Ptr| (p.area as usize, (p.bit / 8) as usize);
            return self.mem.copy(place(from), place(to), (bits / 8) as usize);
        }
        // Through a copy of the part, because the two can overlap.
        let first = (from.bit / 8) as usize;
        let last = first + (bits as usize).div_ceil(8) + 1;
        let area = self.mem.get(from.area as usize)?;
        let part = area.get(first..last.min(area.len()))?.to_vec();
        copy_bits(
            &part,
            from.bit % 8,
            self.mem.get_mut(to.area as usize)?,
            to.bit,
            bits,
        )
    }

    /// Where the temporary variables and parameters of the block that runs begin.
    pub fn frame_begin(&self) -> u32 {
        self.f.local
    }

    pub fn set_reg(&mut self, reg: u32, v: V) {
        if reg < SHOWN && reg & SLOT != 0 {
            let at = Ptr {
                area: LOCALS,
                bit: self.f.local + (reg & (WIDE - 1)),
                ty: 0,
            };
            let elem = if reg & WIDE != 0 {
                Elem::DWord
            } else {
                Elem::Bool
            };
            self.write(at, elem, &v);
            return;
        }
        let held = match reg.checked_sub(SHOWN) {
            Some(shown) => self.shown.get_mut(self.f.shown + shown as usize),
            None => self.regs.get_mut(self.f.regs + reg as usize),
        };
        if let Some(r) = held {
            *r = v;
        }
    }

    pub fn set_line(&mut self, net: u32, line: u32) {
        (self.f.net, self.f.line) = (net, line);
    }

    fn spot(&self, spot: Spot) -> Ptr {
        match spot {
            Spot::Area(area, bit) => Ptr { area, bit, ty: 0 },
            Spot::Local(bit) => Ptr {
                area: LOCALS,
                bit: self.f.local + bit,
                ty: 0,
            },
            Spot::Inst(bit) => Ptr {
                bit: self.f.inst.bit + bit,
                ..self.f.inst
            },
        }
    }

    // -----------------------------------------------------------------------
    // Values
    // -----------------------------------------------------------------------

    /// Most values are a constant, a variable or a register, and need no more than this.
    #[inline]
    pub fn eval(&mut self, e: &E, prog: &Program) -> Ran<V> {
        match e {
            E::Const(v) => Ok(v.clone()),
            E::At(spot, elem) => match self.read(self.spot(*spot), *elem) {
                Some(v) => Ok(v),
                None => self.outside(*spot),
            },
            E::Reg(reg) => Ok(self
                .regs
                .get(self.f.regs + *reg as usize)
                .cloned()
                .unwrap_or_default()),
            E::Keep(_, inner) if !self.f.watched => self.eval_more(inner, prog),
            _ => self.eval_more(e, prog),
        }
    }

    /// The same for a bit, without a value around it.
    pub(super) fn test(&mut self, e: &E, prog: &Program) -> Ran<bool> {
        match e {
            E::Const(v) => Ok(v.bool()),
            E::Reg(reg) => Ok(self
                .regs
                .get(self.f.regs + *reg as usize)
                .is_some_and(V::bool)),
            E::At(spot, Elem::Bool) => {
                let at = self.spot(*spot);
                let byte = self
                    .mem
                    .get(at.area as usize)
                    .and_then(|m| m.get((at.bit / 8) as usize));
                match byte {
                    Some(byte) => Ok(byte >> (at.bit % 8) & 1 == 1),
                    None => self.outside(*spot).map(|_| false),
                }
            }
            E::Keep(_, inner) if !self.f.watched => self.test(inner, prog),
            E::Not(inner) => Ok(!self.test(inner, prog)?),
            // All of them are worked out: one can have a memory of its own.
            E::All(all) => {
                let mut out = true;
                for e in all {
                    out &= self.test(e, prog)?;
                }
                Ok(out)
            }
            E::Any(all) => {
                let mut out = false;
                for e in all {
                    out |= self.test(e, prog)?;
                }
                Ok(out)
            }
            _ => Ok(self.eval_more(e, prog)?.bool()),
        }
    }

    #[cold]
    #[inline(never)]
    fn outside(&mut self, spot: Spot) -> Ran<V> {
        let at = self.spot(spot);
        self.wrong("pointer", format!("{}.{}", at.bit / 8, at.bit % 8))
    }

    fn eval_more(&mut self, e: &E, prog: &Program) -> Ran<V> {
        Ok(match e {
            E::Const(_) | E::At(..) | E::Reg(_) => self.eval(e, prog)?,
            E::Not(_) | E::All(_) | E::Any(_) => V::B(self.test(e, prog)?),
            E::Load(place, elem) => match self.ptr(place, prog)? {
                Some(at) => match self.read(at, *elem) {
                    Some(v) => v,
                    None => self.wrong("pointer", format!("{}.{}", at.bit / 8, at.bit % 8))?,
                },
                None => V::None,
            },
            E::Text(place, max, wide) => match self.ptr(place, prog)? {
                Some(at) => {
                    let max = self.text_room(place, at, *max, prog);
                    let area = self.mem.get(at.area as usize);
                    match area.and_then(|m| value::load_text(m, at.bit, max, *wide)) {
                        Some(text) => V::S(text),
                        None => self.wrong("pointer", "")?,
                    }
                }
                None => V::None,
            },
            E::Addr(place, ty) => match self.ptr(place, prog)? {
                Some(mut at) => {
                    let whole = matches!(place.base, Base::Ref(_))
                        && place.bit == 0
                        && place.idx.is_empty();
                    if !(whole && at.ty != 0) {
                        at.ty = *ty;
                    }
                    V::P(at)
                }
                None => V::None,
            },
            E::Keep(reg, inner) => {
                let v = self.eval(inner, prog)?;
                if self.f.watched {
                    self.set_reg(*reg, v.clone());
                }
                v
            }
            E::Inv(elem, inner) => V::I(wrap(!self.eval(inner, prog)?.int(), *elem)),
            E::Odd(all) => {
                let mut out = false;
                for e in all {
                    out ^= self.test(e, prog)?;
                }
                V::B(out)
            }
            E::Bin(op, elem, a, b) => {
                let (a, b) = (self.eval(a, prog)?, self.eval(b, prog)?);
                self.binary(*op, *elem, &a, &b)
            }
            E::Same(equal, a, b) => {
                let (a, b) = (self.eval(a, prog)?, self.eval(b, prog)?);
                let bytes = |p: Ptr| {
                    let (at, n) = (
                        (p.bit / 8) as usize,
                        prog.types.info(p.ty).bits.div_ceil(8) as usize,
                    );
                    self.mem.get(p.area as usize)?.get(at..at + n)
                };
                let same = match (a.ptr().and_then(bytes), b.ptr().and_then(bytes)) {
                    (Some(x), Some(y)) => x == y,
                    _ => false,
                };
                V::B(same == *equal)
            }
            E::Cast(from, to, inner) => {
                let v = self.eval(inner, prog)?;
                let out = cast(&v, *from, *to);
                // A number that has no room in its new type is reported at ENO.
                let numbers = !from.pattern()
                    && !to.pattern()
                    && !from.float()
                    && !to.float()
                    && to.integer();
                if numbers && out.int() != v.int()
                    || from.float() && to.integer() && !fits(v.float(), *to)
                {
                    self.f.good = false;
                }
                out
            }
            E::Good => V::B(self.f.good),
            E::Fun(f, elem, args) => {
                let mut all = Vec::with_capacity(args.len());
                for e in args {
                    all.push(self.eval(e, prog)?);
                }
                self.fun(*f, *elem, &all, prog)?
            }
            E::Call(call) => self.call(call, prog)?,
        })
    }

    #[inline(never)]
    fn binary(&mut self, op: Op, elem: Elem, a: &V, b: &V) -> V {
        use std::cmp::Ordering::*;
        let order = |o: Option<std::cmp::Ordering>| {
            V::B(match op {
                Op::Eq => o == Some(Equal),
                Op::Ne => o != Some(Equal),
                Op::Lt => o == Some(Less),
                Op::Le => matches!(o, Some(Less | Equal)),
                Op::Gt => o == Some(Greater),
                _ => matches!(o, Some(Greater | Equal)),
            })
        };
        let compares = matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge);
        if let (V::S(x), V::S(y)) = (a, b) {
            return order(Some(x.cmp(y)));
        }
        if elem.float() {
            let (x, y) = (a.float(), b.float());
            if compares {
                return order(x.partial_cmp(&y));
            }
            let out = match op {
                Op::Add => x + y,
                Op::Sub => x - y,
                Op::Mul => x * y,
                Op::Div => x / y,
                Op::Mod => x % y,
                Op::Pow => x.powf(y),
                _ => 0.0,
            };
            let out = if elem == Elem::Real {
                f64::from(out as f32)
            } else {
                out
            };
            self.f.good &= out.is_finite();
            return V::F(out);
        }
        let (x, y) = (a.int(), b.int());
        let long = matches!(elem, Elem::ULInt | Elem::LWord);
        if compares {
            return order(Some(if long {
                (x as u64).cmp(&(y as u64))
            } else {
                x.cmp(&y)
            }));
        }
        let exact = match op {
            Op::Add => x.checked_add(y),
            Op::Sub => x.checked_sub(y),
            Op::Mul => x.checked_mul(y),
            // The result of a division by zero is zero, and ENO says so.
            Op::Div if long => (x as u64).checked_div(y as u64).map(|n| n as i64),
            Op::Mod if long => (x as u64).checked_rem(y as u64).map(|n| n as i64),
            Op::Div => x.checked_div(y),
            Op::Mod => x.checked_rem(y),
            Op::And => Some(x & y),
            Op::Or => Some(x | y),
            Op::Xor => Some(x ^ y),
            _ => Some(0),
        };
        let out = exact.unwrap_or_else(|| match op {
            Op::Add => x.wrapping_add(y),
            Op::Sub => x.wrapping_sub(y),
            Op::Mul => x.wrapping_mul(y),
            _ => 0,
        });
        let kept = wrap(out, elem);
        self.f.good &= exact == Some(kept) || long && matches!(op, Op::And | Op::Or | Op::Xor);
        V::I(kept)
    }

    /// Nanoseconds since 1970 on the clock of the CPU.
    pub fn time(&self) -> i64 {
        self.clock
            .saturating_add(self.now.saturating_mul(1_000_000))
    }

    // -----------------------------------------------------------------------
    // Statements
    // -----------------------------------------------------------------------

    fn block(&mut self, body: &[S], prog: &Program) -> Ran<Flow> {
        for s in body {
            match self.step(s, prog)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    pub fn list(&mut self, body: &[S], prog: &Program) -> Ran<()> {
        self.block(body, prog).map(|_| ())
    }

    #[inline]
    pub(super) fn step(&mut self, s: &S, prog: &Program) -> Ran<Flow> {
        match s {
            S::Line(net, line) => self.set_line(*net, *line),
            S::Reg(reg, _) if *reg >= SHOWN && !self.f.watched => {}
            _ => return self.step_more(s, prog),
        }
        Ok(Flow::Next)
    }

    fn step_more(&mut self, s: &S, prog: &Program) -> Ran<Flow> {
        match s {
            S::Line(net, line) => self.set_line(*net, *line),
            S::Set(place, elem, e) => {
                let v = self.eval(e, prog)?;
                if let Some(at) = self.ptr(place, prog)? {
                    if self.write(at, *elem, &v).is_none() {
                        self.wrong("pointer", format!("{}.{}", at.bit / 8, at.bit % 8))?;
                    }
                }
            }
            S::SetText(place, max, wide, e) => {
                let text = self.eval(e, prog)?.text();
                if let Some(at) = self.ptr(place, prog)? {
                    let max = self.text_room(place, at, *max, prog);
                    let area = self.mem.get_mut(at.area as usize);
                    match area.and_then(|m| value::store_text(m, at.bit, max, *wide, &text)) {
                        Some(whole) => self.f.good &= whole,
                        None => {
                            self.wrong("pointer", "")?;
                        }
                    }
                }
            }
            S::Copy(place, bits, e) => {
                let from = self.eval(e, prog)?.ptr();
                if let (Some(from), Some(to)) = (from, self.ptr(place, prog)?) {
                    if self.copy(from, to, *bits).is_none() {
                        self.wrong("pointer", "")?;
                    }
                }
            }
            S::Put(spot, Elem::Bool, e) => {
                let on = self.test(e, prog)?;
                let at = self.spot(*spot);
                let byte = self
                    .mem
                    .get_mut(at.area as usize)
                    .and_then(|m| m.get_mut((at.bit / 8) as usize));
                let mask = 1u8 << (at.bit % 8);
                match byte {
                    Some(byte) => *byte = if on { *byte | mask } else { *byte & !mask },
                    None => {
                        self.outside(*spot)?;
                    }
                }
            }
            S::Put(spot, elem, e) => {
                let v = self.eval(e, prog)?;
                let at = self.spot(*spot);
                if self.write(at, *elem, &v).is_none() {
                    self.outside(*spot)?;
                }
            }
            S::Reg(reg, e) => {
                let v = self.eval(e, prog)?;
                self.set_reg(*reg, v);
            }
            S::Eval(e) => {
                self.eval(e, prog)?;
            }
            S::Fresh => self.f.good = true,
            S::If(ways, or) => {
                for (when, body) in ways {
                    if self.test(when, prog)? {
                        return self.block(body, prog);
                    }
                }
                return self.block(or, prog);
            }
            S::Case(of, ways, or) => {
                let n = self.eval(of, prog)?.int();
                let fits = |r: &(i64, i64)| (r.0..=r.1).contains(&n);
                let way = ways.iter().find(|(ranges, _)| ranges.iter().any(fits));
                return self.block(way.map_or(or, |(_, body)| body), prog);
            }
            S::For(f) => {
                let For {
                    var,
                    elem,
                    from,
                    to,
                    by,
                    body,
                } = f.as_ref();
                let from = self.eval(from, prog)?.int();
                let to = self.eval(to, prog)?.int();
                let by = self.eval(by, prog)?.int();
                let Some(at) = self.ptr(var, prog)? else {
                    return Ok(Flow::Next);
                };
                self.write(at, *elem, &V::I(from));
                loop {
                    let n = self.read(at, *elem).map_or(0, |v| v.int());
                    if by == 0 || (by > 0 && n > to) || (by < 0 && n < to) {
                        break;
                    }
                    self.burn()?;
                    match self.block(body, prog)? {
                        Flow::Next | Flow::Continue => {}
                        Flow::Exit => break,
                        other => return Ok(other),
                    }
                    let n = self.read(at, *elem).map_or(0, |v| v.int());
                    let next = n.saturating_add(by);
                    // At the end of the type there is no next one.
                    if wrap(next, *elem) != next {
                        break;
                    }
                    self.write(at, *elem, &V::I(next));
                }
            }
            S::While(when, body) => {
                while self.eval(when, prog)?.bool() {
                    self.burn()?;
                    match self.block(body, prog)? {
                        Flow::Next | Flow::Continue => {}
                        Flow::Exit => break,
                        other => return Ok(other),
                    }
                }
            }
            S::Repeat(body, until) => loop {
                self.burn()?;
                match self.block(body, prog)? {
                    Flow::Next | Flow::Continue => {}
                    Flow::Exit => break,
                    other => return Ok(other),
                }
                if self.eval(until, prog)?.bool() {
                    break;
                }
            },
            S::Exit => return Ok(Flow::Exit),
            S::Continue => return Ok(Flow::Continue),
            S::Return => return Ok(Flow::Return),
            S::Jump(when, to) => {
                if *to != u32::MAX && self.test(when, prog)? {
                    return Ok(Flow::Jump(*to));
                }
            }
            S::Eno(e) => self.f.eno = self.eval(e, prog)?.bool(),
            S::Sequence(sequence) => self.sequence(sequence, prog)?,
            S::Stl(stl) => {
                if stl.run(self, prog)? {
                    return Ok(Flow::Return);
                }
            }
        }
        Ok(Flow::Next)
    }

    fn slot(&self, slot: Slot, callee: &Frame) -> Ptr {
        match slot {
            Slot::Local(off) => Ptr {
                area: LOCALS,
                bit: callee.local + off,
                ty: 0,
            },
            Slot::Inst(off) => Ptr {
                bit: callee.inst.bit + off,
                ..callee.inst
            },
        }
    }

    #[inline(never)]
    fn call(&mut self, call: &Call, prog: &Program) -> Ran<V> {
        self.burn()?;
        let Some(code) = prog.codes.get(call.code as usize) else {
            return Ok(V::None);
        };
        if self.depth >= DEPTH {
            return self.halt("depth", &code.name);
        }
        let mut inst = Ptr::default();
        if let Some(place) = &call.inst {
            match self.ptr(place, prog)? {
                Some(at) => {
                    inst = Ptr {
                        ty: code.inst,
                        ..at
                    }
                }
                None => return Ok(V::None),
            }
        }
        let before = (self.top, self.refs.len(), self.regs.len());
        let callee = Frame {
            code: call.code,
            inst,
            local: self.top.div_ceil(16) * 16,
            refs: before.1,
            regs: before.2,
            shown: self.shown.len(),
            watched: self.watch.code == Some(call.code),
            good: true,
            eno: true,
            net: 0,
            line: 0,
        };
        self.top = callee.local + code.frame;
        let need = (self.top / 8) as usize + 8;
        if need > STACK {
            return self.halt("depth", &code.name);
        }
        if let Some(stack) = self.mem.get_mut(LOCALS as usize) {
            // A temporary variable begins with zero.
            if let Some(own) = stack.get_mut((callee.local / 8) as usize..need) {
                own.fill(0);
            }
        }
        self.refs.resize(before.1 + code.refs as usize, None);
        for input in &call.ins {
            match input {
                In::El(slot, elem, e) => {
                    let v = self.eval(e, prog)?;
                    self.write(self.slot(*slot, &callee), *elem, &v);
                }
                In::Text(slot, max, wide, e) => {
                    let text = self.eval(e, prog)?.text();
                    let at = self.slot(*slot, &callee);
                    if let Some(area) = self.mem.get_mut(at.area as usize) {
                        value::store_text(area, at.bit, *max, *wide, &text);
                    }
                }
                In::Bits(slot, bits, e) => {
                    if let Some(from) = self.eval(e, prog)?.ptr() {
                        self.copy(from, self.slot(*slot, &callee), *bits);
                    }
                }
                In::Ref(slot, e) => {
                    let at = self.eval(e, prog)?.ptr();
                    if let Some(r) = self.refs.get_mut(before.1 + *slot as usize) {
                        *r = at;
                    }
                }
            }
        }
        let mine = self.f;
        let way = Way {
            caller: mine.code,
            net: call.net,
            site: call.site,
            inst,
        };
        let eno = self.run(callee, way, prog)?;
        self.f = mine;
        let ret = call
            .ret
            .map(|(off, e)| self.read(self.slot(Slot::Local(off), &callee), e));
        for out in &call.outs {
            let v = self
                .read(self.slot(out.from, &callee), out.elem)
                .unwrap_or_default();
            if out.reg < SHOWN && out.reg & SLOT != 0 {
                let bit = self.f.local + (out.reg & (WIDE - 1));
                self.write(
                    Ptr {
                        area: LOCALS,
                        bit,
                        ty: 0,
                    },
                    out.elem,
                    &v,
                );
            } else {
                self.set_reg(out.reg, v);
            }
            self.list(&out.then, prog)?;
        }
        self.top = before.0;
        self.refs.truncate(before.1);
        self.f.good &= eno;
        Ok(ret.flatten().unwrap_or_default())
    }

    /// A block that somebody watches shows every value on its way.
    #[inline]
    fn long(&self, frame: &Frame) -> bool {
        #[cfg(test)]
        if self.plain {
            return true;
        }
        frame.watched
    }

    /// Runs the body of a block; the frame of the one who calls is lost.
    pub(super) fn run(&mut self, frame: Frame, way: Way, prog: &Program) -> Ran<bool> {
        let Some(code) = prog.codes.get(frame.code as usize) else {
            return Ok(true);
        };
        self.f = frame;
        self.depth += 1;
        // Registers of the short way lie in the frame, but for texts.
        let long = self.long(&frame) || !self.reaches(&code.fast, frame.refs);
        let regs = if long || code.texts { code.regs } else { 0 };
        self.regs.resize(frame.regs + regs as usize, V::None);
        if frame.watched {
            self.shown
                .resize(frame.shown + code.shown as usize, V::None);
        }
        let kept = code.stl.then(|| std::mem::take(&mut self.stl));
        if long {
            let mut at = 0usize;
            while let Some(s) = code.body.get(at) {
                match self.step(s, prog)? {
                    Flow::Next => at += 1,
                    Flow::Jump(to) => {
                        self.burn()?;
                        at = to as usize;
                    }
                    Flow::Return => break,
                    // Outside of a loop there is nothing to leave.
                    Flow::Exit | Flow::Continue => at += 1,
                }
            }
        } else {
            self.fast(&code.fast, prog)?;
        }
        if let Some(kept) = kept {
            self.stl = kept;
        }
        if frame.watched {
            let full = self.watch.ways.len() >= PLACES;
            if !full || self.watch.ways.contains_key(&way) {
                let part = |all: &Vec<V>, from: usize| all.get(from..).unwrap_or_default().to_vec();
                let seen = Seen {
                    scan: self.scans,
                    regs: part(&self.regs, frame.regs),
                    shown: part(&self.shown, frame.shown),
                };
                self.watch.ways.insert(way, seen);
            }
        }
        self.regs.truncate(frame.regs);
        self.shown.truncate(frame.shown);
        self.depth -= 1;
        Ok(self.f.eno)
    }

    /// An organization block.
    fn organization(&mut self, code: u32, prog: &Program) -> Ran<()> {
        self.top = 0;
        self.refs.clear();
        self.regs.clear();
        self.shown.clear();
        self.depth = 0;
        self.stl = State::default();
        let Some(ob) = prog.codes.get(code as usize) else {
            return Ok(());
        };
        let frame = Frame {
            code,
            watched: self.watch.code == Some(code),
            good: true,
            eno: true,
            ..Frame::default()
        };
        self.top = ob.frame;
        if let Some(stack) = self.mem.get_mut(LOCALS as usize) {
            let need = (self.top / 8) as usize + 8;
            stack.get_mut(..need).into_iter().for_each(|s| s.fill(0));
        }
        for (what, bit, elem) in &ob.starts {
            let v = match what {
                Start::First => i64::from(if self.scans == 0 { 1 } else { 3 }),
                Start::Cycle => self.cycle,
                Start::Number => i64::from(ob.number),
                Start::Moment => self.time() + self.zone,
            };
            self.write(
                Ptr {
                    area: LOCALS,
                    bit: *bit,
                    ty: 0,
                },
                *elem,
                &V::I(v),
            );
        }
        for p in &ob.params {
            if let (true, How::Slot(slot)) = (p.name.eq_ignore_ascii_case("Initial_Call"), p.how) {
                self.write(self.slot(slot, &frame), Elem::Bool, &V::B(self.scans == 0));
            }
        }
        self.run(
            frame,
            Way {
                caller: u32::MAX,
                net: 0,
                site: 0,
                inst: Ptr::default(),
            },
            prog,
        )
        .map(|_| ())
    }

    fn hold(&mut self) {
        for force in self.forces.values().cloned().collect::<Vec<_>>() {
            self.write(force.at, force.elem, &force.value);
        }
    }

    /// The bytes that the CPU itself writes.
    fn pulse(&mut self, prog: &Program) {
        let mut byte = |at: Option<u32>, value: u8| {
            let markers = self.mem.get_mut(MARKERS as usize);
            if let Some(b) = at.and_then(|at| markers?.get_mut(at as usize)) {
                *b = value;
            }
        };
        let half = [50, 100, 200, 250, 400, 500, 800, 1000];
        let clock = half.iter().enumerate().fold(0u8, |all, (i, h)| {
            all | u8::from(self.now / h % 2 == 0) << i
        });
        byte(prog.clock_byte, clock);
        // First scan, a new state of the diagnostics, always on and always off.
        byte(prog.system_byte, 0b100 | u8::from(self.scans == 0));
    }

    /// One scan. Says whether the CPU goes on.
    pub fn scan(&mut self) -> bool {
        #[cfg(test)]
        if self.twice && !self.plain {
            return self.both();
        }
        self.scan_once()
    }

    #[cfg(test)]
    fn both(&mut self) -> bool {
        let mut other = Cpu::new(Arc::clone(&self.program), self.clock, self.zone);
        other.restore(&self.save());
        (other.plain, other.cycle, other.halted) = (true, self.cycle, self.halted);
        other.forces.clone_from(&self.forces);
        other.events.clone_from(&self.events);
        other.watch.code = self.watch.code;
        let goes = other.scan_once();
        assert_eq!(
            self.scan_once(),
            goes,
            "both ways go on or stop: {:?}",
            self.events
        );
        let place = self.mem.differs(&other.mem).map(|(area, byte)| {
            let at = Ptr {
                area: area as u32,
                bit: byte as u32 * 8,
                ty: 0,
            };
            (super::find::name_of(&self.program, at), area, byte)
        });
        assert_eq!(
            place, None,
            "both ways leave the same memory in scan {}",
            self.scans
        );
        assert_eq!(self.events, other.events);
        assert_eq!((self.clock, self.now), (other.clock, other.now));
        goes
    }

    fn scan_once(&mut self) -> bool {
        if self.halted {
            return false;
        }
        let prog = Arc::clone(&self.program);
        self.fuel = FUEL;
        self.pulse(&prog);
        self.hold();
        if self.round(&prog).is_err() {
            self.halted = true;
            self.depth = 0;
            // The outputs of a stopped CPU are off.
            if let Some(q) = self.mem.get_mut(OUTPUTS as usize) {
                q.fill(0);
            }
            return false;
        }
        self.hold();
        self.scans += 1;
        self.now += self.cycle;
        true
    }

    fn round(&mut self, prog: &Program) -> Ran<()> {
        if !self.begun {
            self.begun = true;
            // Inputs read zero until the first cycle begins.
            let area = INPUTS as usize;
            let inputs = self.mem.get(area).map(<[u8]>::to_vec).unwrap_or_default();
            self.mem.get_mut(area).into_iter().for_each(|m| m.fill(0));
            let mut done = Ok(());
            for ob in &prog.startup {
                done = done.and_then(|()| self.organization(*ob, prog));
            }
            if let Some(m) = self.mem.get_mut(area) {
                m.copy_from_slice(&inputs);
            }
            done?;
        }
        for ob in &prog.main {
            self.organization(*ob, prog)?;
        }
        for (i, cyclic) in prog.cyclic.iter().enumerate() {
            let due = self.due.get(i).copied().unwrap_or_default();
            // More than once if a scan takes longer than the period.
            let period = cyclic.period_ms.max(1);
            let times = if self.now < due {
                0
            } else {
                (self.now - due) / period + 1
            };
            if let Some(d) = self.due.get_mut(i) {
                *d = due + times * period;
            }
            for _ in 0..times.min(200) {
                self.organization(cyclic.code, prog)?;
            }
        }
        Ok(())
    }
}

/// Whether a number has room in a type.
fn fits(x: f64, elem: Elem) -> bool {
    let bits = elem.bits() as i32;
    let (low, high) = match elem.signed() {
        true => (-(2f64.powi(bits - 1)), 2f64.powi(bits - 1)),
        false => (0.0, 2f64.powi(bits)),
    };
    let x = x.round_ties_even();
    x >= low && x < high
}

pub fn copy_bits(from: &[u8], at: u32, to: &mut [u8], goal: u32, bits: u32) -> Option<()> {
    if at.is_multiple_of(8) && goal.is_multiple_of(8) {
        let (a, b, n) = ((at / 8) as usize, (goal / 8) as usize, (bits / 8) as usize);
        to.get_mut(b..b.checked_add(n)?)?
            .copy_from_slice(from.get(a..a.checked_add(n)?)?);
        let done = n as u32 * 8;
        for i in done..bits {
            let v = value::load(from, at + i, Elem::Bool)?;
            value::store(to, goal + i, Elem::Bool, &v)?;
        }
        return Some(());
    }
    for i in 0..bits {
        let v = value::load(from, at + i, Elem::Bool)?;
        value::store(to, goal + i, Elem::Bool, &v)?;
    }
    Some(())
}
