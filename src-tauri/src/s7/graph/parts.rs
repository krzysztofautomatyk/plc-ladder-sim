//! One part of a network.

use super::*;

impl Low<'_, '_> {
    pub(super) fn part(&mut self, seat: &Seat) -> Res<()> {
        let part = seat.part;
        if !part.call.is_empty() {
            return self.guarded(seat, |s, args| {
                if s.b
                    .program
                    .code_names
                    .contains_key(&part.name.to_lowercase())
                {
                    let inst = match part.instance.is_empty() {
                        true => None,
                        false => match s.path(&path_of(&part.instance)?)? {
                            Target::At(place, _) => Some(place),
                            Target::Value(_) => None,
                        },
                    };
                    return s.block_call(&part.name, inst, args).map(|_| ());
                }
                if !part.instance.is_empty() {
                    return s.instance_call(
                        &path_of(&part.instance)?,
                        Some(part.name.clone()),
                        args,
                    );
                }
                s.instruction(&part.name, &args, &part.choices).map(|_| ())
            });
        }
        let lower = part.name.to_lowercase();
        match lower.as_str() {
            "a" | "o" | "x" => {
                let mut all = Vec::new();
                let count = part.card.unwrap_or(2).max(1);
                for i in 1..=count {
                    if let Some(e) = self.power(seat, &format!("in{i}"))? {
                        all.push(e);
                    }
                }
                let e = match lower.as_str() {
                    "a" => E::All(all),
                    "o" => E::Any(all),
                    _ => E::Odd(all),
                };
                self.emit(seat, "out", X::bool(e))
            }
            "contact" => {
                let flow = self.power(seat, "in")?.unwrap_or_else(yes);
                let e = self.power(seat, "operand")?.ok_or("without an operand")?;
                self.emit(seat, "out", X::bool(E::All(vec![flow, e])))
            }
            "not" => {
                let e = self.power(seat, "in")?.unwrap_or_else(yes);
                self.emit(seat, "out", X::bool(E::Not(Box::new(e))))
            }
            "pcontact" | "ncontact" => {
                let mut flow = self.power(seat, "pre")?;
                if flow.is_none() {
                    flow = self.power(seat, "in")?;
                }
                let e = self.power(seat, "operand")?.ok_or("without an operand")?;
                let edge = self.edge(seat, lower.starts_with('p'), "bit", e)?;
                self.emit(
                    seat,
                    "out",
                    X::bool(E::All(vec![flow.unwrap_or_else(yes), edge])),
                )
            }
            "pbox" | "nbox" => {
                let e = self.power(seat, "in")?.unwrap_or_else(yes);
                let edge = self.edge(seat, lower.starts_with('p'), "bit", e)?;
                self.emit(seat, "out", X::bool(edge))
            }
            "coil" | "negcoil" | "scoil" | "rcoil" | "pcoil" | "ncoil" => self.coil(seat, &lower),
            "sr" | "rs" => {
                let (set, reset) = if lower == "sr" {
                    ("s", "r1")
                } else {
                    ("s1", "r")
                };
                let mut set = self.power(seat, set)?;
                if set.is_none() {
                    // The box in LAD has the current itself at its first input.
                    set = self.power(seat, "in")?;
                }
                let reset = self.power(seat, reset)?;
                let path = self.variable(seat, "operand")?;
                let mut steps = [(set, true), (reset, false)];
                // The one that wins comes last.
                if lower == "rs" {
                    steps.reverse();
                }
                for (when, value) in steps {
                    if let Some(when) = when {
                        self.when(when, |s| s.assign(&path, X::bool(E::Const(V::B(value)))))?;
                    }
                }
                let q = self.look(seat, "operand")?;
                self.emit(seat, "q", q)
            }
            "move" | "s_move" => self.guarded_pins(seat, |s| {
                let x = s.pin(seat, "in")?.ok_or("without IN")?;
                let outs: Vec<&String> = seat.part.writes.keys().collect();
                for pin in outs {
                    s.emit(seat, pin, x.clone())?;
                }
                Ok(())
            }),
            "jump" | "jumpnot" => {
                let e = self.power(seat, "in")?.unwrap_or_else(yes);
                let e = if lower == "jump" {
                    e
                } else {
                    E::Not(Box::new(e))
                };
                let label = seat.read("label").ok_or("without a label")?.1.clone();
                self.jump(e, label.trim_matches(['"', '#']));
                Ok(())
            }
            "return" | "ret" => {
                let e = self.power(seat, "in")?.unwrap_or_else(yes);
                // The operand becomes ENO of the call; without one it is the current itself.
                let eno = self.power(seat, "operand")?.unwrap_or_else(yes);
                self.out
                    .push(S::If(vec![(e, vec![S::Eno(eno), S::Return])], vec![]));
                Ok(())
            }
            "trcoil" | "svcoil" | "ilcoil" => {
                let e = self.power(seat, "in")?;
                // A step without a supervision is never disturbed; everything else is fulfilled.
                let e = e.unwrap_or(E::Const(V::B(lower != "svcoil")));
                let reg = self.condition_reg();
                self.out.push(S::Reg(reg, e));
                Ok(())
            }
            "rtcoil" | "rt" | "reset_timer" | "ptcoil" | "pt" | "preset_timer" => {
                let e = self.power(seat, "in")?.unwrap_or_else(yes);
                let pin = ["timer", "operand"]
                    .into_iter()
                    .find(|p| seat.read(p).is_some());
                let at = match pin {
                    Some(pin) => self.address_of(seat, pin)?,
                    None => match self.path(&path_of(&part.instance)?)? {
                        Target::At(place, ty) => E::Addr(Box::new(place), ty),
                        Target::Value(_) => return Err("without a timer".into()),
                    },
                };
                let what = if lower.starts_with('r') {
                    E::Fun(F::ResetTimer, Elem::Bool, vec![at])
                } else {
                    let x = self.pin(seat, "pt")?.ok_or("without PT")?;
                    E::Fun(
                        F::PresetTimer,
                        Elem::Bool,
                        vec![at, self.conv(x, Elem::Time)?],
                    )
                };
                self.out
                    .push(S::If(vec![(e.clone(), vec![S::Eval(what)])], vec![]));
                self.drive(seat, "out", e);
                Ok(())
            }
            "inrange" | "outrange" | "in_range" | "out_range" => {
                let flow = self.power(seat, "pre")?.unwrap_or_else(yes);
                let low = self.pin(seat, "min")?.ok_or("without MIN")?;
                let x = self
                    .pin(seat, "in")?
                    .or(self.pin(seat, "val")?)
                    .ok_or("without VAL")?;
                let high = self.pin(seat, "max")?.ok_or("without MAX")?;
                let a = self.binary(Op::Ge, x.clone(), low)?;
                let b = self.binary(Op::Le, x, high)?;
                let within = E::All(vec![a.e, b.e]);
                let e = if lower.starts_with("in") {
                    within
                } else {
                    E::Not(Box::new(within))
                };
                self.emit(seat, "out", X::bool(E::All(vec![flow, e])))
            }
            "ok" | "notok" | "not_ok" => {
                let flow = self.power(seat, "in")?.unwrap_or_else(yes);
                let x = self.pin(seat, "operand")?.ok_or("without an operand")?;
                let f = self.conv(x, Elem::LReal)?;
                let good = E::Fun(F::Valid, Elem::Bool, vec![f]);
                let e = if lower == "ok" {
                    good
                } else {
                    E::Not(Box::new(good))
                };
                self.emit(seat, "out", X::bool(E::All(vec![flow, e])))
            }
            _ => self.other(seat, &lower),
        }
    }

    fn other(&mut self, seat: &Seat, lower: &str) -> Res<()> {
        let part = seat.part;
        if let Some(op) = relation(lower) {
            let flow = self.power(seat, "pre")?;
            let mut a = self.pin(seat, "in1")?.ok_or("without IN1")?;
            let mut b = self.pin(seat, "in2")?.ok_or("without IN2")?;
            let kind = part.choices.iter().find(|(k, _)| k == "SrcType");
            if let Some(e) = kind.and_then(|(_, v)| Elem::by_name(v)) {
                let letter = matches!(e, Elem::Char | Elem::WChar);
                let timed = |x: &X| match x.t {
                    crate::s7::lower::T::Agg(_) => true,
                    crate::s7::lower::T::Text => !letter,
                    _ => false,
                };
                if !timed(&a) && !timed(&b) {
                    a = X::el(self.conv(a, e)?, e);
                    b = X::el(self.conv(b, e)?, e);
                }
            }
            let x = self.binary(op, a, b)?;
            // The comparison itself, also while no current reaches it. An index that is worked out
            // is not read for the window alone: it could be wrong just then.
            if !["in1", "in2"].iter().any(|pin| self.wanders(seat, pin)) {
                self.show(part.id, "result", x.clone());
            }
            let e = match flow {
                Some(flow) => E::All(vec![flow, x.e]),
                None => x.e,
            };
            return self.emit(seat, "out", X::bool(e));
        }
        if !part.instance.is_empty() {
            let system = (instance_type(&part.name, "") != part.name).then(|| part.name.clone());
            // Timers have no EN; their first input is the current itself.
            return self.guarded(seat, |s, args| {
                let path = path_of(&part.instance)?;
                s.instance_call(&path, system.or(Some(part.name.clone())), args)?;
                // The frame of the box shows its output, also when nothing is connected there.
                if !part.writes.keys().any(|k| k.eq_ignore_ascii_case("q"))
                    && seat.reg("q").is_none()
                {
                    if let Ok(q) = operand(&format!("{}.Q", part.instance)).and_then(|q| s.ex(&q)) {
                        s.show(part.id, "q", q);
                    }
                }
                Ok(())
            });
        }
        let args = self.arguments(seat, false)?;
        if let Some(q) = self.coil_timer(&part.name, &args) {
            let q = q?;
            return self.emit(seat, "q", q);
        }
        self.guarded(seat, |s, args| {
            let x = s.instruction(&part.name, &args, &part.choices)?;
            if let Some(x) = x {
                // Nobody takes the value, but the box has run all the same.
                s.out.push(S::Eval(x.e));
            }
            Ok(())
        })
    }

    /// Whether the place of an operand is only known while the program runs.
    fn wanders(&self, seat: &Seat, pin: &str) -> bool {
        let text = seat.read(pin).map(|(_, text)| path_of(text));
        matches!(text, Some(Ok(path)) if path.segs.iter().any(moves))
    }

    fn edge(&mut self, seat: &Seat, rising: bool, memory: &str, e: E) -> Res<E> {
        let bit = self.address_of(seat, memory)?;
        let f = if rising { F::Rise } else { F::Fall };
        Ok(E::Fun(f, Elem::Bool, vec![bit, e]))
    }

    fn coil(&mut self, seat: &Seat, kind: &str) -> Res<()> {
        let flow = self.power(seat, "in")?.unwrap_or_else(yes);
        // The current goes through a coil as it came.
        let flow = match flow {
            E::Reg(_) => {
                self.show(seat.part.id, "in", X::bool(flow.clone()));
                flow
            }
            _ => {
                let reg = self.probe(seat.part.id, "in", Some(Elem::Bool));
                self.out.push(S::Reg(reg, flow));
                E::Reg(reg)
            }
        };
        let path = self.variable(seat, "operand")?;
        match kind {
            "coil" => self.assign(&path, X::bool(flow.clone()))?,
            "negcoil" => self.assign(&path, X::bool(E::Not(Box::new(flow.clone()))))?,
            "scoil" => self.when(flow.clone(), |s| s.assign(&path, X::bool(yes())))?,
            "rcoil" => match self.path(&path)? {
                Target::Value(_) => return Err("the reset of a timer".into()),
                Target::At(..) => {
                    self.when(flow.clone(), |s| {
                        s.assign(&path, X::bool(E::Const(V::B(false))))
                    })?;
                }
            },
            _ => {
                let edge = self.edge(seat, kind == "pcoil", "bit", flow.clone())?;
                self.assign(&path, X::bool(edge))?;
            }
        }
        self.look(seat, "operand")?;
        self.drive(seat, "out", flow);
        Ok(())
    }

    /// Statements that run only while the condition is there.
    pub fn when(&mut self, when: E, make: impl FnOnce(&mut Self) -> Res<()>) -> Res<()> {
        let mut worked = Ok(());
        let body = self.inside(|s| worked = make(s));
        self.out.push(S::If(vec![(when, body)], vec![]));
        worked
    }
}
