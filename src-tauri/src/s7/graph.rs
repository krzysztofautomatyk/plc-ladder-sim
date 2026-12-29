//! Networks of LAD and FBD: every box works its outputs out once per call, in the order
//! in which the current flows.

mod calls;
mod parts;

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
}
