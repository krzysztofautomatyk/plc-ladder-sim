//! Statements of a block.

use super::*;

impl<'b, 'a> Low<'b, 'a> {
    // -----------------------------------------------------------------------
    // SCL
    // -----------------------------------------------------------------------

    fn attempt(&mut self, line: u32, work: impl FnOnce(&mut Self) -> Res<()>) {
        self.out.push(S::Line(self.net, line));
        if let Err(e) = work(self) {
            self.note(
                "instruction",
                if line > 0 { format!("{line}: {e}") } else { e },
            );
        }
    }

    /// STEP 7 does not compile `Int := Real` or `Int := DInt` without a conversion
    /// that is written out. Here it runs and loses what does not fit, so it is said.
    fn narrow(&mut self, path: &Path, value: &Ex, x: &X, line: u32) {
        let Ok(Target::At(_, ty)) = self.path(path) else {
            return;
        };
        let (T::El(from), Ty::El(to)) = (x.t, self.ty(ty)) else {
            return;
        };
        let to = *to;
        let number = |e: Elem| e.float() || (e.integer() && !e.pattern());
        let fraction = from.float() && !to.float();
        let size = from.float() == to.float() && from.bits() > to.bits();
        // What STEP 7 takes the result of a calculation for, only STEP 7 knows.
        let plain = from.float() || matches!(value, Ex::Var(_));
        if number(from) && number(to) && plain && (fraction || size) {
            let (from, to) = (from.name(), to.name());
            self.note("narrow", format!("{line}: {from} → {to}"));
        }
    }

    pub fn statement(&mut self, st: &St) {
        match st {
            St::Assign(targets, value, at) => self.attempt(at.0, |s| {
                let x = s.ex(value)?;
                for path in targets {
                    s.assign(path, x.clone())?;
                    s.narrow(path, value, &x, at.0);
                }
                Ok(())
            }),
            St::Eno(value) => self.attempt(0, |s| {
                let e = s.bool(value)?;
                s.out.push(S::Eno(e));
                Ok(())
            }),
            St::Call(ex, at) => self.attempt(at.0, |s| {
                if let Ex::Call(callee, args, _) = ex {
                    if let Some(x) = s.call(callee, args)? {
                        s.out.push(S::Eval(x.e));
                    }
                }
                Ok(())
            }),
            St::If(ways, or, at) => self.attempt(at.0, |s| {
                let mut out = Vec::new();
                for (when, body) in ways {
                    let when = s.bool(when)?;
                    out.push((when, s.inside(|s| body.iter().for_each(|b| s.statement(b)))));
                }
                let or = s.inside(|s| or.iter().for_each(|b| s.statement(b)));
                s.out.push(S::If(out, or));
                Ok(())
            }),
            St::Case(of, ways, or, at) => self.attempt(at.0, |s| {
                let of = s.ex(of)?;
                let of = match of.t {
                    T::El(e) if !e.float() => of.e,
                    T::Int => of.e,
                    _ => return Err("CASE needs a whole number".into()),
                };
                let mut out = Vec::new();
                for (values, body) in ways {
                    let mut ranges = Vec::new();
                    for (low, high) in values {
                        ranges.push((s.constant(low)?, s.constant(high)?));
                    }
                    out.push((
                        ranges,
                        s.inside(|s| body.iter().for_each(|b| s.statement(b))),
                    ));
                }
                let or = s.inside(|s| or.iter().for_each(|b| s.statement(b)));
                s.out.push(S::Case(of, out, or));
                Ok(())
            }),
            St::For(var, from, to, by, body, at) => self.attempt(at.0, |s| {
                let Target::At(place, ty) = s.path(var)? else {
                    return Err("FOR needs a variable".into());
                };
                let Ty::El(elem) = *s.ty(ty) else {
                    return Err("FOR needs a whole number".into());
                };
                let from = s.of(from, elem)?;
                let to = s.of(to, elem)?;
                let by = match by {
                    Some(by) => s.of(by, elem)?,
                    None => E::Const(V::I(1)),
                };
                let body = s.inside(|s| body.iter().for_each(|b| s.statement(b)));
                s.out.push(S::For(Box::new(For {
                    var: place,
                    elem,
                    from,
                    to,
                    by,
                    body,
                })));
                Ok(())
            }),
            St::While(when, body, at) => self.attempt(at.0, |s| {
                let when = s.bool(when)?;
                let body = s.inside(|s| body.iter().for_each(|b| s.statement(b)));
                s.out.push(S::While(when, body));
                Ok(())
            }),
            St::Repeat(body, until, at) => self.attempt(at.0, |s| {
                let body = s.inside(|s| body.iter().for_each(|b| s.statement(b)));
                let until = s.bool(until)?;
                s.out.push(S::Repeat(body, until));
                Ok(())
            }),
            St::Label(name) => match self.depth {
                0 => self.label(name),
                _ => self.note("structure", format!("label {name}")),
            },
            St::Goto(name) => self.jump(E::Const(V::B(true)), name),
            St::Exit => self.out.push(S::Exit),
            St::Continue => self.out.push(S::Continue),
            St::Return => self.out.push(S::Return),
        }
    }
}
