//! How a sequence of GRAPH goes from step to step, after the help of STEP 7 V20: "Input
//! parameters", "Event-dependent actions", "Overview of the settings for GRAPH".

use super::*;
use crate::s7::seq::{Does, Way as Path};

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
    fn supervise(&mut self, seat: Seat, s: &Step, asks: bool, prog: &Program) -> Ran<()> {
        self.list(&s.supervision, prog)?;
        let bad = !s.supervision.is_empty() && self.met(s.supervised);
        let before = seat.get(self, s, "VA");
        seat.put(self, s, "V1", bad && !before);
        seat.put(self, s, "V0", !bad && before);
        seat.put(self, s, "VA", bad);
        if bad && asks {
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
        const INPUTS: [&str; 13] = [
            "OFF_SQ", "INIT_SQ", "ACK_EF", "SW_AUTO", "SW_TAP", "SW_TOP", "SW_MAN", "S_ON",
            "S_OFF", "S_NEXT", "S_PREV", "T_PUSH", "HALT_SQ",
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
        for (name, mode) in [
            ("SW_AUTO", Mode::Auto),
            ("SW_TAP", Mode::Both),
            ("SW_TOP", Mode::Either),
            ("SW_MAN", Mode::Manual),
        ] {
            if edge(name) {
                marks.mode = mode;
                marks.chosen = is.iter().position(|x| *x);
            }
        }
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
        if marks.mode == Mode::Manual {
            let last = q.steps.len().saturating_sub(1);
            if edge("S_NEXT") {
                marks.chosen = Some(marks.chosen.map_or(0, |i| (i + 1).min(last)));
            }
            if edge("S_PREV") {
                marks.chosen = Some(marks.chosen.map_or(0, |i| i.saturating_sub(1)));
            }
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
            let asked = q
                .steps
                .iter()
                .position(|s| i64::from(s.number) == number && number > 0);
            if let Some(i) = asked.or(marks.chosen) {
                if edge("S_ON") {
                    set(&mut is, i, true);
                }
                if edge("S_OFF") {
                    set(&mut is, i, false);
                }
            }
        }
        let asks = q.pins.get("ACKREQ").is_none_or(|o| self.bit(seat.inst, *o));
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
            self.supervise(seat, s, asks, prog)?;
            if ack && seat.get(self, s, "RA") {
                seat.put(self, s, "RA", false);
                seat.put(self, s, "A1", true);
            }
        }
        self.transitions(seat, &was, &mut is, marks.mode, edge("T_PUSH"), prog)?;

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
                    self.stand(seat, s, old, asks, prog)?;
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
        self.outputs(seat, &is, &marks);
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
    fn stand(&mut self, seat: Seat, s: &Step, old: bool, asks: bool, prog: &Program) -> Ran<()> {
        if !old {
            seat.set_time(self, s, "_ST", self.now);
            seat.set_time(self, s, "U", 0);
            // Both conditions are looked at in the scan in which the step begins.
            self.supervise(seat, s, asks, prog)?;
        }
        let begin = seat.time(self, s, "_ST") as i32;
        seat.set_time(
            self,
            s,
            "T",
            i64::from((self.now as i32).wrapping_sub(begin)),
        );
        self.list(&s.interlock, prog)?;
        let lost = !s.interlock.is_empty() && !self.met(s.interlocked);
        let before = seat.get(self, s, "LA");
        seat.put(self, s, "L1", lost && !before);
        seat.put(self, s, "L0", !lost && before);
        seat.put(self, s, "LA", lost);
        // Time without disturbances.
        if old && !lost && !seat.get(self, s, "VA") {
            let u = seat.time(self, s, "U");
            seat.set_time(self, s, "U", u + self.cycle);
        }
        Ok(())
    }

    fn outputs(&mut self, seat: Seat, is: &[bool], marks: &Marks) {
        let q = seat.q;
        let active: Vec<&Step> = q
            .steps
            .iter()
            .zip(is)
            .filter(|(_, x)| **x)
            .map(|(s, _)| s)
            .collect();
        let shown = match marks.mode {
            Mode::Manual => marks.chosen.and_then(|i| q.steps.get(i)),
            _ => active.first().copied(),
        };
        let number = V::I(shown.map_or(0, |s| i64::from(s.number)));
        seat.out(self, "S_NO", Elem::Int, &number);
        let time = V::I(shown.map_or(0, |s| seat.time(self, s, "T")));
        seat.out(self, "S_TIME", Elem::Time, &time);
        let lost = active.iter().any(|s| seat.get(self, s, "LA"));
        let bad = active
            .iter()
            .any(|s| seat.get(self, s, "VA") || seat.get(self, s, "RA"));
        for (name, on) in [
            ("S_MORE", active.len() > 1),
            ("S_ACTIVE", !active.is_empty()),
            ("SQ_ISOFF", active.is_empty()),
            ("ERR_FLT", bad || lost),
            ("ERROR", lost),
            ("FAULT", bad),
            ("AUTO_ON", marks.mode == Mode::Auto),
            ("TAP_ON", marks.mode == Mode::Both),
            ("TOP_ON", marks.mode == Mode::Either),
            ("MAN_ON", marks.mode == Mode::Manual),
        ] {
            seat.out(self, name, Elem::Bool, &V::B(on));
        }
    }

    fn actions(
        &mut self,
        seat: Seat,
        s: &Step,
        new: bool,
        marks: &mut Marks,
        prog: &Program,
    ) -> Ran<()> {
        let stands = seat.time(self, s, "T");
        for a in &s.actions {
            let free = !a.interlock || !seat.get(self, s, "LA");
            let event = !a.event.is_empty();
            // `S1`: the step begins, `S0`: it ends, `V1`, `L0` and so on likewise.
            let runs = free
                && if event {
                    seat.get(self, s, &a.event)
                } else {
                    new
                };
            let limit = match &a.time {
                Some(e) if matches!(a.does, Does::Late | Does::Limited) => {
                    self.eval(e, prog)?.int()
                }
                _ => 0,
            };
            match a.does {
                Does::Hold if event && runs => self.list(&a.on, prog)?,
                Does::Hold if !event => self.list(if runs { &a.on } else { &a.off }, prog)?,
                Does::Set | Does::Text if runs => self.list(&a.on, prog)?,
                Does::Reset if runs => self.list(&a.off, prog)?,
                Does::Late => self.list(
                    if runs && stands >= limit {
                        &a.on
                    } else {
                        &a.off
                    },
                    prog,
                )?,
                Does::Limited => self.list(
                    if runs && stands < limit {
                        &a.on
                    } else {
                        &a.off
                    },
                    prog,
                )?,
                Does::On if runs => marks.on.extend(&a.steps),
                Does::Off if runs && a.steps.is_empty() => {
                    // All but the step itself.
                    let own = seat.q.steps.iter().position(|x| x.number == s.number);
                    marks
                        .off
                        .extend((0..seat.q.steps.len()).filter(|i| Some(*i) != own));
                }
                Does::Off if runs => marks.off.extend(&a.steps),
                Does::Count(op) if runs => {
                    if let Some(e) = &a.target {
                        let n = self.eval(e, prog)?.int();
                        let preset = match &a.time {
                            Some(e) => self.eval(e, prog)?.int(),
                            None => 0,
                        };
                        self.old_count(n, op, preset);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Timers of actions go on also when their step has ended.
    fn clocks(&mut self, seat: Seat, s: &Step, prog: &Program) -> Ran<()> {
        for a in &s.actions {
            let Does::Timer(kind) = a.does else { continue };
            let Some(at) = (match &a.target {
                Some(e) => self.eval(e, prog)?.ptr(),
                None => None,
            }) else {
                continue;
            };
            let free = !a.interlock || !seat.get(self, s, "LA");
            let stands = seat.get(self, s, "X");
            let runs = free
                && if a.event.is_empty() {
                    stands
                } else {
                    seat.get(self, s, &a.event)
                };
            let Some(kind) = kind else {
                if runs {
                    self.reset_timer(at, prog);
                }
                continue;
            };
            let Some(t) = prog.types.structure(at.ty) else {
                continue;
            };
            let field = |i: usize| {
                t.fields.get(i).map(|f| Ptr {
                    bit: at.bit + f.off,
                    ..at
                })
            };
            let (Some(pt), Some(input)) = (field(1), field(4)) else {
                continue;
            };
            let on = self.bit(input, 0);
            if runs && !on {
                if let Some(e) = &a.time {
                    let v = self.eval(e, prog)?;
                    self.write(pt, Elem::Time, &v);
                }
            }
            // A pulse and a late signal go on by themselves; a late end begins with the end.
            let input_on = match kind {
                System::Tof => runs,
                _ => runs || on,
            };
            self.set_bit(input, 0, input_on);
            self.system(kind, at, prog);
            let over = kind == System::Tp && !field(5).is_some_and(|q| self.bit(q, 0));
            if over && !runs {
                self.set_bit(input, 0, false);
            }
        }
        Ok(())
    }
}
