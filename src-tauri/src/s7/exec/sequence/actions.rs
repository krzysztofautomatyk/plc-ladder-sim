//! The actions of a step, and the timers that they start.

use super::*;

impl Cpu {
    pub(super) fn actions(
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
            // `ZERO_OP`: bits of N, D and L are off, and no block is called.
            let runs = runs
                && !(marks.zeroed
                    && (a.calls || matches!(a.does, Does::Hold | Does::Late | Does::Limited)));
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

    /// A timer of S5: `TL` is the longer pulse, `TD` stays, `TF` begins when the step ends.
    fn old_clock(
        &mut self,
        seat: Seat,
        s: &Step,
        a: &Action,
        kind: Option<i64>,
        prog: &Program,
    ) -> Ran<()> {
        let n = match &a.target {
            Some(e) => self.eval(e, prog)?.int(),
            None => return Ok(()),
        };
        let free = !a.interlock || !seat.get(self, s, "LA");
        let of = if a.event.is_empty() { "X" } else { &a.event };
        let runs = free && seat.get(self, s, of);
        let ends = a.event.is_empty() && seat.get(self, s, "S0");
        if !runs && !ends {
            return Ok(());
        }
        let span = match &a.time {
            Some(e) => self.eval(e, prog)?.int(),
            None => 0,
        };
        let kept = usize::try_from(n).ok().and_then(|n| self.old.get(n));
        let how = kind.unwrap_or(kept.map_or(0, |t| t.kind));
        self.old_timer(n, how, runs && kind.is_some(), span, kind.is_none());
        // An event lasts one scan, and the next one counts again.
        if runs && kind.is_some() && !a.event.is_empty() {
            self.old_timer(n, how, false, span, false);
        }
        Ok(())
    }

    /// Timers of actions go on also when their step has ended.
    pub(super) fn clocks(&mut self, seat: Seat, s: &Step, prog: &Program) -> Ran<()> {
        for a in &s.actions {
            if let Does::Old(kind) = a.does {
                self.old_clock(seat, s, a, kind, prog)?;
                continue;
            }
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
