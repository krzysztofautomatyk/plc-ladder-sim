//! Steps of a block and calls.

use super::*;

impl Cpu {
    // -----------------------------------------------------------------------
    // Statements
    // -----------------------------------------------------------------------

    pub(super) fn block(&mut self, body: &[S], prog: &Program) -> Ran<Flow> {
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
    pub(in crate::s7) fn step(&mut self, s: &S, prog: &Program) -> Ran<Flow> {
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

    pub(super) fn slot(&self, slot: Slot, callee: &Frame) -> Ptr {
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
    pub(super) fn call(&mut self, call: &Call, prog: &Program) -> Ran<V> {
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

    /// A block that somebody watches shows every value on its way, and the short way
    /// has no lines at which the forced variables get their values again.
    #[inline]
    pub(super) fn long(&self, frame: &Frame) -> bool {
        #[cfg(test)]
        if self.plain {
            return true;
        }
        frame.watched || !self.forces.is_empty()
    }
}
