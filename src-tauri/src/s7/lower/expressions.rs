//! Operators, conversions and moments.

use super::*;

impl<'b, 'a> Low<'b, 'a> {
    // -----------------------------------------------------------------------
    // Values
    // -----------------------------------------------------------------------

    pub fn ex(&mut self, ex: &Ex) -> Res<X> {
        match ex {
            Ex::Lit(text) => self.literal(text),
            Ex::Var(path) => {
                let x = match self.path(path)? {
                    Target::At(place, ty) => self.fetch(place, ty),
                    Target::Value(x) => return Ok(self.timer(x)),
                };
                Ok(self.seen(x, path))
            }
            Ex::Not(inner) => {
                let x = self.ex(inner)?;
                Ok(match x.t {
                    T::El(e) if e != Elem::Bool => X::el(E::Inv(e, Box::new(x.e)), e),
                    T::Int => X::int(!x_const(&x)),
                    _ => X::bool(E::Not(Box::new(self.conv(x, Elem::Bool)?))),
                })
            }
            Ex::Neg(inner) => {
                let x = self.ex(inner)?;
                if let (T::Int | T::Real, E::Const(v)) = (x.t, &x.e) {
                    let v = if let V::F(f) = v {
                        V::F(-f)
                    } else {
                        V::I(v.int().wrapping_neg())
                    };
                    return Ok(X {
                        e: E::Const(v),
                        t: x.t,
                    });
                }
                let zero = if x.elem().is_some_and(Elem::float) {
                    X {
                        e: E::Const(V::F(-0.0)),
                        t: T::Real,
                    }
                } else {
                    X::int(0)
                };
                self.binary(Op::Sub, zero, x)
            }
            Ex::Bin(op, a, b) => {
                let (a, b) = (self.ex(a)?, self.ex(b)?);
                self.binary(*op, a, b)
            }
            Ex::Call(callee, args, _) => {
                let x = self.call(callee, args)?;
                x.ok_or_else(|| "a call without a value".into())
            }
        }
    }

    /// The bit of a timer or counter in a logic operation.
    pub(super) fn timer(&self, x: X) -> X {
        match x.t {
            T::Timer(n) => X::bool(E::Fun(
                F::S5Done,
                Elem::Bool,
                vec![E::Const(V::I(i64::from(n)))],
            )),
            T::Counter(n) => X::bool(E::Fun(
                F::CounterValue,
                Elem::Bool,
                vec![E::Const(V::I(i64::from(n)))],
            )),
            _ => x,
        }
    }

    /// Remembers a value of a text with the place where it stands.
    pub(super) fn seen(&mut self, x: X, path: &Path) -> X {
        if path.at.0 == 0 || self.net == 0 || !self.watched || !matches!(x.t, T::El(_) | T::Text) {
            return x;
        }
        let reg = self.shown();
        let probe = Probe {
            net: self.net,
            line: path.at.0,
            col: path.at.1,
            elem: x.elem(),
            of: self.of.clone(),
            ..Probe::default()
        };
        self.code.probes.push((reg, probe));
        X {
            e: E::Keep(reg, Box::new(x.e)),
            t: x.t,
        }
    }

    /// The type that an operation works in.
    pub fn common(&self, op: Op, a: &X, b: &X) -> Res<Elem> {
        use Elem::*;
        let (Some(x), Some(y)) = (a.elem(), b.elem()) else {
            return Err("values that do not go together".into());
        };
        let logic = matches!(op, Op::And | Op::Or | Op::Xor);
        let typed = |x: &X| matches!(x.t, T::El(_));
        let time = |e: Elem| matches!(e, Time | LTime | S5Time);
        let clock = |e: Elem| matches!(e, Tod | LTod | Dt | Ldt | Date);
        Ok(match (typed(a), typed(b)) {
            (false, false) if !logic => {
                if x.float() || y.float() {
                    Real
                } else if x.bits() > y.bits() {
                    x
                } else {
                    y
                }
            }
            (true, false) if x.float() || !y.float() => self.grown(op, x, b),
            (false, true) if y.float() || !x.float() => self.grown(op, y, a),
            (true, false) => Real,
            (false, true) => Real,
            _ if x == y => x,
            _ if x.float() || y.float() => {
                let long = [x, y]
                    .iter()
                    .any(|e| *e == LReal || (!e.float() && e.bits() > 32));
                if long {
                    LReal
                } else {
                    Real
                }
            }
            _ if clock(x) && time(y) || time(x) && clock(y) => {
                if clock(x) {
                    x
                } else {
                    y
                }
            }
            _ if clock(x) || clock(y) => {
                if x.bits() == 64 || y.bits() == 64 {
                    Ldt
                } else {
                    x
                }
            }
            _ if x == LTime || y == LTime => LTime,
            _ if time(x) || time(y) => Time,
            _ if logic || x.pattern() && y.pattern() => {
                let most = x.bits().max(y.bits());
                match most {
                    1 => Bool,
                    8 => Byte,
                    16 => Word,
                    32 => DWord,
                    _ => LWord,
                }
            }
            // A type that holds both: `UINT` and `INT` need a `DINT`.
            _ => {
                let bits = |e: Elem, other: Elem| match (e.signed(), other.signed()) {
                    (false, true) => e.bits() * 2,
                    _ => e.bits(),
                };
                let most = bits(x, y).max(bits(y, x));
                match (x.signed() || y.signed(), most) {
                    (_, 1) => Bool,
                    (true, ..=8) => SInt,
                    (true, ..=16) => Int,
                    (true, ..=32) => DInt,
                    (true, _) => LInt,
                    (false, ..=8) => USInt,
                    (false, ..=16) => UInt,
                    (false, ..=32) => UDInt,
                    (false, _) => ULInt,
                }
            }
        })
    }

    /// A number without a type takes that of the other side if it has room there.
    fn grown(&self, op: Op, of: Elem, literal: &X) -> Elem {
        let E::Const(v) = &literal.e else { return of };
        let n = v.int();
        if of.float()
            || !of.integer()
            || wrap(n, of) == n
            || matches!(op, Op::And | Op::Or | Op::Xor)
        {
            return of;
        }
        // `16#FFFF` beside a `WORD` is a pattern.
        if of.pattern() || n >= 0 && n >> of.bits().min(63) == 0 {
            return of;
        }
        if i32::try_from(n).is_ok() {
            Elem::DInt
        } else {
            Elem::LInt
        }
    }

    pub fn binary(&mut self, op: Op, a: X, b: X) -> Res<X> {
        use Op::*;
        let compares = matches!(op, Eq | Ne | Lt | Le | Gt | Ge);
        if a.t == T::Text || b.t == T::Text {
            let (Ok(x), Ok(y)) = (self.text(a), self.text(b)) else {
                return Err("a text beside something else".into());
            };
            if !compares {
                return Err("arithmetic with texts".into());
            }
            return Ok(X::bool(E::Bin(op, Elem::Bool, Box::new(x), Box::new(y))));
        }
        let (a, b) = (self.moment(a), self.moment(b));
        if let (T::Agg(x), T::Agg(_)) = (a.t, b.t) {
            if self.b.program.types.info(x).bits == 0 || !matches!(op, Eq | Ne) {
                return Err("structures that cannot be compared".into());
            }
            return Ok(X::bool(E::Same(op == Eq, Box::new(a.e), Box::new(b.e))));
        }
        if op == Pow {
            let long = a.elem() == Some(Elem::LReal) || b.elem() == Some(Elem::LReal);
            let e = if long { Elem::LReal } else { Elem::Real };
            let (x, y) = (self.conv(a, e)?, self.conv(b, e)?);
            return Ok(X::el(E::Bin(Pow, e, Box::new(x), Box::new(y)), e));
        }
        let e = self.common(op, &a, &b)?;
        let literal = matches!((a.t, b.t), (T::Int, T::Int));
        let timed = matches!(e, Elem::Time | Elem::LTime | Elem::S5Time);
        // A time times a number stays a time, and the number a number.
        let (x, y) = if timed && matches!(op, Mul | Div) {
            let whole = |x: &X| x.elem().filter(|e| !e.float()).is_some();
            if !whole(&a) || !whole(&b) {
                let ms = |s: &mut Self, x: X| match x.elem() {
                    Some(e) if e.float() => Ok(x.e),
                    _ => s.conv(
                        X {
                            e: x.e,
                            t: T::El(Elem::LInt),
                        },
                        Elem::LReal,
                    ),
                };
                let (x, y) = (ms(self, a)?, ms(self, b)?);
                let product = E::Bin(op, Elem::LReal, Box::new(x), Box::new(y));
                return Ok(X::el(E::Cast(Elem::LReal, e, Box::new(product)), e));
            }
            (a.e, b.e)
        } else {
            let clock = |e: Elem| {
                matches!(
                    e,
                    Elem::Tod | Elem::LTod | Elem::Dt | Elem::Ldt | Elem::Date
                )
            };
            if !compares && clock(e) {
                return self.moments(op, a, b);
            }
            (self.conv(a, e)?, self.conv(b, e)?)
        };
        if e == Elem::Bool && !compares {
            let both = vec![x, y];
            return Ok(X::bool(match op {
                And => E::All(both),
                Or => E::Any(both),
                Xor => E::Odd(both),
                _ => return Err("arithmetic with bits".into()),
            }));
        }
        if literal {
            if let (E::Const(x), E::Const(y)) = (&x, &y) {
                if let Some(v) = fold(op, x.int(), y.int()) {
                    return Ok(if compares {
                        X::bool(E::Const(V::B(v != 0)))
                    } else {
                        X::int(v)
                    });
                }
            }
        }
        let out = E::Bin(op, e, Box::new(x), Box::new(y));
        Ok(if compares {
            X::bool(out)
        } else {
            X::el(out, e)
        })
    }

    /// A day or time of day more or less a time, or what is between two of them.
    pub fn moments(&mut self, op: Op, a: X, b: X) -> Res<X> {
        let (Some(x), Some(y)) = (a.elem(), b.elem()) else {
            return Err("values that do not go together".into());
        };
        let time = |e: Elem| matches!(e, Elem::Time | Elem::LTime | Elem::S5Time) || e.integer();
        let long = |s: &mut Self, x: X, e: Elem| -> Res<E> {
            // All in nanoseconds, as `LDT` and `LTIME` count.
            match e {
                Elem::Tod | Elem::LTod => s.conv(x, Elem::LTod),
                Elem::Time | Elem::LTime | Elem::S5Time => s.conv(x, Elem::LTime),
                e if e.integer() => {
                    let ms = s.conv(x, Elem::Time)?;
                    s.conv(X::el(ms, Elem::Time), Elem::LTime)
                }
                _ => s.conv(x, Elem::Ldt),
            }
        };
        let (p, q) = (long(self, a, x)?, long(self, b, y)?);
        let sum = E::Bin(op, Elem::LInt, Box::new(p), Box::new(q));
        if !matches!(op, Op::Add | Op::Sub) {
            return Err("this operation with days".into());
        }
        if !time(x) && !time(y) {
            let narrow = E::Cast(Elem::LTime, Elem::Time, Box::new(sum));
            return Ok(X::el(narrow, Elem::Time));
        }
        let to = if time(x) { y } else { x };
        let from = if matches!(to, Elem::Tod | Elem::LTod) {
            Elem::LTod
        } else {
            Elem::Ldt
        };
        Ok(X::el(E::Cast(from, to, Box::new(sum)), to))
    }

    /// `DTL` is a structure, but a value where days are compared.
    pub fn moment(&self, x: X) -> X {
        match x.t {
            T::Agg(ty) if self.is_dtl(ty) => {
                X::el(E::Fun(F::ReadDtl, Elem::Ldt, vec![x.e]), Elem::Ldt)
            }
            _ => x,
        }
    }

    pub fn is_dtl(&self, ty: TyId) -> bool {
        self.b.program.types.info(ty).name == "DTL"
    }

    pub fn conv(&mut self, x: X, to: Elem) -> Res<E> {
        let x = self.moment(x);
        // The name of a data block stands for its number.
        if let (T::Agg(ty), E::Addr(place, _)) = (x.t, &x.e) {
            if let (Base::Area(area), 0, true) = (&place.base, place.bit, to.integer()) {
                let block = area
                    .checked_sub(BLOCKS)
                    .and_then(|i| self.b.program.blocks.get(i as usize));
                if let Some(block) = block.filter(|b| b.ty == ty) {
                    return Ok(E::Const(V::I(i64::from(block.number))));
                }
            }
        }
        match (x.t, x.e) {
            (T::El(from), e) if from == to => Ok(e),
            (T::El(from), E::Const(v)) => Ok(E::Const(crate::s7::exec::cast(&v, from, to))),
            (T::El(from), e) => Ok(E::Cast(from, to, Box::new(e))),
            (T::Int, E::Const(v)) => Ok(E::Const(match to {
                Elem::Bool => V::B(v.int() != 0),
                e if e.float() => V::F(v.int() as f64),
                e => V::I(wrap(v.int(), e)),
            })),
            (T::Int, e) => Ok(E::Cast(Elem::LInt, to, Box::new(e))),
            (T::Real, E::Const(v)) => Ok(E::Const(crate::s7::exec::cast(&v, Elem::LReal, to))),
            (T::Real, e) => Ok(E::Cast(Elem::LReal, to, Box::new(e))),
            (T::Text, E::Const(v)) if matches!(to, Elem::Char | Elem::WChar) => Ok(E::Const(V::I(
                v.text().chars().next().map_or(0, |c| c as i64),
            ))),
            (T::Text, e) if matches!(to, Elem::Char | Elem::WChar) => {
                Ok(E::Fun(F::CharOfText, to, vec![e]))
            }
            (T::Agg(ty), _) => Err(format!("{} as {}", self.name(ty), to.name())),
            _ => Err(format!("a value as {}", to.name())),
        }
    }

    pub fn text(&mut self, x: X) -> Res<E> {
        match x.t {
            T::Text => Ok(x.e),
            T::El(Elem::Char | Elem::WChar) => Ok(E::Fun(F::TextOfChar, Elem::Char, vec![x.e])),
            _ => Err("a text is needed".into()),
        }
    }
}

fn x_const(x: &X) -> i64 {
    match &x.e {
        E::Const(v) => v.int(),
        _ => 0,
    }
}

fn fold(op: Op, a: i64, b: i64) -> Option<i64> {
    Some(match op {
        Op::Add => a.checked_add(b)?,
        Op::Sub => a.checked_sub(b)?,
        Op::Mul => a.checked_mul(b)?,
        Op::Div => a.checked_div(b)?,
        Op::Mod => a.checked_rem(b)?,
        Op::And => a & b,
        Op::Or => a | b,
        Op::Xor => a ^ b,
        Op::Eq => i64::from(a == b),
        Op::Ne => i64::from(a != b),
        Op::Lt => i64::from(a < b),
        Op::Le => i64::from(a <= b),
        Op::Gt => i64::from(a > b),
        Op::Ge => i64::from(a >= b),
        Op::Pow => return None,
    })
}
