//! Fast operations at work.

use super::*;

impl Mem {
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
    pub(super) fn whole(&self, kind: Whole, bit: u32) -> Option<i64> {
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
    pub(crate) fn reaches(&self, fast: &Fast, refs: usize) -> bool {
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
    pub(crate) fn fast(&mut self, fast: &Fast, prog: &Program) -> Result<(), Halt> {
        let own = self.f;
        let mut bases = [NOWHERE; BASES];
        let begin = self.mem.begin(LOCALS).unwrap_or(NOWHERE);
        let inst = self.mem.begin(own.inst.area);
        for (at, base) in [
            (ALL, Some(0)),
            (FRAME, Some(begin.wrapping_add(own.local))),
            (INSTANCE, inst.map(|first| first.wrapping_add(own.inst.bit))),
        ] {
            if let (Some(place), Some(base)) = (bases.get_mut(usize::from(at)), base) {
                *place = base;
            }
        }
        let refs = self.refs.get(own.refs..).unwrap_or_default();
        for (base, r) in bases.iter_mut().skip(REFS as usize).zip(refs) {
            let Some(p) = r else { continue };
            *base = self
                .mem
                .begin(p.area)
                .map_or(NOWHERE, |first| first + p.bit);
        }
        let place = |at: At| {
            let base = bases.get((at.0 >> 27) as usize).copied();
            base.unwrap_or(NOWHERE).wrapping_add(at.0 & (FAR - 1))
        };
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
    pub(super) fn line(&mut self, fast: &Fast, at: usize) {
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
