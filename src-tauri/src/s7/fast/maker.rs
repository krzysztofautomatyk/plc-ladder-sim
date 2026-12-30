//! From steps to fast operations.

use super::*;

/// A call inside of a value: its frame would lie where the parameters already are.
fn calls(e: &E) -> bool {
    let mut found = false;
    crate::s7::lean::in_value(&mut e.clone(), &mut |e| found |= matches!(e, E::Call(_)));
    found
}

fn within(body: &[S]) -> bool {
    let mut found = false;
    for s in &mut body.to_vec() {
        crate::s7::lean::in_statement(s, &mut |e| found |= matches!(e, E::Call(_)));
    }
    found
}

fn leaves(body: &[S]) -> bool {
    body.iter().any(|s| match s {
        S::Exit | S::Continue => true,
        S::If(ways, or) => ways.iter().any(|(_, b)| leaves(b)) || leaves(or),
        S::Case(_, ways, or) => ways.iter().any(|(_, b)| leaves(b)) || leaves(or),
        _ => false,
    })
}
impl Maker<'_> {
    pub(super) fn op(&mut self, op: Op) -> usize {
        let last = self
            .out
            .ops
            .len()
            .checked_sub(1)
            .filter(|i| *i >= self.barrier);
        if let Some(before) = last.and_then(|i| self.out.ops.get_mut(i)) {
            match (op, *before) {
                // What was just written is still at hand.
                (Op::Load(a), Op::Store(b) | Op::MoveBit(_, b)) if a == b => {
                    return self.out.ops.len() - 1;
                }
                (Op::Store(b), Op::Load(a)) => {
                    *before = Op::MoveBit(a, b);
                    return self.out.ops.len() - 1;
                }
                _ => {}
            }
        }
        self.out.ops.push(op);
        self.out.lines.push(self.line);
        self.out.ops.len() - 1
    }

    /// The next step can be reached from elsewhere, so nothing is at hand there.
    fn here(&mut self) -> u32 {
        self.barrier = self.out.ops.len();
        self.out.ops.len() as u32
    }

    fn aim(&mut self, at: usize, to: u32) {
        if let Some(Op::Go(goal) | Op::GoIf(goal) | Op::GoIfNot(goal)) = self.out.ops.get_mut(at) {
            *goal = to;
        }
    }

    pub(super) fn at(&self, spot: Spot, bits: u32) -> Option<At> {
        let (base, off) = match spot {
            Spot::Area(area, bit) => {
                if bit.checked_add(bits)? > self.mem.bits(area) {
                    return None;
                }
                return At::new(ALL, self.mem.begin(area)?.checked_add(bit)?);
            }
            Spot::Local(bit) => (FRAME, bit),
            Spot::Inst(bit) => (INSTANCE, bit),
        };
        At::new(base, off)
    }

    pub(super) fn place(&self, p: &Place, bits: u32) -> Option<At> {
        if let Some(spot) = Spot::of(p) {
            return self.at(spot, bits);
        }
        match p.base {
            Base::Ref(n) if p.idx.is_empty() && (n as usize) < BASES - REFS as usize => {
                let at = At::new(REFS + n as u16, p.bit)?;
                let mut reach = self.reach.borrow_mut();
                let need = reach.len().max(n as usize + 1);
                reach.resize(need, 0);
                if let Some(r) = reach.get_mut(n as usize) {
                    *r = (*r).max(p.bit.checked_add(bits)?);
                }
                Some(at)
            }
            _ => None,
        }
    }

    /// A variable, where nothing has to be worked out to find it.
    fn variable(&self, e: &E, elem: Elem) -> Option<At> {
        match e {
            E::At(spot, own) if *own == elem => self.at(*spot, elem.bits()),
            E::Load(p, own) if *own == elem => self.place(p, elem.bits()),
            _ => None,
        }
    }

    pub(super) fn test(&mut self, e: &E) {
        self.out.tests.push(e.clone());
        let n = self.out.tests.len() as u32 - 1;
        self.op(Op::Test(n));
    }

    /// The value of a condition as the bit at hand.
    pub(super) fn bit(&mut self, e: &E) {
        if let Some(at) = self.variable(e, Elem::Bool) {
            self.op(Op::Load(at));
            return;
        }
        match e {
            E::Const(v) => {
                self.op(Op::Is(v.bool()));
            }
            E::Good => {
                self.op(Op::Good);
            }
            E::Not(inner) => match self.variable(inner, Elem::Bool) {
                Some(at) => {
                    self.op(Op::LoadNot(at));
                }
                None => {
                    self.bit(inner);
                    self.op(Op::Not);
                }
            },
            E::All(all) | E::Any(all) | E::Odd(all) if !all.is_empty() && self.depth < 60 => {
                let kind = match e {
                    E::All(_) => 0,
                    E::Any(_) => 1,
                    _ => 2,
                };
                for (i, x) in all.iter().enumerate() {
                    if i == 0 {
                        self.bit(x);
                        continue;
                    }
                    let not = match x {
                        E::Not(inner) => self.variable(inner, Elem::Bool),
                        _ => None,
                    };
                    let one = match (kind, self.variable(x, Elem::Bool), not) {
                        (0, Some(at), _) => Some(Op::And(at)),
                        (1, Some(at), _) => Some(Op::Or(at)),
                        (2, Some(at), _) => Some(Op::Xor(at)),
                        (0, _, Some(at)) => Some(Op::AndNot(at)),
                        (1, _, Some(at)) => Some(Op::OrNot(at)),
                        _ => None,
                    };
                    if let Some(op) = one {
                        self.op(op);
                        continue;
                    }
                    self.op(Op::Push);
                    self.depth += 1;
                    self.bit(x);
                    self.depth -= 1;
                    self.op(match kind {
                        0 => Op::PopAnd,
                        1 => Op::PopOr,
                        _ => Op::PopXor,
                    });
                }
            }
            E::Fun(f @ (F::Rise | F::Fall), _, args) => {
                let memory = match args.first() {
                    Some(E::Addr(p, _)) => self.place(p, 1),
                    _ => None,
                };
                match (memory, args.get(1)) {
                    (Some(at), Some(x)) => {
                        self.bit(x);
                        self.op(if *f == F::Rise {
                            Op::Rise(at)
                        } else {
                            Op::Fall(at)
                        });
                    }
                    _ => self.test(e),
                }
            }
            E::Bin(sign, elem, a, b) => {
                use Sign::*;
                let whole =
                    Whole::of(*elem).filter(|_| matches!(sign, Eq | Ne | Lt | Le | Gt | Ge));
                let pair = whole.and_then(|w| Some((w, self.variable(a, *elem)?)));
                let Some((w, a)) = pair else {
                    return self.test(e);
                };
                match (self.variable(b, *elem), b.as_ref()) {
                    (Some(b), _) => {
                        self.op(Op::Compare(*sign, w, a, b));
                    }
                    (_, E::Const(V::I(n))) if i32::try_from(*n).is_ok() => {
                        self.op(Op::CompareTo(*sign, w, a, *n as i32));
                    }
                    _ => self.test(e),
                }
            }
            _ => self.test(e),
        }
    }

    fn plain(&mut self, s: &S) {
        self.out.does.push(s.clone());
        let n = self.out.does.len() as u32 - 1;
        self.op(Op::Do(n));
    }

    /// Writes a value, or says that it needs the long way.
    fn put(&mut self, to: Option<At>, elem: Elem, e: &E) -> bool {
        let Some(to) = to else { return false };
        if elem == Elem::Bool {
            match e {
                E::Const(v) => {
                    self.op(if v.bool() { Op::On(to) } else { Op::Off(to) });
                }
                _ => {
                    self.bit(e);
                    self.op(Op::Store(to));
                }
            }
            return true;
        }
        if let E::Const(v) = e {
            let mut raw = [0u8; 8];
            if value::store(&mut raw, 0, elem, v).is_none() {
                return false;
            }
            let [a, b, c, d, ..] = raw;
            let op = match elem.bits() {
                8 => Op::Put8(to, a),
                16 => Op::Put16(to, u16::from_be_bytes([a, b])),
                32 => Op::Put32(to, u32::from_be_bytes([a, b, c, d])),
                _ => return false,
            };
            self.op(op);
            return true;
        }
        let Some(from) = self
            .variable(e, elem)
            .filter(|_| !matches!(elem, Elem::S5Time | Elem::Dt))
        else {
            return false;
        };
        let op = match elem.bits() {
            8 => Op::Move8(from, to),
            16 => Op::Move16(from, to),
            32 => Op::Move32(from, to),
            64 => Op::Move64(from, to),
            _ => return false,
        };
        self.op(op);
        true
    }

    fn statement(&mut self, s: &S) {
        match s {
            S::Line(net, line) => self.line = (*net, *line),
            S::Fresh => {
                self.op(Op::Fresh);
            }
            S::Return => {
                self.op(Op::End);
            }
            S::Put(spot, elem, e) => {
                let to = self.at(*spot, elem.bits());
                if !self.put(to, *elem, e) {
                    self.plain(s);
                }
            }
            S::Set(p, elem, e) => {
                let to = self.place(p, elem.bits());
                if !self.put(to, *elem, e) {
                    self.plain(s);
                }
            }
            S::If(ways, or) if !leaves(std::slice::from_ref(s)) => {
                let mut ends = Vec::new();
                let line = self.line;
                for (i, (when, body)) in ways.iter().enumerate() {
                    self.line = line;
                    self.bit(when);
                    let past = self.op(Op::GoIfNot(0));
                    body.iter().for_each(|s| self.statement(s));
                    if i + 1 < ways.len() || !or.is_empty() {
                        ends.push(self.op(Op::Go(0)));
                    }
                    let next = self.here();
                    self.aim(past, next);
                }
                or.iter().for_each(|s| self.statement(s));
                let end = self.here();
                ends.into_iter().for_each(|at| self.aim(at, end));
            }
            S::Eval(E::Call(call)) => {
                if !self.call(call) {
                    self.plain(s);
                }
            }
            _ => self.plain(s),
        }
    }

    pub(super) fn goal(&self, e: &E) -> Goal {
        let E::Addr(p, ty) = e else {
            return Goal::Value(e.clone());
        };
        if !p.idx.is_empty() {
            return Goal::Value(e.clone());
        }
        match p.base {
            Base::Area(area) => Goal::Area(Ptr {
                area,
                bit: p.bit,
                ty: *ty,
            }),
            Base::Local => Goal::Frame(p.bit, *ty),
            Base::Inst => Goal::Instance(p.bit, *ty),
            Base::Ref(n) => Goal::Ref(n, p.bit, *ty),
            _ => Goal::Value(e.clone()),
        }
    }

    fn call(&mut self, call: &Call) -> bool {
        // An output without a place in the frame, or one whose goal needs a call that would
        // lie where the block still has its outputs.
        if call
            .outs
            .iter()
            .any(|o| o.reg & SLOT == 0 || o.reg >= SHOWN || within(&o.then))
        {
            return false;
        }
        let Some(code) = self.program.codes.get(call.code as usize) else {
            return false;
        };
        let inst = match &call.inst {
            Some(p) => {
                let bits = self.program.types.info(code.inst).bits;
                let Some(at) = self.place(p, bits) else {
                    return false;
                };
                Some((at, self.goal(&E::Addr(Box::new(p.clone()), code.inst))))
            }
            None => None,
        };
        // Parameters go to where the frame of the block will be.
        let slot = |slot: Slot| match (slot, inst.as_ref()) {
            (Slot::Local(off), _) => At::new(FRAME, self.frame + off),
            (Slot::Inst(off), Some((at, _))) => at.on(off),
            _ => None,
        };
        let mut puts = Vec::new();
        let mut refs = Vec::new();
        for i in &call.ins {
            match i {
                // What a value changes must not move a goal that was found before it.
                In::El(..) if refs.iter().any(|(_, g)| matches!(g, Goal::Value(_))) => {
                    return false
                }
                In::El(to, elem, e) if !calls(e) => {
                    let Some(to) = slot(*to) else { return false };
                    puts.push((to, *elem, e));
                }
                In::Ref(n, e) if !calls(e) => refs.push((*n, self.goal(e))),
                _ => return false,
            }
        }
        let outs: Option<Vec<(At, &Out)>> =
            call.outs.iter().map(|o| Some((slot(o.from)?, o))).collect();
        let Some(outs) = outs else { return false };
        // A parameter that needs the long way is worked out into the frame by a statement,
        // and for that its place has to have a name.
        let named = |to: &Slot| match (to, &call.inst) {
            (Slot::Local(off), _) => Some(Spot::Local(self.frame + off)),
            (Slot::Inst(off), Some(p)) => Spot::of(&Place {
                bit: p.bit + off,
                ..p.clone()
            }),
            _ => None,
        };
        let mut long = Vec::new();
        for i in &call.ins {
            if let In::El(to, elem, e) = i {
                long.push((named(to), *elem, e));
            }
        }
        let begin = self.out.ops.len();
        let lists = (self.out.tests.len(), self.out.does.len());
        let n = self.out.targets.len() as u32;
        self.op(Op::Enter(n));
        for ((to, elem, e), (name, ..)) in puts.into_iter().zip(long) {
            if self.put(Some(to), elem, e) {
                continue;
            }
            let Some(name) = name else {
                self.out.ops.truncate(begin);
                self.out.lines.truncate(begin);
                self.out.tests.truncate(lists.0);
                self.out.does.truncate(lists.1);
                return false;
            };
            self.plain(&S::Put(name, elem, e.clone()));
        }
        self.out.targets.push(Target {
            code: call.code,
            net: call.net,
            site: call.site,
            inst,
            refs,
        });
        self.op(Op::Call(n));
        for (from, o) in outs {
            let Some(at) = o.reg.checked_sub(SLOT) else {
                continue;
            };
            let Some(to) = At::new(FRAME, at & !WIDE) else {
                continue;
            };
            let op = match o.elem.bits() {
                1 => {
                    self.op(Op::Load(from));
                    Op::Store(to)
                }
                8 => Op::Move8(from, to),
                16 => Op::Move16(from, to),
                32 => Op::Move32(from, to),
                _ => Op::Move64(from, to),
            };
            self.op(op);
            o.then.iter().for_each(|s| self.statement(s));
        }
        true
    }
}

pub fn make(program: &Program, mem: &Mem, body: &[S], frame: u32) -> Fast {
    let mut m = Maker {
        program,
        mem,
        frame,
        out: Fast::default(),
        line: (0, 0),
        depth: 0,
        barrier: 0,
        reach: Default::default(),
    };
    let mut begins = Vec::with_capacity(body.len() + 1);
    let mut jumps = Vec::new();
    let goals: std::collections::HashSet<u32> = body
        .iter()
        .filter_map(|s| {
            if let S::Jump(_, to) = s {
                Some(*to)
            } else {
                None
            }
        })
        .collect();
    for (i, s) in body.iter().enumerate() {
        begins.push(if goals.contains(&(i as u32)) {
            m.here()
        } else {
            m.out.ops.len() as u32
        });
        match s {
            S::Jump(_, u32::MAX) => {}
            S::Jump(when, to) => {
                m.bit(when);
                jumps.push((m.op(Op::GoIf(0)), *to));
            }
            s => m.statement(s),
        }
    }
    begins.push(m.here());
    for (at, to) in jumps {
        let to = begins
            .get(to as usize)
            .copied()
            .unwrap_or(m.out.ops.len() as u32);
        m.aim(at, to);
    }
    m.out.reach = m.reach.into_inner();
    m.out
}

pub(super) fn order(sign: Sign, a: i64, b: i64) -> bool {
    match sign {
        Sign::Eq => a == b,
        Sign::Ne => a != b,
        Sign::Lt => a < b,
        Sign::Le => a <= b,
        Sign::Gt => a > b,
        _ => a >= b,
    }
}
impl Mem {
    #[inline(always)]
    pub(super) fn test(&self, bit: u32) -> Option<bool> {
        self.bytes
            .get((bit >> 3) as usize)
            .map(|b| b >> (bit & 7) & 1 != 0)
    }
}
