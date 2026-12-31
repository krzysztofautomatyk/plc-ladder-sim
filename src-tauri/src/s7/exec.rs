//! Runs a program: one scan after the other, always to an end, never with a panic.

mod access;
mod carry;
mod convert;
mod cycle;
mod eval;
mod kinds;
mod run;

pub use carry::Carried;
pub use convert::*;
pub use kinds::*;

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
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// Rounds of loops, jumps and calls that one scan may take.
const FUEL: u64 = 20_000_000;

pub(super) const DEPTH: u32 = 48;

/// Calls of the watched block that are kept apart.
const PLACES: usize = 2000;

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

/// When the cyclic blocks run for the first time: after their period, not at once.
fn first_due(program: &Program) -> Vec<i64> {
    let all = program.cyclic.iter();
    all.map(|c| c.period_ms.max(1) + c.offset_ms).collect()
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
    /// This scan has had its time once more.
    longer: bool,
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
            longer: false,
            now: 0,
            scans: 0,
            clock,
            zone,
            cycle: 10,
            due: first_due(&program),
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
        self.due = first_due(&self.program);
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

    /// An error of the program: without an organization block for it a S7-1500 stops.
    #[inline(never)]
    pub(super) fn wrong(&mut self, kind: &str, text: impl Into<String>) -> Ran<V> {
        let Some(ob) = self.program.error_ob else {
            let small = self.program.small;
            self.event(kind, text.into(), !small);
            self.f.good = false;
            // STEP 7: a S7-1200 has no OB 121 and stays in RUN.
            return if small { Ok(V::None) } else { Err(Halt) };
        };
        self.event(kind, text.into(), false);
        self.f.good = false;
        // An error in the block for errors has no block of its own.
        if !self.erring && self.depth < DEPTH {
            self.erring = true;
            let done = self.aside(ob);
            self.erring = false;
            done?;
        }
        Ok(V::None)
    }

    /// Runs an organization block in the middle of another block, which then goes on.
    fn aside(&mut self, ob: u32) -> Ran<()> {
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
        let done = self.call(&call, &prog).map(|_| ());
        (self.f, self.stl, self.top) = (mine, stl, top);
        done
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
            None => self.late(),
        }
    }

    /// The scan takes too long. STEP 7: OB 80 is called and the scan gets its time once more;
    /// the second time in a scan, or without OB 80, the CPU stops.
    #[inline(never)]
    fn late(&mut self) -> Ran<()> {
        let ob = self.program.time_ob.filter(|_| self.depth < DEPTH);
        let Some(ob) = ob.filter(|_| !std::mem::replace(&mut self.longer, true)) else {
            return self.halt("time", "");
        };
        self.event("time", String::new(), false);
        self.fuel = FUEL;
        self.aside(ob)
    }
}
