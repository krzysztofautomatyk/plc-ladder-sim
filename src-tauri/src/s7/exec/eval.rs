//! Values of expressions.

use super::*;

impl Cpu {
    pub(super) fn spot(&self, spot: Spot) -> Ptr {
        match spot {
            Spot::Area(area, bit) => Ptr { area, bit, ty: 0 },
            Spot::Local(bit) => Ptr {
                area: LOCALS,
                bit: self.f.local + bit,
                ty: 0,
            },
            Spot::Inst(bit) => Ptr {
                bit: self.f.inst.bit + bit,
                ..self.f.inst
            },
        }
    }

    // -----------------------------------------------------------------------
    // Values
    // -----------------------------------------------------------------------

    /// Most values are a constant, a variable or a register, and need no more than this.
    #[inline]
    pub fn eval(&mut self, e: &E, prog: &Program) -> Ran<V> {
        match e {
            E::Const(v) => Ok(v.clone()),
            E::At(spot, elem) => match self.read(self.spot(*spot), *elem) {
                Some(v) => Ok(v),
                None => self.outside(*spot),
            },
            E::Reg(reg) => Ok(self
                .regs
                .get(self.f.regs + *reg as usize)
                .cloned()
                .unwrap_or_default()),
            E::Keep(_, inner) if !self.f.watched => self.eval_more(inner, prog),
            _ => self.eval_more(e, prog),
        }
    }

    /// The same for a bit, without a value around it.
    pub(crate) fn test(&mut self, e: &E, prog: &Program) -> Ran<bool> {
        match e {
            E::Const(v) => Ok(v.bool()),
            E::Reg(reg) => Ok(self
                .regs
                .get(self.f.regs + *reg as usize)
                .is_some_and(V::bool)),
            E::At(spot, Elem::Bool) => {
                let at = self.spot(*spot);
                let byte = self
                    .mem
                    .get(at.area as usize)
                    .and_then(|m| m.get((at.bit / 8) as usize));
                match byte {
                    Some(byte) => Ok(byte >> (at.bit % 8) & 1 == 1),
                    None => self.outside(*spot).map(|_| false),
                }
            }
            E::Keep(_, inner) if !self.f.watched => self.test(inner, prog),
            E::Not(inner) => Ok(!self.test(inner, prog)?),
            // All of them are worked out: one can have a memory of its own.
            E::All(all) => {
                let mut out = true;
                for e in all {
                    out &= self.test(e, prog)?;
                }
                Ok(out)
            }
            E::Any(all) => {
                let mut out = false;
                for e in all {
                    out |= self.test(e, prog)?;
                }
                Ok(out)
            }
            _ => Ok(self.eval_more(e, prog)?.bool()),
        }
    }

    #[cold]
    #[inline(never)]
    pub(super) fn outside(&mut self, spot: Spot) -> Ran<V> {
        let at = self.spot(spot);
        self.wrong("pointer", format!("{}.{}", at.bit / 8, at.bit % 8))
    }

    fn eval_more(&mut self, e: &E, prog: &Program) -> Ran<V> {
        Ok(match e {
            E::Const(_) | E::At(..) | E::Reg(_) => self.eval(e, prog)?,
            E::Not(_) | E::All(_) | E::Any(_) => V::B(self.test(e, prog)?),
            E::Load(place, elem) => match self.ptr(place, prog)? {
                Some(at) => match self.read(at, *elem) {
                    Some(v) => v,
                    None => self.wrong("pointer", format!("{}.{}", at.bit / 8, at.bit % 8))?,
                },
                None => V::None,
            },
            E::Text(place, max, wide) => match self.ptr(place, prog)? {
                Some(at) => {
                    let max = self.text_room(place, at, *max, prog);
                    let area = self.mem.get(at.area as usize);
                    match area.and_then(|m| value::load_text(m, at.bit, max, *wide)) {
                        Some(text) => V::S(text),
                        None => self.wrong("pointer", "")?,
                    }
                }
                None => V::None,
            },
            E::Addr(place, ty) => match self.ptr(place, prog)? {
                Some(mut at) => {
                    let whole = matches!(place.base, Base::Ref(_))
                        && place.bit == 0
                        && place.idx.is_empty();
                    if !(whole && at.ty != 0) {
                        at.ty = *ty;
                    }
                    V::P(at)
                }
                None => V::None,
            },
            E::Keep(reg, inner) => {
                let v = self.eval(inner, prog)?;
                if self.f.watched {
                    self.set_reg(*reg, v.clone());
                }
                v
            }
            E::Inv(elem, inner) => V::I(wrap(!self.eval(inner, prog)?.int(), *elem)),
            E::Odd(all) => {
                let mut out = false;
                for e in all {
                    out ^= self.test(e, prog)?;
                }
                V::B(out)
            }
            E::Bin(op, elem, a, b) => {
                let (a, b) = (self.eval(a, prog)?, self.eval(b, prog)?);
                self.binary(*op, *elem, &a, &b)
            }
            E::Same(equal, a, b) => {
                let (a, b) = (self.eval(a, prog)?, self.eval(b, prog)?);
                let bytes = |p: Ptr| {
                    let (at, n) = (
                        (p.bit / 8) as usize,
                        prog.types.info(p.ty).bits.div_ceil(8) as usize,
                    );
                    self.mem.get(p.area as usize)?.get(at..at + n)
                };
                let same = match (a.ptr().and_then(bytes), b.ptr().and_then(bytes)) {
                    (Some(x), Some(y)) => x == y,
                    _ => false,
                };
                V::B(same == *equal)
            }
            E::Cast(from, to, inner) => {
                let v = self.eval(inner, prog)?;
                let out = cast(&v, *from, *to);
                // A number that has no room in its new type is reported at ENO.
                let numbers = !from.pattern()
                    && !to.pattern()
                    && !from.float()
                    && !to.float()
                    && to.integer();
                if numbers && out.int() != v.int()
                    || from.float() && to.integer() && !fits(v.float(), *to)
                {
                    self.f.good = false;
                }
                out
            }
            E::Good => V::B(self.f.good),
            E::Fun(f, elem, args) => {
                let mut all = Vec::with_capacity(args.len());
                for e in args {
                    all.push(self.eval(e, prog)?);
                }
                self.fun(*f, *elem, &all, prog)?
            }
            E::Call(call) => self.call(call, prog)?,
        })
    }

    #[inline(never)]
    pub(super) fn binary(&mut self, op: Op, elem: Elem, a: &V, b: &V) -> V {
        use std::cmp::Ordering::*;
        let order = |o: Option<std::cmp::Ordering>| {
            V::B(match op {
                Op::Eq => o == Some(Equal),
                Op::Ne => o != Some(Equal),
                Op::Lt => o == Some(Less),
                Op::Le => matches!(o, Some(Less | Equal)),
                Op::Gt => o == Some(Greater),
                _ => matches!(o, Some(Greater | Equal)),
            })
        };
        let compares = matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge);
        if let (V::S(x), V::S(y)) = (a, b) {
            return order(Some(x.cmp(y)));
        }
        if elem.float() {
            let (x, y) = (a.float(), b.float());
            if compares {
                return order(x.partial_cmp(&y));
            }
            let out = match op {
                Op::Add => x + y,
                Op::Sub => x - y,
                Op::Mul => x * y,
                Op::Div => x / y,
                Op::Mod => x % y,
                Op::Pow => x.powf(y),
                _ => 0.0,
            };
            let out = if elem == Elem::Real {
                f64::from(out as f32)
            } else {
                out
            };
            self.f.good &= out.is_finite();
            return V::F(out);
        }
        let (x, y) = (a.int(), b.int());
        let long = matches!(elem, Elem::ULInt | Elem::LWord);
        if compares {
            return order(Some(if long {
                (x as u64).cmp(&(y as u64))
            } else {
                x.cmp(&y)
            }));
        }
        let exact = match op {
            Op::Add => x.checked_add(y),
            Op::Sub => x.checked_sub(y),
            Op::Mul => x.checked_mul(y),
            // The result of a division by zero is zero, and ENO says so.
            Op::Div if long => (x as u64).checked_div(y as u64).map(|n| n as i64),
            Op::Mod if long => (x as u64).checked_rem(y as u64).map(|n| n as i64),
            Op::Div => x.checked_div(y),
            Op::Mod => x.checked_rem(y),
            Op::And => Some(x & y),
            Op::Or => Some(x | y),
            Op::Xor => Some(x ^ y),
            _ => Some(0),
        };
        let out = exact.unwrap_or_else(|| match op {
            Op::Add => x.wrapping_add(y),
            Op::Sub => x.wrapping_sub(y),
            Op::Mul => x.wrapping_mul(y),
            _ => 0,
        });
        let kept = wrap(out, elem);
        self.f.good &= exact == Some(kept) || long && matches!(op, Op::And | Op::Or | Op::Xor);
        V::I(kept)
    }

    /// Nanoseconds since 1970 on the clock of the CPU.
    pub fn time(&self) -> i64 {
        self.clock
            .saturating_add(self.now.saturating_mul(1_000_000))
    }
}
