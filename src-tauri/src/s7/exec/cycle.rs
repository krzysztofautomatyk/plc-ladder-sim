//! Scans, organization blocks and the clock.

use super::*;

impl Cpu {
    /// Runs the body of a block; the frame of the one who calls is lost.
    pub(in crate::s7) fn run(&mut self, frame: Frame, way: Way, prog: &Program) -> Ran<bool> {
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

    /// Gives the forced variables their values again.
    pub(super) fn hold(&mut self) {
        let forces = std::mem::take(&mut self.forces);
        for force in forces.values() {
            self.write(force.at, force.elem, &force.value);
        }
        self.forces = forces;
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
            (crate::s7::find::name_of(&self.program, at), area, byte)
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
        self.longer = false;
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
