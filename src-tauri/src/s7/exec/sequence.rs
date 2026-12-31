//! How a sequence of GRAPH goes from step to step, after the help of STEP 7 V20: "Input
//! parameters", "Event-dependent actions", "Overview of the settings for GRAPH".

mod actions;

use super::*;
use crate::s7::seq::{Action, Does, Way as Path};

/// What a sequence remembers besides its instance.
#[derive(Debug, Clone, Default)]
pub struct Marks {
    /// The inputs of the call before, for their edges.
    pins: u32,
    mode: Mode,
    /// The step that S_NEXT and S_PREV have chosen in the manual mode.
    chosen: Option<usize>,
    /// Steps that the actions ON and OFF have asked for.
    on: Vec<usize>,
    off: Vec<usize>,
    /// The last S_SEL, and the step that S_NO has shown.
    asked: i64,
    shown: Option<usize>,
    /// `HALT_SQ`, `ZERO_OP` and the switches in `Rules`: each edge turns one over.
    halted: bool,
    zeroed: bool,
    rules: Rules,
}

impl Marks {
    /// The same for a sequence whose steps stand at other places; none is a step that is gone.
    pub(super) fn moved(&self, step: impl Fn(usize) -> Option<usize>) -> Self {
        let all = |steps: &[usize]| steps.iter().filter_map(|i| step(*i)).collect();
        Self {
            chosen: self.chosen.and_then(&step),
            shown: self.shown.and_then(&step),
            on: all(&self.on),
            off: all(&self.off),
            ..self.clone()
        }
    }
}

/// What holds for all steps in a scan.
#[derive(Debug, Clone, Copy, Default)]
struct Rules {
    /// `EN_IL`, `EN_SV`: as if the interlock were fulfilled, as if nothing were disturbed.
    no_interlock: bool,
    no_supervision: bool,
    /// `HALT_TM`: the times of the steps stand still.
    still: bool,
    /// `EN_ACKREQ`; none is as the block has it.
    ack: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Mode {
    #[default]
    Auto,
    /// The transition and T_PUSH, or one of the two.
    Both,
    Either,
    Manual,
}

const EVENTS: [&str; 8] = ["S1", "S0", "L1", "L0", "V1", "V0", "A1", "R1"];

/// The instance and what is asked of it.
#[derive(Clone, Copy)]
struct Seat<'q> {
    q: &'q Sequencer,
    inst: Ptr,
}

impl Seat<'_> {
    fn place(&self, s: &Step, name: &str) -> Option<Ptr> {
        let off = s.bits.fields.get(name)?;
        Some(Ptr {
            bit: self.inst.bit + s.bits.at + off,
            ..self.inst
        })
    }

    fn get(&self, cpu: &Cpu, s: &Step, name: &str) -> bool {
        self.place(s, name).is_some_and(|p| cpu.bit(p, 0))
    }

    fn put(&self, cpu: &mut Cpu, s: &Step, name: &str, on: bool) {
        if let Some(p) = self.place(s, name) {
            cpu.set_bit(p, 0, on);
        }
    }

    fn time(&self, cpu: &Cpu, s: &Step, name: &str) -> i64 {
        let v = self.place(s, name).and_then(|p| cpu.read(p, Elem::DInt));
        v.map_or(0, |v| v.int())
    }

    fn set_time(&self, cpu: &mut Cpu, s: &Step, name: &str, v: i64) {
        if let Some(p) = self.place(s, name) {
            cpu.write(p, Elem::DInt, &V::I(v));
        }
    }

    fn pin(&self, cpu: &Cpu, name: &str) -> bool {
        self.q
            .pins
            .get(name)
            .is_some_and(|o| cpu.bit(self.inst, *o))
    }

    fn out(&self, cpu: &mut Cpu, name: &str, elem: Elem, v: &V) {
        if let Some(o) = self.q.pins.get(name) {
            cpu.write(
                Ptr {
                    bit: self.inst.bit + o,
                    ..self.inst
                },
                elem,
                v,
            );
        }
    }
}

impl Cpu {
    /// The bit that the coil of a condition has written.
    fn met(&self, reg: u32) -> bool {
        match reg & SLOT {
            0 => self
                .regs
                .get(self.f.regs + reg as usize)
                .is_some_and(V::bool),
            _ => {
                let bit = self.f.local + (reg & (WIDE - 1));
                self.bit(
                    Ptr {
                        area: LOCALS,
                        bit,
                        ty: 0,
                    },
                    0,
                )
            }
        }
    }

    /// Works the supervision out: comes, goes, and waits for its acknowledgement.
    fn supervise(&mut self, seat: Seat, s: &Step, rules: Rules, prog: &Program) -> Ran<()> {
        self.list(&s.supervision, prog)?;
        let bad = !rules.no_supervision && !s.supervision.is_empty() && self.met(s.supervised);
        let before = seat.get(self, s, "VA");
        seat.put(self, s, "V1", bad && !before);
        seat.put(self, s, "V0", !bad && before);
        seat.put(self, s, "VA", bad);
        if bad && rules.ack != Some(false) {
            seat.put(self, s, "RA", true);
        }
        Ok(())
    }

    #[inline(never)]
    pub(super) fn sequence(&mut self, q: &Sequencer, prog: &Program) -> Ran<()> {
        let seat = Seat {
            q,
            inst: self.f.inst,
        };
        let key = (seat.inst.area, seat.inst.bit);
        let new = !self.marks.contains_key(&key);
        let mut marks = self.marks.remove(&key).unwrap_or_default();
        const INPUTS: [&str; 22] = [
            "OFF_SQ",
            "INIT_SQ",
            "ACK_EF",
            "SW_AUTO",
            "SW_TAP",
            "SW_TOP",
            "SW_MAN",
            "S_ON",
            "S_OFF",
            "S_NEXT",
            "S_PREV",
            "T_PUSH",
            "HALT_SQ",
            "HALT_TM",
            "ZERO_OP",
            "EN_IL",
            "EN_SV",
            "EN_ACKREQ",
            "REG_EF",
            "REG_S",
            "ACK_S",
            "S_SELOK",
        ];
        let now = INPUTS
            .iter()
            .enumerate()
            .fold(0, |all, (i, n)| all | u32::from(seat.pin(self, n)) << i);
        let came = now & !marks.pins;
        marks.pins = now;
        // Requests count when they come, and not as long as they stay.
        let edge = |name: &str| {
            INPUTS
                .iter()
                .position(|n| *n == name)
                .is_some_and(|i| came >> i & 1 == 1)
        };

        let was: Vec<bool> = q.steps.iter().map(|s| seat.get(self, s, "X")).collect();
        let mut is = was.clone();
        for s in &q.steps {
            for event in EVENTS {
                seat.put(self, s, event, false);
            }
        }
        // The display goes by the numbers of the steps.
        let mut order: Vec<usize> = (0..q.steps.len()).collect();
        order.sort_by_key(|i| q.steps.get(*i).map(|s| s.number));
        for (name, mode) in [
            ("SW_AUTO", Mode::Auto),
            ("SW_TAP", Mode::Both),
            ("SW_TOP", Mode::Either),
            ("SW_MAN", Mode::Manual),
        ] {
            if edge(name) {
                marks.mode = mode;
                marks.chosen = marks.shown;
            }
        }
        marks.halted ^= edge("HALT_SQ");
        marks.zeroed ^= edge("ZERO_OP");
        marks.rules.still ^= edge("HALT_TM");
        marks.rules.no_interlock ^= edge("EN_IL");
        marks.rules.no_supervision ^= edge("EN_SV");
        let asks = marks
            .rules
            .ack
            .unwrap_or_else(|| q.pins.get("ACKREQ").is_none_or(|o| self.bit(seat.inst, *o)));
        marks.rules.ack = Some(asks ^ edge("EN_ACKREQ"));
        let rules = marks.rules;
        let set = |is: &mut Vec<bool>, i: usize, on: bool| {
            if let Some(x) = is.get_mut(i) {
                *x = on;
            }
        };
        if edge("OFF_SQ") {
            is.fill(false);
        } else if new && !was.contains(&true) || edge("INIT_SQ") {
            is = q.steps.iter().map(|s| s.init).collect();
        }
        for i in std::mem::take(&mut marks.on) {
            set(&mut is, i, true);
        }
        // Where both are asked for, the step goes off.
        for i in std::mem::take(&mut marks.off) {
            set(&mut is, i, false);
        }
        let manual = marks.mode == Mode::Manual;
        for (name, on) in [("S_NEXT", true), ("S_PREV", false)] {
            if edge(name) {
                // In the manual mode through all steps, else through the active ones.
                let mut all = order.clone();
                all.retain(|i| manual || is.get(*i) == Some(&true));
                let now = all.iter().position(|i| Some(*i) == marks.shown);
                let to = match now {
                    Some(at) if on => (at + 1).min(all.len() - 1),
                    Some(at) => at.saturating_sub(1),
                    None => 0,
                };
                marks.chosen = all.get(to).copied();
            }
        }
        if manual {
            let number = q.pins.get("S_SEL").and_then(|o| {
                self.read(
                    Ptr {
                        bit: seat.inst.bit + o,
                        ..seat.inst
                    },
                    Elem::Int,
                )
            });
            let number = number.map_or(0, |v| v.int());
            if number != marks.asked || edge("S_SELOK") {
                marks.asked = number;
                let found = q.steps.iter().position(|s| i64::from(s.number) == number);
                marks.chosen = found.or(marks.chosen);
            }
            if let Some(i) = marks.chosen {
                if edge("S_ON") {
                    set(&mut is, i, true);
                }
                if edge("S_OFF") {
                    set(&mut is, i, false);
                }
            }
        }
        let ack = edge("ACK_EF");
        self.list(&q.before, prog)?;

        for (i, s) in q
            .steps
            .iter()
            .enumerate()
            .filter(|(i, _)| was.get(*i) == Some(&true))
        {
            if is.get(i) != Some(&true) {
                continue;
            }
            self.supervise(seat, s, rules, prog)?;
            let own = marks.shown == Some(i);
            seat.put(self, s, "R1", edge("REG_EF") || own && edge("REG_S"));
            if (ack || own && edge("ACK_S")) && seat.get(self, s, "RA") {
                seat.put(self, s, "RA", false);
                seat.put(self, s, "A1", true);
            }
        }
        let mode = if marks.halted {
            Mode::Manual
        } else {
            marks.mode
        };
        self.transitions(seat, &was, &mut is, mode, edge("T_PUSH"), prog)?;

        // What ends goes first, so that a bit of the next step stays on.
        for leaving in [true, false] {
            for (i, s) in q.steps.iter().enumerate() {
                let (old, new) = (was.get(i) == Some(&true), is.get(i) == Some(&true));
                if leaving != (old && !new) || !old && !new {
                    continue;
                }
                seat.put(self, s, "X", new);
                seat.put(self, s, "S1", new && !old);
                seat.put(self, s, "S0", old && !new);
                if new {
                    self.stand(seat, s, old, rules, prog)?;
                } else {
                    // A disturbance ends with the step, and that is an event too.
                    for (state, gone) in [("VA", "V0"), ("LA", "L0")] {
                        let there = seat.get(self, s, state);
                        seat.put(self, s, gone, there);
                        seat.put(self, s, state, false);
                    }
                    seat.put(self, s, "RA", false);
                }
                self.actions(seat, s, new, &mut marks, prog)?;
            }
        }
        for s in &q.steps {
            self.clocks(seat, s, prog)?;
        }
        self.list(&q.after, prog)?;
        self.outputs(seat, &is, &order, &mut marks);
        self.marks.insert(key, marks);
        Ok(())
    }

    fn transitions(
        &mut self,
        seat: Seat,
        was: &[bool],
        is: &mut [bool],
        mode: Mode,
        pushed: bool,
        prog: &Program,
    ) -> Ran<()> {
        let stands = |list: &[bool], i: usize| list.get(i) == Some(&true);
        for way in &seat.q.ways {
            // Conditions are looked at while the steps in front of them stand.
            let ready = |is: &[bool], way: &Path| {
                !way.from.is_empty() && way.from.iter().all(|i| stands(was, *i) && stands(is, *i))
            };
            if !ready(is, way) {
                if let Some(o) = way.shown {
                    self.set_bit(seat.inst, o, false);
                }
                continue;
            }
            self.list(&way.condition, prog)?;
            let met = self.met(way.met);
            if let Some(o) = way.shown {
                self.set_bit(seat.inst, o, met);
            }
            let free = way.from.iter().filter_map(|i| seat.q.steps.get(*i));
            let free = free
                .into_iter()
                .all(|s| !seat.get(self, s, "VA") && !seat.get(self, s, "RA"));
            let goes = match mode {
                Mode::Auto => met,
                Mode::Both => met && pushed,
                Mode::Either => met || pushed,
                Mode::Manual => false,
            };
            if !(free && goes) {
                continue;
            }
            for (list, on) in [(&way.from, false), (&way.to, true)] {
                for i in list {
                    if let Some(x) = is.get_mut(*i) {
                        *x = on;
                    }
                }
            }
        }
        Ok(())
    }

    /// Times and conditions of a step that is active in this scan.
    fn stand(&mut self, seat: Seat, s: &Step, old: bool, rules: Rules, prog: &Program) -> Ran<()> {
        if !old {
            seat.set_time(self, s, "_ST", self.now);
            seat.set_time(self, s, "U", 0);
            // Both conditions are looked at in the scan in which the step begins.
            self.supervise(seat, s, rules, prog)?;
        } else if rules.still {
            let stood = seat.time(self, s, "T");
            seat.set_time(self, s, "_ST", self.now - stood);
        }
        let begin = seat.time(self, s, "_ST") as i32;
        seat.set_time(
            self,
            s,
            "T",
            i64::from((self.now as i32).wrapping_sub(begin)),
        );
        self.list(&s.interlock, prog)?;
        let lost = !rules.no_interlock && !s.interlock.is_empty() && !self.met(s.interlocked);
        let before = seat.get(self, s, "LA");
        seat.put(self, s, "L1", lost && !before);
        seat.put(self, s, "L0", !lost && before);
        seat.put(self, s, "LA", lost);
        // Time without disturbances.
        if old && !rules.still && !lost && !seat.get(self, s, "VA") {
            let u = seat.time(self, s, "U");
            seat.set_time(self, s, "U", u + self.cycle);
        }
        Ok(())
    }

    fn outputs(&mut self, seat: Seat, is: &[bool], order: &[usize], marks: &mut Marks) {
        let q = seat.q;
        let stands = |i: &usize| is.get(*i) == Some(&true);
        let on: Vec<usize> = order.iter().copied().filter(stands).collect();
        let active: Vec<&Step> = on.iter().filter_map(|i| q.steps.get(*i)).collect();
        if marks.mode != Mode::Manual {
            marks.chosen = marks.chosen.filter(stands);
        }
        marks.shown = marks.chosen.or(on.first().copied());
        let shown = marks.shown.and_then(|i| q.steps.get(i));
        let number = V::I(shown.map_or(0, |s| i64::from(s.number)));
        seat.out(self, "S_NO", Elem::Int, &number);
        for (name, field) in [("S_TIME", "T"), ("S_TIMEOK", "U")] {
            let time = V::I(shown.map_or(0, |s| seat.time(self, s, field)));
            seat.out(self, name, Elem::Time, &time);
        }
        let lost = active.iter().any(|s| seat.get(self, s, "LA"));
        let bad = active
            .iter()
            .any(|s| seat.get(self, s, "VA") || seat.get(self, s, "RA"));
        for (name, on) in [
            ("S_MORE", active.len() > 1),
            ("S_ACTIVE", marks.shown.as_ref().is_some_and(stands)),
            ("SQ_ISOFF", active.is_empty()),
            ("ERR_FLT", bad || lost),
            ("ERROR", lost),
            ("FAULT", bad),
            ("AUTO_ON", marks.mode == Mode::Auto),
            ("TAP_ON", marks.mode == Mode::Both),
            ("TOP_ON", marks.mode == Mode::Either),
            ("MAN_ON", marks.mode == Mode::Manual),
            ("SQ_HALTED", marks.halted),
            ("TM_HALTED", marks.rules.still),
            ("OP_ZEROED", marks.zeroed),
            ("IL_ENABLED", !marks.rules.no_interlock),
            ("SV_ENABLED", !marks.rules.no_supervision),
            ("ACKREQ_ENABLED", marks.rules.ack == Some(true)),
        ] {
            seat.out(self, name, Elem::Bool, &V::B(on));
        }
    }
}
