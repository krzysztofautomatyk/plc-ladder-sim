//! How a sequence of GRAPH goes from step to step.

use super::*;

impl Cpu {
    #[inline(never)]
    pub(super) fn sequence(&mut self, q: &Sequencer, prog: &Program) -> Ran<()> {
        let inst = self.f.inst;
        let at = |s: &Step, name: &str| s.bits.fields.get(name).map(|off| s.bits.at + off);
        let get = |cpu: &Self, s: &Step, name: &str| at(s, name).is_some_and(|o| cpu.bit(inst, o));
        let put = |cpu: &mut Self, s: &Step, name: &str, on: bool| {
            if let Some(o) = at(s, name) {
                cpu.set_bit(inst, o, on);
            }
        };
        let time = |cpu: &mut Self, s: &Step, name: &str, v: i64| {
            if let Some(o) = at(s, name) {
                cpu.write(
                    Ptr {
                        bit: inst.bit + o,
                        ..inst
                    },
                    Elem::DInt,
                    &V::I(v),
                );
            }
        };
        let pin = |cpu: &Self, name: &str| q.pins.get(name).is_some_and(|o| cpu.bit(inst, *o));
        let was: Vec<bool> = q.steps.iter().map(|s| get(self, s, "X")).collect();
        let mut is = was.clone();
        // No step has a number yet: the sequence runs for the first time.
        let new = q.steps.iter().all(|s| !get(self, s, "X1"));
        if pin(self, "OFF_SQ") {
            is.fill(false);
        } else if new || pin(self, "INIT_SQ") {
            is = q.steps.iter().map(|s| s.init).collect();
        }
        self.list(&q.before, prog)?;
        let reg = |cpu: &Self, r: u32| match r & SLOT {
            0 => cpu.regs.get(cpu.f.regs + r as usize).is_some_and(V::bool),
            _ => {
                let at = Ptr {
                    area: LOCALS,
                    bit: cpu.f.local + (r & (WIDE - 1)),
                    ty: 0,
                };
                cpu.bit(at, 0)
            }
        };
        for (i, s) in q
            .steps
            .iter()
            .enumerate()
            .filter(|(i, _)| was.get(*i) == Some(&true))
        {
            let _ = i;
            self.list(&s.supervision, prog)?;
            let bad = !s.supervision.is_empty() && reg(self, s.supervised);
            let before = get(self, s, "VA");
            put(self, s, "V1", bad && !before);
            put(self, s, "V0", !bad && before);
            put(self, s, "VA", bad);
        }
        // A step that begins now is left in the next scan at the earliest.
        let begun = is.clone();
        for way in &q.ways {
            let ready = !way.from.is_empty()
                && way.from.iter().all(|i| {
                    let stands = begun.get(*i) == Some(&true)
                        && was.get(*i) == Some(&true)
                        && is.get(*i) == Some(&true);
                    stands && q.steps.get(*i).is_some_and(|s| !get(self, s, "VA"))
                });
            self.list(&way.condition, prog)?;
            let met = reg(self, way.met);
            if let Some(o) = way.shown {
                self.set_bit(inst, o, met);
            }
            if ready && met {
                for i in &way.from {
                    if let Some(x) = is.get_mut(*i) {
                        *x = false;
                    }
                }
                for i in &way.to {
                    if let Some(x) = is.get_mut(*i) {
                        *x = true;
                    }
                }
            }
        }
        // What ends goes first, so that a bit of the next step stays on.
        for leaving in [true, false] {
            for (i, s) in q.steps.iter().enumerate() {
                let (old, new) = (was.get(i) == Some(&true), is.get(i) == Some(&true));
                if leaving != (old && !new) {
                    continue;
                }
                put(self, s, "X", new);
                put(self, s, "X1", true);
                put(self, s, "S1", new && !old);
                put(self, s, "S0", old && !new);
                if new {
                    if !old {
                        time(self, s, "_ST", self.now);
                    }
                    let begin = at(s, "_ST").and_then(|o| {
                        self.read(
                            Ptr {
                                bit: inst.bit + o,
                                ..inst
                            },
                            Elem::DInt,
                        )
                    });
                    let t = i64::from(
                        (self.now as i32).wrapping_sub(begin.map_or(0, |v| v.int()) as i32),
                    );
                    time(self, s, "T", t);
                    if !get(self, s, "VA") && !get(self, s, "LA") {
                        time(self, s, "U", t);
                    }
                    self.list(&s.interlock, prog)?;
                    let lost = !s.interlock.is_empty() && !reg(self, s.interlocked);
                    let before = get(self, s, "LA");
                    put(self, s, "L1", lost && !before);
                    put(self, s, "L0", !lost && before);
                    put(self, s, "LA", lost);
                }
                self.actions(s, inst, new, old, prog)?;
            }
        }
        self.list(&q.after, prog)?;
        let active: Vec<u32> = q
            .steps
            .iter()
            .zip(&is)
            .filter(|(_, x)| **x)
            .map(|(s, _)| s.number)
            .collect();
        if let Some(o) = q.pins.get("S_NO") {
            let n = active.first().copied().unwrap_or(0);
            self.write(
                Ptr {
                    bit: inst.bit + o,
                    ..inst
                },
                Elem::Int,
                &V::I(i64::from(n)),
            );
        }
        let bad = q
            .steps
            .iter()
            .any(|s| get(self, s, "X") && (get(self, s, "VA") || get(self, s, "LA")));
        for (name, on) in [
            ("S_MORE", active.len() > 1),
            ("S_ACTIVE", !active.is_empty()),
            ("ERR_FLT", bad),
        ] {
            if let Some(o) = q.pins.get(name) {
                self.set_bit(inst, *o, on);
            }
        }
        Ok(())
    }

    pub(super) fn actions(
        &mut self,
        s: &Step,
        inst: Ptr,
        new: bool,
        old: bool,
        prog: &Program,
    ) -> Ran<()> {
        let flag = |cpu: &Self, name: &str| {
            s.bits
                .fields
                .get(name)
                .is_some_and(|o| cpu.bit(inst, s.bits.at + o))
        };
        let stands = match s.bits.fields.get("T") {
            Some(o) => self
                .read(
                    Ptr {
                        bit: inst.bit + s.bits.at + o,
                        ..inst
                    },
                    Elem::Time,
                )
                .map_or(0, |v| v.int()),
            None => 0,
        };
        for a in &s.actions {
            let free = !a.interlock || !flag(self, "LA");
            if !a.event.is_empty() {
                // `S1`: the step begins, `S0`: it ends, `V1`, `L0` and so on likewise.
                if flag(self, &a.event) && free {
                    let off = a.kind == 'R';
                    self.list(if off { &a.off } else { &a.on }, prog)?;
                }
                continue;
            }
            let limit = match &a.time {
                Some(e) => self.eval(e, prog)?.int(),
                None => 0,
            };
            let on = match a.kind {
                'C' if new && free => true,
                'C' => continue,
                'S' if new && free => true,
                'R' if new && free => false,
                'S' | 'R' => continue,
                'D' => new && free && stands >= limit,
                'L' => new && free && stands < limit,
                _ => new && free,
            };
            if new || old {
                self.list(if on { &a.on } else { &a.off }, prog)?;
            }
        }
        Ok(())
    }
}
