//! Timers, counters, edges and the blocks of STEP 7 Safety: everything with a memory of its own.

use super::*;

impl Cpu {
    #[inline(never)]
    pub(super) fn system(&mut self, kind: System, at: Ptr, prog: &Program) {
        let Some(s) = prog.types.structure(at.ty) else {
            return;
        };
        let off = |i: usize| s.fields.get(i).map_or(0, |f| f.off);
        let elem = |i: usize| match s.fields.get(i).map(|f| &prog.types.info(f.ty).ty) {
            Some(Ty::El(e)) => *e,
            _ => Elem::Int,
        };
        let there = |i: usize| Ptr {
            bit: at.bit + off(i),
            ..at
        };
        let on = |cpu: &Self, i: usize| cpu.bit(at, off(i));
        let now = self.now as i32;
        let since = |cpu: &Self, i: usize| {
            let begin = cpu.read(there(i), Elem::DInt).map_or(0, |v| v.int()) as i32;
            i64::from(now.wrapping_sub(begin)).max(0)
        };
        let begin =
            |cpu: &mut Self, i: usize| cpu.write(there(i), Elem::DInt, &V::I(i64::from(now)));
        let place = |name: &str| s.fields.iter().position(|f| f.name == name);
        // The byte DIAG of a safety block, of the bits that are true. Only those that the help
        // of STEP 7 Safety defines without a time that it does not name.
        let tell = |cpu: &mut Self, bits: &[(u32, bool)]| {
            let byte = bits
                .iter()
                .fold(0, |all, (n, on)| all | i64::from(*on) << n);
            if let Some(i) = place("DIAG") {
                cpu.write(there(i), Elem::Byte, &V::I(byte));
            }
        };
        match kind {
            System::Ton | System::Tof | System::Tp | System::Tonr => {
                // _ST, PT, ET, _RU, IN, Q, R
                let e = elem(1);
                let unit = if e == Elem::LTime { 1_000_000 } else { 1 };
                let span = self.read(there(1), e).map_or(0, |v| v.int()).max(0);
                let input = on(self, 4);
                let show = |cpu: &mut Self, t: i64| cpu.write(there(2), e, &V::I(t.min(span)));
                self.set_bit(at, off(7), input);
                self.set_bit(at, off(8), matches!(kind, System::Tof | System::Tonr));
                self.set_bit(at, off(9), matches!(kind, System::Tp | System::Tonr));
                match kind {
                    System::Ton => {
                        if !input {
                            self.set_bit(at, off(3), false);
                            self.set_bit(at, off(5), false);
                            show(self, 0);
                            return;
                        }
                        if !on(self, 3) {
                            self.set_bit(at, off(3), true);
                            begin(self, 0);
                        }
                        let t = since(self, 0) * unit;
                        if on(self, 5) || t >= span {
                            self.set_bit(at, off(5), true);
                            show(self, span);
                        } else {
                            show(self, t);
                        }
                    }
                    System::Tof => {
                        if input {
                            self.set_bit(at, off(3), false);
                            self.set_bit(at, off(5), true);
                            show(self, 0);
                        } else if on(self, 5) {
                            if !on(self, 3) {
                                self.set_bit(at, off(3), true);
                                begin(self, 0);
                            }
                            let t = since(self, 0) * unit;
                            show(self, t);
                            if t >= span {
                                self.set_bit(at, off(5), false);
                            }
                        }
                    }
                    System::Tp => {
                        if input && !on(self, 5) && !on(self, 3) {
                            self.set_bit(at, off(3), true);
                            self.set_bit(at, off(5), true);
                            begin(self, 0);
                        }
                        if on(self, 5) {
                            let t = since(self, 0) * unit;
                            show(self, t);
                            self.set_bit(at, off(5), t < span);
                        }
                        if !on(self, 5) && !input {
                            self.set_bit(at, off(3), false);
                            show(self, 0);
                        }
                    }
                    _ => {
                        if on(self, 6) {
                            show(self, 0);
                        } else if input && on(self, 3) {
                            let t = self.read(there(2), e).map_or(0, |v| v.int());
                            let t = t.saturating_add(since(self, 0) * unit);
                            show(self, t);
                        }
                        begin(self, 0);
                        self.set_bit(at, off(3), input);
                        let t = self.read(there(2), e).map_or(0, |v| v.int());
                        self.set_bit(
                            at,
                            off(5),
                            t >= span && (input || on(self, 5)) && !on(self, 6),
                        );
                    }
                }
            }
            System::Ctu | System::Ctd | System::Ctud => {
                // CU, CD, R, LD, QU, QD, Q, _CU, _CD, PV, CV
                let e = elem(9);
                let (preset, mut n) = (
                    self.read(there(9), e).map_or(0, |v| v.int()),
                    self.read(there(10), e).map_or(0, |v| v.int()),
                );
                let (up, down) = (on(self, 0), on(self, 1));
                let (up_edge, down_edge) = (up && !on(self, 7), down && !on(self, 8));
                self.set_bit(at, off(7), up);
                self.set_bit(at, off(8), down);
                if kind != System::Ctd && on(self, 2) {
                    n = 0;
                } else if kind != System::Ctu && on(self, 3) {
                    n = preset;
                } else {
                    let next = n + i64::from(up_edge) - i64::from(down_edge);
                    // It stands still at the limits of its type.
                    if wrap(next, e) == next {
                        n = next;
                    }
                }
                self.write(there(10), e, &V::I(n));
                let (high, low) = (n >= preset, n <= 0);
                self.set_bit(at, off(4), high);
                self.set_bit(at, off(5), low);
                self.set_bit(at, off(6), if kind == System::Ctd { low } else { high });
            }
            System::Rise | System::Fall => {
                let (is, was) = (on(self, 0), on(self, 2));
                self.set_bit(at, off(2), is);
                self.set_bit(
                    at,
                    off(1),
                    if kind == System::Rise {
                        is && !was
                    } else {
                        was && !is
                    },
                );
            }
            System::Estop => {
                // E_STOP, ACK_NEC, ACK, TIME_DEL, Q, Q_DELAY, ACK_REQ, DIAG, _OLD, _ACK, _ST
                let (ok, ack) = (on(self, 0), on(self, 2));
                let edge = ack && !on(self, 9);
                self.set_bit(at, off(9), ack);
                let q = ok && (on(self, 4) || !on(self, 1) || edge);
                if on(self, 4) && !q {
                    begin(self, 10);
                }
                self.set_bit(at, off(4), q);
                self.set_bit(at, off(6), ok && !q);
                let span = self.read(there(3), Elem::Time).map_or(0, |v| v.int());
                let late = q || on(self, 5) && since(self, 10) < span;
                self.set_bit(at, off(5), late);
                tell(self, &[(0, span < 0), (6, ok && !q), (7, q)]);
            }
            System::Feedback => {
                // ON, FEEDBACK, QBAD_FIO, ACK_NEC, ACK, FDB_TIME, Q, ERROR, ACK_REQ, DIAG, _RUN, _ACK, _ST
                let (wanted, back, ack) = (on(self, 0), on(self, 1), on(self, 4));
                let edge = ack && !on(self, 11);
                self.set_bit(at, off(11), ack);
                if on(self, 7) && back && (edge || !on(self, 3)) {
                    self.set_bit(at, off(7), false);
                }
                let q = wanted && !on(self, 7) && (on(self, 6) || back);
                self.set_bit(at, off(6), q);
                // The contact that reads back is closed while the output is off. A module
                // that is passivated tells nothing about it.
                let strange = back == q && !on(self, 2);
                if strange && !on(self, 10) {
                    begin(self, 12);
                }
                self.set_bit(at, off(10), strange);
                let span = self.read(there(5), Elem::Time).map_or(0, |v| v.int());
                if strange && since(self, 12) > span {
                    self.set_bit(at, off(7), true);
                    self.set_bit(at, off(6), false);
                }
                let error = on(self, 7);
                self.set_bit(at, off(8), error && back && on(self, 3));
                let (ask, q) = (on(self, 8), on(self, 6));
                tell(self, &[(0, error), (1, on(self, 2)), (6, ask), (7, q)]);
            }
            System::Door => {
                // IN1, IN2, QBAD_IN1, QBAD_IN2, OPEN_NEC, ACK_NEC, ACK, Q, ACK_REQ, DIAG,
                // _OPENED, _ACK, _RAN, _WAS
                let (a, b) = (on(self, 0), on(self, 1));
                let bad = on(self, 2) || on(self, 3);
                let shut = a && b && !bad;
                let ack = on(self, 6);
                let edge = ack && !on(self, 11);
                self.set_bit(at, off(11), ack);
                if !on(self, 12) {
                    // Only the start of the safety system can do without opening the door,
                    // and then without an acknowledgement too.
                    self.set_bit(at, off(12), true);
                    self.set_bit(at, off(10), !on(self, 4));
                    self.set_bit(at, off(13), !on(self, 4));
                }
                if !a && !b && !bad {
                    self.set_bit(at, off(10), true);
                }
                if on(self, 7) && !shut {
                    // Only a passivated module spares the door from being opened.
                    self.set_bit(at, off(10), !a && !b || bad);
                    self.set_bit(at, off(13), false);
                }
                let ready = shut && on(self, 10);
                let q = ready && (on(self, 7) || !on(self, 5) || edge || on(self, 13));
                self.set_bit(at, off(7), q);
                self.set_bit(at, off(8), ready && !q);
                let unopened = !q && !on(self, 10);
                let (open, ask) = (!(a && b), ready && !q);
                tell(
                    self,
                    &[(1, unopened), (2, open), (3, bad), (6, ask), (7, q)],
                );
            }
            System::TwoHand => {
                // IN1, IN2, (ENABLE), DISCTIME, Q, (DIAG), _ST, _RU, _BAD
                let enabled = s.field("ENABLE").is_none_or(|f| self.bit(at, f.off));
                let place = |name: &str| place(name).unwrap_or(0);
                let (time, q_at, st, ru, spoilt) = (
                    place("DISCTIME"),
                    place("Q"),
                    place("_ST"),
                    place("_RU"),
                    place("_BAD"),
                );
                let (a, b) = (on(self, 0), on(self, 1));
                if !a && !b {
                    self.set_bit(at, off(ru), false);
                    self.set_bit(at, off(spoilt), false);
                    self.set_bit(at, off(spoilt + 1), false);
                }
                if (a || b) && !on(self, ru) {
                    self.set_bit(at, off(ru), true);
                    begin(self, st);
                }
                // Longer than half a second is no use of both hands.
                let asked = self.read(there(time), Elem::Time).map_or(0, |v| v.int());
                let span = asked.clamp(0, 500);
                let q = on(self, q_at);
                let late = !q && on(self, ru) && !(a && b) && since(self, st) > span;
                if q && !(a && b && enabled) || late || !enabled && (a || b) {
                    self.set_bit(at, off(spoilt), true);
                }
                if late {
                    self.set_bit(at, off(spoilt + 1), true);
                }
                let (bad, late) = (on(self, spoilt), on(self, spoilt + 1));
                let q = a && b && enabled && !bad;
                self.set_bit(at, off(q_at), q);
                let wrong = asked != span;
                let held = bad && !late && enabled;
                tell(
                    self,
                    &[(0, wrong), (1, late), (4, held), (5, !enabled), (7, q)],
                );
            }
            System::TwoOfTwo => {
                // IN1, IN2, QBAD_IN1, QBAD_IN2, DISCTIME, ACK_NEC, ACK, Q, ACK_REQ, DISC_FLT, DIAG, _ST, _RU, _ACK
                let (a, b) = (on(self, 0) && !on(self, 2), on(self, 1) && !on(self, 3));
                let ack = on(self, 6);
                let edge = ack && !on(self, 13);
                self.set_bit(at, off(13), ack);
                if a != b && !on(self, 12) {
                    begin(self, 11);
                }
                self.set_bit(at, off(12), a != b);
                let span = self.read(there(4), Elem::Time).map_or(0, |v| v.int());
                let sound = (0..=60_000).contains(&span);
                if a != b && since(self, 11) > span || !sound {
                    self.set_bit(at, off(9), true);
                } else if a == b && on(self, 9) && (edge || !on(self, 5)) {
                    self.set_bit(at, off(9), false);
                }
                let fault = on(self, 9);
                self.set_bit(at, off(7), a && b && !fault);
                self.set_bit(at, off(8), fault && sound && a == b && on(self, 5));
                // The input that has left the common state last.
                let moved = |new: bool, cpu: &Self| fault && a != b && new != on(cpu, 14);
                let kept = |cpu: &Self, bit: i64| {
                    let old = cpu.read(there(10), Elem::Byte).map_or(0, |v| v.int());
                    fault && old & bit != 0
                };
                let (first, second) = match a == b {
                    true => (kept(self, 2), kept(self, 4)),
                    false => (moved(a, self), moved(b, self)),
                };
                if a == b {
                    self.set_bit(at, off(14), a);
                }
                let (ask, q) = (on(self, 8), on(self, 7));
                tell(
                    self,
                    &[(0, fault), (1, first), (2, second), (6, ask), (7, q)],
                );
            }
            System::Confirm => {
                // The acknowledgement by the panel comes in two steps, 6 and then its number.
                // ACK_ID, IN, OUT, Q, DIAG
                let word =
                    |cpu: &Self, i: usize| cpu.read(there(i), Elem::Int).map_or(0, |v| v.int());
                let (id, input) = (word(self, 0), word(self, 1));
                let done = on(self, 3) && input == id;
                self.set_bit(at, off(2), done);
                self.set_bit(
                    at,
                    off(3),
                    input == 6 || on(self, 3) && input != id && input != 0,
                );
            }
            System::Nothing => {}
        }
    }

    #[inline(never)]
    pub(super) fn old_timer(&mut self, n: i64, kind: i64, start: bool, span: i64, reset: bool) {
        let now = self.now;
        let Some(t) = usize::try_from(n).ok().and_then(|n| self.old.get_mut(n)) else {
            return;
        };
        t.kind = kind;
        let (edge, fall) = (start && !t.was, !start && t.was);
        t.was = start;
        let go = |t: &mut OldTimer| (t.runs, t.done, t.begin, t.span) = (true, false, now, span);
        match kind {
            // Pulse, longer pulse, late on, late on that stays, late off.
            0 if edge => go(t),
            0 if !start => t.runs = false,
            1 if edge => go(t),
            2 if edge => go(t),
            2 if !start => (t.runs, t.done) = (false, false),
            3 if edge => go(t),
            4 if start => (t.runs, t.done) = (false, true),
            4 if fall => go(t),
            _ => {}
        }
        if reset {
            (t.runs, t.done) = (false, false);
        }
        if t.runs && now - t.begin >= t.span {
            t.runs = false;
            t.done = matches!(kind, 2 | 3);
        }
    }

    /// The time that is left, and the bit.
    pub(super) fn old_look(&self, n: i64) -> (i64, bool) {
        let Some(t) = usize::try_from(n).ok().and_then(|n| self.old.get(n)) else {
            return (0, false);
        };
        let rest = if t.runs {
            (t.span - (self.now - t.begin)).max(0)
        } else {
            0
        };
        let q = match t.kind {
            0 | 1 => rest > 0,
            2 | 3 => t.done || t.runs && rest == 0,
            _ => t.done || rest > 0,
        };
        (rest, q)
    }

    /// `RESET_TIMER`: as if it had never run.
    /// A running timer goes on when the program looks at it, and not only when it
    /// is called: so says the help of STEP 7 for `Q` and `ET`.
    pub(super) fn refresh_timer(&mut self, at: Ptr, prog: &Program) {
        let Some(s) = prog.types.structure(at.ty) else {
            return;
        };
        let on = |name: &str| s.field(name).is_some_and(|f| self.bit(at, f.off));
        let kind = match (on("_K1"), on("_K2")) {
            (false, false) => System::Ton,
            (true, false) => System::Tof,
            (false, true) => System::Tp,
            (true, true) => System::Tonr,
        };
        if on("_RU") {
            self.system(kind, at, prog);
        }
    }

    pub(super) fn reset_timer(&mut self, at: Ptr, prog: &Program) {
        let Some(s) = prog.types.structure(at.ty) else {
            return;
        };
        for f in s.fields.iter().filter(|f| f.name != "PT") {
            if let Ty::El(e) = prog.types.info(f.ty).ty {
                self.write(
                    Ptr {
                        bit: at.bit + f.off,
                        ..at
                    },
                    e,
                    &V::I(0),
                );
            }
        }
    }

    pub(super) fn old_count(&mut self, n: i64, what: Count, preset: i64) {
        let Some(c) = usize::try_from(n).ok().and_then(|n| self.counts.get_mut(n)) else {
            return;
        };
        c.value = match what {
            Count::Set => preset.clamp(0, 999),
            Count::Up => (c.value + 1).min(999),
            Count::Down => (c.value - 1).max(0),
            Count::Reset => 0,
        };
    }

    /// The box of a counter: every input counts when it comes.
    pub(super) fn old_counter(&mut self, n: i64, inputs: [bool; 3], preset: i64, reset: bool) {
        let Some(c) = usize::try_from(n).ok().and_then(|n| self.counts.get_mut(n)) else {
            return;
        };
        let [up, down, set] = inputs;
        let came = [
            (set && !c.set, Count::Set),
            (up && !c.up, Count::Up),
            (down && !c.down, Count::Down),
        ];
        (c.up, c.down, c.set) = (up, down, set);
        for (_, what) in came.into_iter().filter(|(came, _)| *came) {
            self.old_count(n, what, preset);
        }
        if reset {
            self.old_count(n, Count::Reset, 0);
        }
    }

    pub(super) fn counted(&self, n: i64) -> i64 {
        usize::try_from(n)
            .ok()
            .and_then(|n| self.counts.get(n))
            .map_or(0, |c| c.value)
    }

    /// `CU C1` in STL: counts when the result of logic operation comes.
    pub fn count_edge(&mut self, n: i64, what: Count, rlo: bool, preset: i64) {
        let Some(c) = usize::try_from(n).ok().and_then(|n| self.counts.get_mut(n)) else {
            return;
        };
        let before = match what {
            Count::Up => std::mem::replace(&mut c.up, rlo),
            Count::Down => std::mem::replace(&mut c.down, rlo),
            Count::Set => std::mem::replace(&mut c.set, rlo),
            Count::Reset => false,
        };
        if rlo && !before {
            self.old_count(n, what, preset);
        }
    }

    pub fn set_eno(&mut self, on: bool) {
        self.f.eno = on;
    }
}
