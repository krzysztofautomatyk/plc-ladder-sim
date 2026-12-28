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
        match kind {
            System::Ton | System::Tof | System::Tp | System::Tonr => {
                // _ST, PT, ET, _RU, IN, Q, R
                let e = elem(1);
                let unit = if e == Elem::LTime { 1_000_000 } else { 1 };
                let span = self.read(there(1), e).map_or(0, |v| v.int()).max(0);
                let input = on(self, 4);
                let show = |cpu: &mut Self, t: i64| cpu.write(there(2), e, &V::I(t.min(span)));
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
                // The contact that reads back is closed while the output is off.
                let strange = back == q;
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
            }
            System::Door => {
                // IN1, IN2, QBAD_IN1, QBAD_IN2, OPEN_NEC, ACK_NEC, ACK, Q, ACK_REQ, DIAG, _OPENED, _ACK
                let shut = on(self, 0) && on(self, 1) && !on(self, 2) && !on(self, 3);
                if !on(self, 0) && !on(self, 1) || !on(self, 4) {
                    self.set_bit(at, off(10), true);
                }
                let ack = on(self, 6);
                let edge = ack && !on(self, 11);
                self.set_bit(at, off(11), ack);
                let ready = shut && on(self, 10);
                let q = ready && (on(self, 7) || !on(self, 5) || edge);
                if on(self, 7) && !q && on(self, 4) {
                    self.set_bit(at, off(10), !on(self, 0) && !on(self, 1));
                }
                self.set_bit(at, off(7), q);
                self.set_bit(at, off(8), ready && !q);
            }
            System::TwoHand => {
                // IN1, IN2, DISCTIME, Q, _ST, _RU, _BAD
                let (a, b) = (on(self, 0), on(self, 1));
                if !a && !b {
                    self.set_bit(at, off(5), false);
                    self.set_bit(at, off(6), false);
                }
                if (a || b) && !on(self, 5) {
                    self.set_bit(at, off(5), true);
                    begin(self, 4);
                }
                let span = self.read(there(2), Elem::Time).map_or(0, |v| v.int());
                let q = on(self, 3);
                if q && !(a && b) || !q && on(self, 5) && !(a && b) && since(self, 4) > span {
                    self.set_bit(at, off(6), true);
                }
                self.set_bit(at, off(3), a && b && !on(self, 6));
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
                if a != b && since(self, 11) > span {
                    self.set_bit(at, off(9), true);
                } else if a == b && on(self, 9) && (edge || !on(self, 5)) {
                    self.set_bit(at, off(9), false);
                }
                let fault = on(self, 9);
                self.set_bit(at, off(7), a && b && !fault);
                self.set_bit(at, off(8), fault && a == b && on(self, 5));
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
}
