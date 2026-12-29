//! Arguments of a call.

use super::*;

impl Low<'_, '_> {
    /// The pins of a box as arguments.
    pub(super) fn arguments(&mut self, seat: &Seat, wired: bool) -> Res<Vec<Named>> {
        let part = seat.part;
        let mut out: Vec<Named> = Vec::new();
        let skip = |name: &str| name.eq_ignore_ascii_case("en") || name.eq_ignore_ascii_case("eno");
        for (name, text) in &part.reads {
            if skip(name) {
                continue;
            }
            let ex = operand(text)?;
            let writes = part
                .pins
                .iter()
                .any(|(n, section, _)| n == name && section != "Input");
            let system = part.call.is_empty();
            // Shown beside the pin, unless the box needs the place and not the value.
            let a = match &ex {
                Ex::Var(_) if writes || seat.negated(name) => {
                    if let Some(x) = self.ex(&ex).ok().filter(|x| writes && x.elem().is_some()) {
                        self.show(part.id, name, x);
                    }
                    A::Ex(ex)
                }
                Ex::Var(path) if !system || !part.instance.is_empty() => match self.path(path) {
                    Ok(Target::At(..)) => {
                        let x = self.ex(&ex)?;
                        A::X(self.kept(x, part.id, name))
                    }
                    _ => A::Ex(ex),
                },
                Ex::Var(_) => {
                    if let Ok(x) = self.ex(&ex) {
                        if x.elem().is_some() {
                            self.show(part.id, name, x);
                        }
                    }
                    A::Ex(ex)
                }
                _ => A::Ex(ex),
            };
            let a = match seat.negated(name) {
                true => A::X(self.pin(seat, name)?.ok_or("")?),
                false => a,
            };
            out.push(Named {
                name: name.clone(),
                out: false,
                a,
            });
        }
        let mut seen: Vec<&str> = Vec::new();
        for (_, _, to, name) in &seat.graph.wires {
            if *to == part.id && !skip(name) && !seen.contains(&name.as_str()) {
                seen.push(name);
                if let Some(x) = self.pin(seat, name)? {
                    out.push(Named {
                        name: name.clone(),
                        out: false,
                        a: A::X(x),
                    });
                }
            }
        }
        if wired {
            for (name, targets) in &part.writes {
                if skip(name) {
                    continue;
                }
                for text in targets {
                    out.push(Named {
                        name: name.clone(),
                        out: true,
                        a: A::Ex(operand(text)?),
                    });
                }
            }
            for ((id, name), reg) in seat.regs {
                if *id == part.id && !skip(name) {
                    let a = A::X(X::bool(E::Reg(*reg)));
                    out.push(Named {
                        name: name.clone(),
                        out: true,
                        a,
                    });
                }
            }
        }
        Ok(out)
    }

    /// Runs a box while there is current at EN, and says at ENO how it went.
    pub(super) fn guarded(
        &mut self,
        seat: &Seat,
        make: impl FnOnce(&mut Self, Vec<Named>) -> Res<()>,
    ) -> Res<()> {
        self.guarded_pins(seat, |s| {
            let args = s.arguments(seat, true)?;
            make(s, args)?;
            // What the outputs hold now.
            for (pin, targets) in &seat.part.writes {
                let Some(text) = targets.first() else {
                    continue;
                };
                let ex = operand(text)?;
                // One with an index that is worked out is not read twice.
                if matches!(&ex, Ex::Var(p) if p.segs.iter().any(moves)) {
                    continue;
                }
                let x = s.ex(&ex);
                if let Some(x) = x.ok().filter(|x| x.elem().is_some()) {
                    s.show(seat.part.id, pin, x);
                }
            }
            Ok(())
        })
    }

    pub(super) fn guarded_pins(
        &mut self,
        seat: &Seat,
        make: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<()> {
        let en = self.power(seat, "en")?;
        let mut worked = Ok(());
        let mut body = self.inside(|s| worked = make(s));
        let eno = seat.reg("eno");
        if eno.is_some() {
            body.insert(0, S::Fresh);
            let before = std::mem::replace(&mut self.out, body);
            self.drive(seat, "eno", E::Good);
            body = std::mem::replace(&mut self.out, before);
        }
        let Some(en) = en else {
            self.out.extend(body);
            return worked;
        };
        let reg = self.probe(seat.part.id, "en", Some(Elem::Bool));
        self.out.push(S::Reg(reg, en));
        let before = std::mem::take(&mut self.out);
        self.drive(seat, "eno", E::Const(V::B(false)));
        let or = std::mem::replace(&mut self.out, before);
        self.out.push(S::If(vec![(E::Reg(reg), body)], or));
        worked
    }
}
