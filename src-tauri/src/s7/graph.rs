//! Networks of LAD and FBD: every box works its outputs out once per call, in the order
//! in which the current flows.

use super::ir::{E, F, S};
use super::lib::relation;
use super::lower::{Low, Named, Res, Target, A, X};
use super::scl::{Ex, Op, Parser, Path};
use super::types::{instance_type, Elem};
use super::value::V;
use crate::tia::mirror::{Graph, Part};
use std::collections::HashMap;

type Regs = HashMap<(u32, String), u32>;

fn yes() -> E {
    E::Const(V::B(true))
}

/// The box and the values at its pins.
struct Seat<'g> {
    graph: &'g Graph,
    part: &'g Part,
    regs: &'g Regs,
}

impl Seat<'_> {
    fn wires(&self, pin: &str) -> Vec<E> {
        let mut out = Vec::new();
        for (from, pin_from, to, pin_to) in &self.graph.wires {
            if *to != self.part.id || !pin_to.eq_ignore_ascii_case(pin) {
                continue;
            }
            out.push(match from {
                0 => yes(),
                _ => match self.regs.get(&(*from, pin_from.to_lowercase())) {
                    Some(reg) => E::Reg(*reg),
                    None => E::Const(V::B(false)),
                },
            });
        }
        out
    }

    fn read(&self, pin: &str) -> Option<(&String, &String)> {
        self.part
            .reads
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(pin))
    }

    fn negated(&self, pin: &str) -> bool {
        self.part
            .negated
            .iter()
            .any(|n| n.eq_ignore_ascii_case(pin))
    }

    fn reg(&self, pin: &str) -> Option<u32> {
        self.regs.get(&(self.part.id, pin.to_lowercase())).copied()
    }
}

fn operand(text: &str) -> Res<Ex> {
    // Beside a pin there is no line of a text.
    let mut ex = Parser::operand(text)?;
    if let Ex::Var(path) = &mut ex {
        path.at = (0, 0);
    }
    Ok(ex)
}

fn moves(seg: &super::scl::Seg) -> bool {
    matches!(seg, super::scl::Seg::Index(all) if !all.iter().all(|e| matches!(e, Ex::Lit(_))))
}

pub fn path_of(text: &str) -> Res<Path> {
    match operand(text)? {
        Ex::Var(path) => Ok(path),
        _ => Err(text.to_string()),
    }
}

impl Low<'_, '_> {
    pub fn graph(&mut self, graph: &Graph) {
        for label in &graph.labels {
            self.label(label);
        }
        if !graph.labels.is_empty() {
            // A jump arrives behind the line that names the network.
            self.out.push(S::Line(self.net, 0));
        }
        // A register for every output that a wire begins at.
        let mut regs = Regs::new();
        for (from, pin, ..) in &graph.wires {
            let key = (*from, pin.to_lowercase());
            if *from != 0 && !regs.contains_key(&key) {
                let reg = self.probe(*from, pin, Some(Elem::Bool));
                regs.insert(key, reg);
            }
        }
        let at: HashMap<u32, usize> = graph
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id, i))
            .collect();
        let mut done = vec![0u8; graph.parts.len()];
        let mut order = Vec::new();
        for start in 0..graph.parts.len() {
            // What feeds a box runs before it.
            let mut stack = vec![(start, false)];
            while let Some((i, fed)) = stack.pop() {
                let state = done.get(i).copied().unwrap_or(2);
                if fed {
                    if state != 2 {
                        order.push(i);
                        if let Some(d) = done.get_mut(i) {
                            *d = 2;
                        }
                    }
                    continue;
                }
                if state != 0 {
                    continue;
                }
                if let Some(d) = done.get_mut(i) {
                    *d = 1;
                }
                stack.push((i, true));
                let id = graph.parts.get(i).map_or(0, |p| p.id);
                let feeds = graph.wires.iter().filter(|w| w.2 == id && w.0 != 0);
                let feeds: Vec<usize> = feeds.filter_map(|w| at.get(&w.0).copied()).collect();
                stack.extend(feeds.into_iter().rev().map(|i| (i, false)));
            }
        }
        for i in order {
            let Some(part) = graph.parts.get(i) else {
                continue;
            };
            let seat = Seat {
                graph,
                part,
                regs: &regs,
            };
            if let Err(e) = self.part(&seat) {
                let text = if e == part.name.to_uppercase() || e.is_empty() {
                    part.name.clone()
                } else {
                    format!("{}: {e}", part.name)
                };
                self.note("instruction", text);
            }
        }
    }

    /// What is at an input; nothing if nothing is connected.
    fn pin(&mut self, seat: &Seat, pin: &str) -> Res<Option<X>> {
        let mut wires = seat.wires(pin);
        let x = if wires.len() == 1 {
            wires.pop().map(X::bool)
        } else if !wires.is_empty() {
            Some(X::bool(E::Any(wires)))
        } else if let Some((name, text)) = seat.read(pin) {
            let x = self.ex(&operand(text)?)?;
            Some(self.kept(x, seat.part.id, name))
        } else {
            None
        };
        let Some(x) = x else { return Ok(None) };
        if seat.negated(pin) {
            let e = self.conv(x, Elem::Bool)?;
            return Ok(Some(X::bool(E::Not(Box::new(e)))));
        }
        Ok(Some(x))
    }

    fn power(&mut self, seat: &Seat, pin: &str) -> Res<Option<E>> {
        match self.pin(seat, pin)? {
            Some(x) => self.conv(x, Elem::Bool).map(Some),
            None => Ok(None),
        }
    }

    fn drive(&mut self, seat: &Seat, pin: &str, e: E) {
        if let Some(reg) = seat.reg(pin) {
            let e = if seat.negated(pin) {
                E::Not(Box::new(e))
            } else {
                e
            };
            self.out.push(S::Reg(reg, e));
        }
    }

    /// Hands a value to the wires and operands of an output.
    fn emit(&mut self, seat: &Seat, pin: &str, x: X) -> Res<()> {
        let held = seat
            .part
            .writes
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(pin));
        let targets = held.map(|(_, v)| v.clone()).unwrap_or_default();
        if targets.is_empty() {
            if seat.reg(pin).is_some() {
                let e = self.conv(x, Elem::Bool)?;
                self.drive(seat, pin, e);
            }
            return Ok(());
        }
        let shown = x.elem();
        let mut x = x;
        if seat.negated(pin) {
            x = X::bool(E::Not(Box::new(self.conv(x, Elem::Bool)?)));
        }
        // Worked out once, however many places it goes to; a constant needs no working out.
        if matches!(x.e, E::Const(_)) {
            self.show(seat.part.id, pin, x.clone());
        } else if shown.is_some() || x.t == super::lower::T::Text {
            let reg = self.probe(seat.part.id, pin, shown);
            self.out.push(S::Reg(reg, x.e));
            x = X {
                e: E::Reg(reg),
                t: if x.t == super::lower::T::Int {
                    super::lower::T::El(Elem::DInt)
                } else {
                    x.t
                },
            };
        }
        if let Some(reg) = seat.reg(pin) {
            let e = self.conv(x.clone(), Elem::Bool)?;
            self.out.push(S::Reg(reg, e));
        }
        for text in &targets {
            self.assign(&path_of(text)?, x.clone())?;
        }
        Ok(())
    }

    fn variable(&mut self, seat: &Seat, pin: &str) -> Res<Path> {
        let (_, text) = seat.read(pin).ok_or_else(|| format!("without {pin}"))?;
        path_of(text)
    }

    fn address_of(&mut self, seat: &Seat, pin: &str) -> Res<E> {
        let path = self.variable(seat, pin)?;
        match self.path(&path)? {
            Target::At(place, ty) => Ok(E::Addr(Box::new(place), ty)),
            Target::Value(_) => Err(format!("{pin}: a constant")),
        }
    }

    /// Shows what a variable above a box holds after the box has run.
    fn look(&mut self, seat: &Seat, pin: &str) -> Res<X> {
        let path = self.variable(seat, pin)?;
        let x = self.ex(&Ex::Var(path))?;
        self.show(seat.part.id, pin, x.clone());
        Ok(x)
    }

    fn part(&mut self, seat: &Seat) -> Res<()> {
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
                    super::lower::T::Agg(_) => true,
                    super::lower::T::Text => !letter,
                    _ => false,
                };
                if !timed(&a) && !timed(&b) {
                    a = X::el(self.conv(a, e)?, e);
                    b = X::el(self.conv(b, e)?, e);
                }
            }
            let x = self.binary(op, a, b)?;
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
                s.instance_call(&path, system.or(Some(part.name.clone())), args)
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

    /// The pins of a box as arguments.
    fn arguments(&mut self, seat: &Seat, wired: bool) -> Res<Vec<Named>> {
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
    fn guarded(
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

    fn guarded_pins(&mut self, seat: &Seat, make: impl FnOnce(&mut Self) -> Res<()>) -> Res<()> {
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
