//! Finds what the names of a block mean, and gives every value its type.

mod calls;
mod expressions;
mod operands;
mod statements;

use super::build::{address, room, Address, Builder, Tag};
use super::ir::*;
use super::scl::{Arg, Callee, Ex, Op, Parser, Path, Root, Seg, St};
use super::types::{Elem, Section, Ty, TyId};
use super::value::{self, wrap, Kind, V};
use crate::tia::mirror::{Body, Item, Member};
use std::collections::HashMap;

pub type Res<T> = Result<T, String>;

/// The type of a value while it is on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum T {
    El(Elem),
    /// A number in the source, which takes the type of what it meets.
    Int,
    Real,
    Text,
    /// The address of a structure or array.
    Agg(TyId),
    /// The address of something whose type only comes with the call.
    Ptr,
    Timer(u32),
    Counter(u32),
}

#[derive(Debug, Clone)]
pub struct X {
    pub e: E,
    pub t: T,
}
impl X {
    pub fn el(e: E, elem: Elem) -> Self {
        Self { e, t: T::El(elem) }
    }

    pub fn bool(e: E) -> Self {
        Self::el(e, Elem::Bool)
    }

    pub fn int(n: i64) -> Self {
        Self {
            e: E::Const(V::I(n)),
            t: T::Int,
        }
    }

    pub fn elem(&self) -> Option<Elem> {
        match self.t {
            T::El(e) => Some(e),
            T::Int => Some(match &self.e {
                E::Const(V::I(n)) if i16::try_from(*n).is_err() => match i32::try_from(*n) {
                    Ok(_) => Elem::DInt,
                    Err(_) => Elem::LInt,
                },
                _ => Elem::Int,
            }),
            T::Real => Some(Elem::Real),
            _ => None,
        }
    }
}

/// Something that a name leads to.
#[derive(Debug, Clone)]
pub enum Target {
    At(Place, TyId),
    Value(X),
}

#[derive(Debug, Clone)]
enum Var {
    At(Slot, TyId),
    Ref(u32, TyId),
    Const(String, String),
}

/// What is handed to a pin: something in the text, or what another box gave.
#[derive(Debug, Clone)]
pub enum A {
    Ex(Ex),
    X(X),
}

#[derive(Debug, Clone)]
pub struct Named {
    pub name: String,
    pub out: bool,
    pub a: A,
}

pub struct Low<'b, 'a> {
    pub b: &'b mut Builder<'a>,
    pub index: usize,
    pub item: usize,
    pub code: Code,
    vars: HashMap<String, Var>,
    /// Where statements go that are being made.
    pub out: Vec<S>,
    pub net: u32,
    of: String,
    labels: HashMap<String, u32>,
    jumps: Vec<(usize, String)>,
    /// How deep the statement stands in others; a jump only finds the top.
    pub depth: u32,
    /// Values are remembered for the one who watches.
    pub watched: bool,
    temps: u32,
    /// The structure around the variable that was looked for last: where that
    /// variable begins in it, and its type.
    around: Option<(u32, TyId)>,
}

/// Bits from the begin of a value to a part of it: the last byte is the lowest one.
pub fn slice(elem: Elem, kind: char, n: u32) -> Option<(u32, Elem)> {
    let (size, part) = match kind {
        'X' => (1, Elem::Bool),
        'B' => (8, Elem::Byte),
        'W' => (16, Elem::Word),
        'D' => (32, Elem::DWord),
        _ => return None,
    };
    let all = elem.bits();
    if all < 8 || (n + 1).checked_mul(size)? > all {
        return None;
    }
    Some(match size {
        1 => (all - 8 - n / 8 * 8 + n % 8, part),
        _ => (all - (n + 1) * size, part),
    })
}
impl<'b, 'a> Low<'b, 'a> {
    pub fn new(b: &'b mut Builder<'a>, index: usize, item: &Item, body: &Body) -> Self {
        let code = b.program.codes.get(index).cloned().unwrap_or_default();
        let mut vars = HashMap::new();
        if let Some(s) = b.program.types.structure(code.inst) {
            for f in &s.fields {
                vars.insert(f.name.to_lowercase(), Var::At(Slot::Inst(f.off), f.ty));
            }
        }
        for p in &code.params {
            let var = match p.how {
                How::Slot(slot) => Var::At(slot, p.ty),
                How::Ref(n) => Var::Ref(n, p.ty),
            };
            // SCL gives back the value of a function under the name of the function.
            if p.section == "Return" {
                vars.insert(item.name.to_lowercase(), var.clone());
            }
            vars.insert(p.name.to_lowercase(), var);
        }
        let mut out = Self {
            b,
            index,
            item: item.id,
            code,
            vars,
            out: vec![],
            net: 0,
            of: String::new(),
            labels: HashMap::new(),
            jumps: vec![],
            depth: 0,
            watched: true,
            temps: 0,
            around: None,
        };
        let members = |name: &str| -> Vec<Member> {
            let own = body.sections.iter().filter(|s| s.name == name);
            own.flat_map(|s| s.members.clone()).collect()
        };
        let constants = members("Constant");
        for m in &constants {
            let var = Var::Const(m.start.clone(), m.r#type.clone());
            out.vars.insert(m.name.to_lowercase(), var);
        }
        out.temps = out.code.local.div_ceil(16) * 16;
        out.code.local = out.temps;
        let standard = body
            .facts
            .get("MemoryLayout")
            .is_some_and(|l| l == "Standard");
        for m in members("Temp") {
            let ty = match (m.r#type.to_lowercase().as_str(), m.members.is_empty()) {
                // Only a structure that is written out has members of its own.
                ("struct", _) | (_, false) => {
                    let one = [(Section::Static, &m)];
                    let (s, _) = out
                        .b
                        .program
                        .types
                        .structure_of(&one, &constants, &out.b.project);
                    s.fields.first().map_or(0, |f| f.ty)
                }
                _ => out.b.parse(&m.r#type, &constants),
            };
            let slot = out.local(ty);
            out.vars.insert(m.name.to_lowercase(), Var::At(slot, ty));
            let (Slot::Local(bit), Ty::El(e)) = (slot, out.ty(ty).clone()) else {
                continue;
            };
            if standard && item.class == "OB" {
                let name = m.name.to_uppercase();
                let what = match name.split_once('_').map_or("", |(_, rest)| rest) {
                    "SCAN_1" => Start::First,
                    "PREV_CYCLE" | "MIN_CYCLE" | "MAX_CYCLE" => Start::Cycle,
                    "OB_NUMBR" => Start::Number,
                    "DATE_TIME" => Start::Moment,
                    _ => continue,
                };
                out.code.starts.push((what, bit, e));
            }
        }
        out
    }

    pub fn note(&mut self, kind: &str, text: impl Into<String>) {
        self.b.note(kind, text, self.item, self.net);
    }

    /// Room for a value in the frame.
    pub fn local(&mut self, ty: TyId) -> Slot {
        let info = self.b.program.types.info(ty).clone();
        Slot::Local(room(&mut self.code.local, &info))
    }

    /// A register for a value of this type; without one it is a text.
    pub fn reg(&mut self, elem: Option<Elem>) -> u32 {
        // These two lose something on their way through the memory.
        let elem = elem.filter(|e| !matches!(e, Elem::S5Time | Elem::Dt));
        self.code.kinds.push(elem);
        self.code.regs += 1;
        self.code.regs - 1
    }

    pub fn ty(&self, id: TyId) -> &Ty {
        &self.b.program.types.info(id).ty
    }

    /// Where temporary variables begin in the frame.
    pub fn temps(&self) -> u32 {
        self.temps
    }

    pub fn elem_id(&self, e: Elem) -> TyId {
        self.b.program.types.elem(e)
    }

    /// A register that is only there for the window.
    fn shown(&mut self) -> u32 {
        self.code.shown += 1;
        SHOWN + self.code.shown - 1
    }

    /// Lets the window show a value beside a pin; it is worked out only for that.
    pub fn show(&mut self, part: u32, pin: &str, x: X) {
        let reg = self.shown();
        self.note_probe(reg, part, pin, x.elem());
        self.out.push(S::Reg(reg, x.e));
    }

    /// A register whose value the window shows beside a pin.
    pub fn probe(&mut self, part: u32, pin: &str, elem: Option<Elem>) -> u32 {
        // What a wire carries is a bit, also if nobody says so.
        let reg = self.reg(elem);
        self.note_probe(reg, part, pin, elem);
        reg
    }

    fn note_probe(&mut self, reg: u32, part: u32, pin: &str, elem: Option<Elem>) {
        let probe = Probe {
            net: self.net,
            part,
            pin: pin.into(),
            of: self.of.clone(),
            elem,
            ..Probe::default()
        };
        self.code.probes.push((reg, probe));
    }

    pub fn kept(&mut self, x: X, part: u32, pin: &str) -> X {
        if !matches!(x.t, T::El(_) | T::Int | T::Real | T::Text) {
            return x;
        }
        let reg = self.shown();
        self.note_probe(reg, part, pin, x.elem().filter(|_| x.t != T::Text));
        X {
            e: E::Keep(reg, Box::new(x.e)),
            t: x.t,
        }
    }

    // -----------------------------------------------------------------------
    // The whole block
    // -----------------------------------------------------------------------

    pub fn block(mut self, body: &Body) {
        if let Some(sequence) = &body.sequence {
            self.sequence(sequence, body);
        }
        let mut labels = 0;
        for (i, net) in body.networks.iter().enumerate() {
            self.net = i as u32 + 1;
            if net.graph.is_none() && net.text.is_none() {
                continue;
            }
            self.out.push(S::Line(self.net, 0));
            if let Some(graph) = &net.graph {
                self.graph(graph);
            }
            let Some(text) = net.text.as_ref().filter(|t| !t.trim().is_empty()) else {
                continue;
            };
            if net.language.ends_with("STL") {
                self.stl(text, labels);
                labels += 1;
                continue;
            }
            match Parser::program(text) {
                Ok(all) => {
                    for st in &all {
                        self.statement(st);
                    }
                }
                Err(e) => self.note("text", e),
            }
        }
        for (at, label) in std::mem::take(&mut self.jumps) {
            let to = self.labels.get(&label).copied();
            if to.is_none() {
                self.note("structure", format!("label {label}"));
            }
            if let Some(S::Jump(_, target)) = self.out.get_mut(at) {
                *target = to.unwrap_or(u32::MAX);
            }
        }
        self.code.body = self.out;
        if let Some(code) = self.b.program.codes.get_mut(self.index) {
            *code = self.code;
        }
    }

    pub fn label(&mut self, name: &str) {
        self.labels
            .insert(name.to_lowercase(), self.out.len() as u32);
    }

    pub fn jump(&mut self, when: E, label: &str) {
        if self.depth > 0 {
            return self.note("structure", format!("GOTO {label}"));
        }
        self.jumps.push((self.out.len(), label.to_lowercase()));
        self.out.push(S::Jump(when, u32::MAX));
    }

    /// Statements for later, for example inside of a branch.
    pub fn inside(&mut self, make: impl FnOnce(&mut Self)) -> Vec<S> {
        let before = std::mem::take(&mut self.out);
        self.depth += 1;
        make(self);
        self.depth -= 1;
        std::mem::replace(&mut self.out, before)
    }

    /// The same, for one condition of a sequence.
    pub fn condition(&mut self, of: &str, make: impl FnOnce(&mut Self)) -> Vec<S> {
        self.of = of.into();
        let out = self.inside(make);
        self.of.clear();
        out
    }
}
