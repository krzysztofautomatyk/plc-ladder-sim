//! Finds what the names of a block mean, and gives every value its type.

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

    pub fn statement(&mut self, st: &St) {
        match st {
            St::Assign(targets, value, at) => self.attempt(at.0, |s| {
                let x = s.ex(value)?;
                for path in targets {
                    s.assign(path, x.clone())?;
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

    fn constant(&mut self, ex: &Ex) -> Res<i64> {
        match self.ex(ex)?.e {
            E::Const(v) => Ok(v.int()),
            _ => Err("CASE needs constants".into()),
        }
    }

    pub fn bool(&mut self, ex: &Ex) -> Res<E> {
        let x = self.ex(ex)?;
        self.conv(x, Elem::Bool)
    }

    pub fn of(&mut self, ex: &Ex, elem: Elem) -> Res<E> {
        let x = self.ex(ex)?;
        self.conv(x, elem)
    }

    // -----------------------------------------------------------------------
    // Names
    // -----------------------------------------------------------------------

    pub fn literal(&mut self, text: &str) -> Res<X> {
        if text.to_ascii_uppercase().starts_with("P#") {
            return self.pointer(text);
        }
        let (v, kind) = value::literal(text).ok_or_else(|| format!("constant {text}"))?;
        let t = match kind {
            Kind::Int => T::Int,
            Kind::Real => T::Real,
            Kind::El(e) => T::El(e),
            Kind::Text => T::Text,
        };
        Ok(X { e: E::Const(v), t })
    }

    /// `P#DB10.DBX0.0 BYTE 20`
    fn pointer(&mut self, text: &str) -> Res<X> {
        let wrong = || format!("constant {text}");
        let mut words = text.get(2..).unwrap_or_default().split_whitespace();
        let start = words.next().ok_or_else(wrong)?;
        let (kind, count) = (words.next(), words.next());
        let (base, bit) = match address(start).ok_or_else(wrong)? {
            Address::Bits { area, bit, .. } => (area, bit),
            Address::Db {
                number: Some(n),
                bit,
                ..
            } => (*self.b.program.db_numbers.get(&n).ok_or_else(wrong)?, bit),
            _ => return Err(wrong()),
        };
        let place = Place {
            base: Base::Area(base),
            bit,
            idx: vec![],
        };
        let elem = kind
            .map_or(Some(Elem::Byte), Elem::by_name)
            .ok_or_else(wrong)?;
        let count: u32 = count.map_or(Ok(1), str::parse).map_err(|_| wrong())?;
        let ty = self
            .b
            .parse(&format!("Array[1..{count}] of {}", elem.name()), &[]);
        Ok(X {
            e: E::Addr(Box::new(place), ty),
            t: T::Agg(ty),
        })
    }

    pub fn path(&mut self, path: &Path) -> Res<Target> {
        let none = |base| Place {
            base,
            bit: 0,
            idx: vec![],
        };
        let (mut place, mut ty) = match &path.root {
            Root::Local(name) => match self.vars.get(&name.to_lowercase()).cloned() {
                Some(Var::At(Slot::Local(off), ty)) => (
                    Place {
                        bit: off,
                        ..none(Base::Local)
                    },
                    ty,
                ),
                Some(Var::At(Slot::Inst(off), ty)) => (
                    Place {
                        bit: off,
                        ..none(Base::Inst)
                    },
                    ty,
                ),
                Some(Var::Ref(n, ty)) => (none(Base::Ref(n)), ty),
                Some(Var::Const(text, kind)) => {
                    let mut x = self.literal(&text)?;
                    if let Some(elem) = Elem::by_name(&kind) {
                        x = X::el(self.conv(x, elem)?, elem);
                    }
                    return Ok(Target::Value(x));
                }
                None => return Err(format!("#{name}")),
            },
            Root::Global(name) => {
                let key = name.to_lowercase();
                if let Some(area) = self.b.program.db_names.get(&key).copied() {
                    let block = self.b.program.blocks.get((area - BLOCKS) as usize);
                    let ty = block.map_or(0, |b| b.ty);
                    if path.segs.is_empty() && !matches!(self.ty(ty), Ty::Struct(_)) {
                        return Err(format!("\"{name}\""));
                    }
                    (none(Base::Area(area)), ty)
                } else {
                    match self.b.program.tags.get(&key).cloned() {
                        Some(Tag::Var { ty, area, bit }) => (
                            Place {
                                bit,
                                ..none(Base::Area(area))
                            },
                            ty,
                        ),
                        Some(Tag::Const(text)) => return self.literal(&text).map(Target::Value),
                        Some(Tag::Timer(n)) => {
                            return Ok(Target::Value(X {
                                e: E::Const(V::I(i64::from(n))),
                                t: T::Timer(n),
                            }))
                        }
                        Some(Tag::Counter(n)) => {
                            return Ok(Target::Value(X {
                                e: E::Const(V::I(i64::from(n))),
                                t: T::Counter(n),
                            }))
                        }
                        // Numbers of the hardware: TIA Portal gives them out itself.
                        None if path.segs.is_empty() => {
                            if let Some(n) = self.b.module(name) {
                                return Ok(Target::Value(X::int(n)));
                            }
                            self.note("constant", name);
                            return Ok(Target::Value(X::int(0)));
                        }
                        None => return Err(format!("\"{name}\"")),
                    }
                }
            }
            Root::Absolute(text) => {
                let (base, bit, elem) = match address(text).ok_or_else(|| format!("%{text}"))? {
                    Address::Bits { area, bit, elem } => (Base::Area(area), bit, elem),
                    Address::Db {
                        number: Some(n),
                        bit,
                        elem,
                    } => {
                        let area = self.b.program.db_numbers.get(&n);
                        (
                            Base::Area(*area.ok_or_else(|| format!("%DB{n}"))?),
                            bit,
                            elem,
                        )
                    }
                    Address::Db { bit, elem, .. } => (Base::Opened(false), bit, elem),
                    Address::Local { bit, elem } => (Base::Local, bit + self.temps, elem),
                    Address::Timer(n) => {
                        return Ok(Target::Value(X {
                            e: E::Const(V::I(i64::from(n))),
                            t: T::Timer(n),
                        }))
                    }
                    Address::Counter(n) => {
                        return Ok(Target::Value(X {
                            e: E::Const(V::I(i64::from(n))),
                            t: T::Counter(n),
                        }))
                    }
                };
                (
                    Place {
                        base,
                        bit,
                        idx: vec![],
                    },
                    self.elem_id(elem),
                )
            }
        };
        for seg in &path.segs {
            (place, ty) = self.step(place, ty, seg)?;
        }
        Ok(Target::At(place, ty))
    }

    fn step(&mut self, mut place: Place, ty: TyId, seg: &Seg) -> Res<(Place, TyId)> {
        match (seg, self.ty(ty).clone()) {
            (Seg::Field(name), Ty::Struct(s)) => {
                let f = s
                    .field(name)
                    .ok_or_else(|| format!("{}.{name}", self.name(ty)))?;
                if f.section == Section::InOut && !matches!(self.ty(f.ty), Ty::El(_)) {
                    return Err(format!(
                        "{}.{name}: InOut of another instance",
                        self.name(ty)
                    ));
                }
                place.bit += f.off;
                Ok((place, f.ty))
            }
            // `#db.%DBW0`
            (Seg::Field(name), Ty::El(elem)) if name.starts_with("%DB") => {
                let Some(Address::Db { bit, elem: of, .. }) = address(name) else {
                    return Err(name.clone());
                };
                let number = E::Load(Box::new(place), elem);
                let base = Base::Number(Box::new(number));
                Ok((
                    Place {
                        base,
                        bit,
                        idx: vec![],
                    },
                    self.elem_id(of),
                ))
            }
            (Seg::Index(all), Ty::Array { dims, of, stride }) => {
                if dims.is_empty() {
                    let [one] = all.as_slice() else {
                        return Err("Array[*] with several indices".into());
                    };
                    let e = self.of(one, Elem::DInt)?;
                    place.idx.push(Idx {
                        e,
                        low: 0,
                        high: 0,
                        stride,
                        open: true,
                    });
                    return Ok((place, of));
                }
                if all.len() != dims.len() {
                    return Err(format!("{} with {} indices", self.name(ty), all.len()));
                }
                let mut step = stride;
                for (ex, (low, high)) in all.iter().zip(&dims).rev() {
                    match self.of(ex, Elem::DInt)? {
                        E::Const(v) => {
                            let n = v.int();
                            if n < *low || n > *high {
                                return Err(format!("{}: no element {n}", self.name(ty)));
                            }
                            place.bit += (n - low) as u32 * step;
                        }
                        e => place.idx.push(Idx {
                            e,
                            low: *low,
                            high: *high,
                            stride: step,
                            open: false,
                        }),
                    }
                    step = step.saturating_mul((high - low + 1) as u32);
                }
                Ok((place, of))
            }
            (Seg::Index(all), Ty::Text { max, wide }) => {
                let [one] = all.as_slice() else {
                    return Err("one index for a character".into());
                };
                let e = self.of(one, Elem::DInt)?;
                let (head, size, elem) = if wide {
                    (32, 16, Elem::WChar)
                } else {
                    (16, 8, Elem::Char)
                };
                place.bit += head;
                place.idx.push(Idx {
                    e,
                    low: 1,
                    high: i64::from(max),
                    stride: size,
                    open: false,
                });
                Ok((place, self.elem_id(elem)))
            }
            (Seg::Slice(kind, n), Ty::El(elem)) => {
                let found =
                    slice(elem, *kind, *n).ok_or_else(|| format!("{}.%{kind}{n}", elem.name()))?;
                place.bit += found.0;
                Ok((place, self.elem_id(found.1)))
            }
            (Seg::Field(name), _) => Err(format!("{}.{name}", self.name(ty))),
            (Seg::Index(_), _) => Err(format!("{}[]", self.name(ty))),
            (Seg::Slice(kind, n), _) => Err(format!("{}.%{kind}{n}", self.name(ty))),
        }
    }

    pub fn name(&self, ty: TyId) -> String {
        self.b.program.types.info(ty).name.clone()
    }

    pub fn load(&self, place: Place, ty: TyId) -> X {
        if let (Ty::El(e), Some(spot)) = (self.ty(ty), Spot::of(&place)) {
            return X::el(E::At(spot, *e), *e);
        }
        let place = Box::new(place);
        match self.ty(ty) {
            Ty::El(e) => X::el(E::Load(place, *e), *e),
            Ty::Text { max, wide } => X {
                e: E::Text(place, *max, *wide),
                t: T::Text,
            },
            Ty::Pointer => X {
                e: E::Addr(place, 0),
                t: T::Ptr,
            },
            _ => X {
                e: E::Addr(place, ty),
                t: T::Agg(ty),
            },
        }
    }

    // -----------------------------------------------------------------------
    // Values
    // -----------------------------------------------------------------------

    pub fn ex(&mut self, ex: &Ex) -> Res<X> {
        match ex {
            Ex::Lit(text) => self.literal(text),
            Ex::Var(path) => {
                let x = match self.path(path)? {
                    Target::At(place, ty) => self.load(place, ty),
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
    fn timer(&self, x: X) -> X {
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
    fn seen(&mut self, x: X, path: &Path) -> X {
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
            (T::El(from), E::Const(v)) => Ok(E::Const(super::exec::cast(&v, from, to))),
            (T::El(from), e) => Ok(E::Cast(from, to, Box::new(e))),
            (T::Int, E::Const(v)) => Ok(E::Const(match to {
                Elem::Bool => V::B(v.int() != 0),
                e if e.float() => V::F(v.int() as f64),
                e => V::I(wrap(v.int(), e)),
            })),
            (T::Int, e) => Ok(E::Cast(Elem::LInt, to, Box::new(e))),
            (T::Real, E::Const(v)) => Ok(E::Const(super::exec::cast(&v, Elem::LReal, to))),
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

    // -----------------------------------------------------------------------
    // Writing
    // -----------------------------------------------------------------------

    pub fn assign(&mut self, path: &Path, x: X) -> Res<()> {
        let Target::At(place, ty) = self.path(path)? else {
            return Err("a constant cannot be written".into());
        };
        let x = match *self.ty(ty) {
            // Shown as it is written, and not read again: an index can have changed.
            Ty::El(e) => {
                let v = self.conv(x, e)?;
                self.seen(X::el(v, e), path)
            }
            _ => x,
        };
        self.put(place, ty, x)
    }

    pub fn put(&mut self, place: Place, ty: TyId, x: X) -> Res<()> {
        let s = match self.ty(ty).clone() {
            Ty::El(e) => {
                let v = self.conv(x, e)?;
                match Spot::of(&place) {
                    Some(spot) => S::Put(spot, e, v),
                    None => S::Set(Box::new(place), e, v),
                }
            }
            Ty::Text { max, wide } => S::SetText(Box::new(place), max, wide, self.text(x)?),
            Ty::Struct(_) | Ty::Array { .. } => match x.t {
                T::Agg(from) => {
                    let bits = |ty| self.b.program.types.info(ty).bits;
                    let n = bits(ty).min(bits(from));
                    if n == 0 {
                        return Err(format!("{} := {}", self.name(ty), self.name(from)));
                    }
                    S::Copy(Box::new(place), n, x.e)
                }
                T::Ptr => S::Copy(Box::new(place), self.b.program.types.info(ty).bits, x.e),
                T::El(_) if self.is_dtl(ty) => {
                    let ns = self.conv(x, Elem::Ldt)?;
                    let to = E::Addr(Box::new(place), ty);
                    S::Eval(E::Fun(F::WriteDtl, Elem::Bool, vec![to, ns]))
                }
                _ => return Err(format!("a value for {}", self.name(ty))),
            },
            Ty::Pointer => {
                let to = E::Addr(Box::new(place), 0);
                S::Eval(E::Fun(
                    F::BlockMove,
                    Elem::Int,
                    vec![self.pointer_of(x)?, to],
                ))
            }
            _ => return Err(format!("a value for {}", self.name(ty))),
        };
        self.out.push(s);
        Ok(())
    }

    /// The address of a value; one without a place of its own gets one in the frame.
    pub fn pointer_of(&mut self, x: X) -> Res<E> {
        match x.t {
            T::Agg(_) | T::Ptr => Ok(x.e),
            T::Text => {
                if let E::Text(place, max, wide) = x.e {
                    let ty = self.b.parse(
                        &format!("{}[{max}]", if wide { "WString" } else { "String" }),
                        &[],
                    );
                    return Ok(E::Addr(place, ty));
                }
                let ty = self.b.parse("String", &[]);
                self.placed(ty, x)
            }
            _ => match x.e {
                E::Load(place, e) => Ok(E::Addr(place, self.elem_id(e))),
                E::At(spot, e) => Ok(E::Addr(Box::new(spot.place()), self.elem_id(e))),
                E::Keep(_, inner) => self.pointer_of(X { e: *inner, t: x.t }),
                _ => {
                    let e = x.elem().ok_or("a value without a type")?;
                    let ty = self.elem_id(e);
                    self.placed(ty, x)
                }
            },
        }
    }

    fn placed(&mut self, ty: TyId, x: X) -> Res<E> {
        let Slot::Local(bit) = self.local(ty) else {
            return Err("no room".into());
        };
        let place = Place {
            base: Base::Local,
            bit,
            idx: vec![],
        };
        self.put(place.clone(), ty, x)?;
        Ok(E::Addr(Box::new(place), ty))
    }

    pub fn value(&mut self, a: &A) -> Res<X> {
        match a {
            A::Ex(ex) => self.ex(ex),
            A::X(x) => Ok(x.clone()),
        }
    }

    /// Writes to where an output goes.
    pub fn give(&mut self, a: &A, x: X) -> Res<()> {
        match a {
            A::Ex(Ex::Var(path)) => self.assign(path, x),
            A::X(X { e: E::Reg(reg), .. }) => {
                self.out.push(S::Reg(*reg, x.e));
                Ok(())
            }
            _ => Err("an output needs a variable".into()),
        }
    }

    // -----------------------------------------------------------------------
    // Calls
    // -----------------------------------------------------------------------

    pub fn call(&mut self, callee: &Callee, args: &[Arg]) -> Res<Option<X>> {
        let named: Vec<Named> = args
            .iter()
            .map(|a| Named {
                name: a.name.clone().unwrap_or_default(),
                out: a.out,
                a: A::Ex(a.ex.clone()),
            })
            .collect();
        match callee {
            Callee::Name(name) => self.instruction(name, &named, &[]),
            Callee::Path(path) => {
                if let (Root::Global(name), true) = (&path.root, path.segs.is_empty()) {
                    if self.b.program.code_names.contains_key(&name.to_lowercase()) {
                        return self.block_call(name, None, named);
                    }
                }
                // `#timer.TON(...)`
                let mut path = path.clone();
                let method = match path.segs.last() {
                    Some(Seg::Field(name)) if super::types::instance_type(name, "") != *name => {
                        let name = name.clone();
                        path.segs.pop();
                        Some(name)
                    }
                    _ => None,
                };
                self.instance_call(&path, method, named)?;
                Ok(None)
            }
        }
    }

    /// A block or an instruction with the instance that stands above its box.
    pub fn instance_call(
        &mut self,
        path: &Path,
        method: Option<String>,
        args: Vec<Named>,
    ) -> Res<()> {
        let Target::At(place, ty) = self.path(path)? else {
            return Err("an instance is needed".into());
        };
        let Some(s) = self.b.program.types.structure(ty) else {
            return Err(format!("{} is no instance", self.name(ty)));
        };
        if let Some(fb) = s.fb.clone() {
            return self.block_call(&fb, Some(place), args).map(|_| ());
        }
        let system = method.or_else(|| s.system.clone());
        let Some(system) = system else {
            return Err(format!("{} is no instance", self.name(ty)));
        };
        self.system_call(&system, place, ty, args)
    }

    fn system_call(&mut self, name: &str, place: Place, ty: TyId, args: Vec<Named>) -> Res<()> {
        let kind = super::exec::System::by_name(name);
        if kind.is_none() {
            self.note("stub", name);
        }
        let s = self
            .b
            .program
            .types
            .structure(ty)
            .cloned()
            .unwrap_or_default();
        let part = |f: &super::types::Field| Place {
            bit: place.bit + f.off,
            ..place.clone()
        };
        // A timer takes its time over when its input changes, and not while it runs.
        let timer = kind.is_some_and(super::exec::System::is_timer);
        let mut inputs: Vec<&Named> = args.iter().filter(|a| !a.out).collect();
        inputs.sort_by_key(|a| timer && a.name.eq_ignore_ascii_case("PT"));
        for arg in inputs {
            // The buffers of a communication block have no place in its instance.
            let Some(f) = s.field(&arg.name) else {
                continue;
            };
            let x = self.value(&arg.a)?;
            let changes = s
                .field("IN")
                .zip(s.field("_IN"))
                .filter(|_| timer && f.name == "PT");
            if let Some((input, before)) = changes {
                let (now, before) = (
                    self.load(part(input), input.ty),
                    self.load(part(before), before.ty),
                );
                let when = E::Odd(vec![now.e, before.e]);
                let (place, ty) = (part(f), f.ty);
                self.when(when, |s| s.put(place, ty, x))?;
                continue;
            }
            self.put(part(f), f.ty, x)?;
        }
        if let Some(kind) = kind {
            let at = E::Addr(Box::new(place.clone()), ty);
            let kind = E::Const(V::I(kind as i64));
            self.out
                .push(S::Eval(E::Fun(F::System, Elem::Bool, vec![at, kind])));
        }
        for arg in args.iter().filter(|a| a.out) {
            let Some(f) = s.field(&arg.name) else {
                // For example the `CV` of a block that does nothing.
                continue;
            };
            let x = self.load(part(f), f.ty);
            self.give(&arg.a, x)?;
        }
        Ok(())
    }

    /// Hands the parameters over, runs the block and fetches what it gives back.
    pub fn block_call(
        &mut self,
        name: &str,
        inst: Option<Place>,
        args: Vec<Named>,
    ) -> Res<Option<X>> {
        let code = self.b.program.code_names.get(&name.to_lowercase()).copied();
        let code = code.ok_or_else(|| format!("\"{name}\""))?;
        let Some(target) = self.b.program.codes.get(code as usize) else {
            return Err(format!("\"{name}\""));
        };
        let params = target.params.clone();
        let (class, empty, named) = (target.class.clone(), target.empty, target.name.clone());
        if class == "FB" && inst.is_none() {
            return Err(format!("\"{name}\" without an instance"));
        }
        if empty {
            self.note("code", named);
        }
        let standard = self.b.standard.get(code as usize).copied().unwrap_or(false);
        let mut call = Call {
            code,
            site: self.code.calls,
            net: self.net,
            inst: inst.clone(),
            ins: vec![],
            outs: vec![],
            ret: None,
        };
        self.code.calls += 1;
        let given = |p: &Param, i: usize| {
            let by_name = args.iter().find(|a| a.name.eq_ignore_ascii_case(&p.name));
            // One without a name belongs to the first parameter.
            by_name.or_else(|| args.get(i).filter(|a| a.name.is_empty()))
        };
        for a in args.iter().filter(|a| !a.name.is_empty()) {
            if !params.iter().any(|p| p.name.eq_ignore_ascii_case(&a.name)) && !empty {
                self.note("name", format!("{name}.{}", a.name));
            }
        }
        let mut after: Vec<(A, X)> = Vec::new();
        let mut result = None;
        for (i, p) in params.iter().enumerate() {
            let arg = given(p, i).cloned();
            let writes = p.section != "Input";
            let ty = self.ty(p.ty).clone();
            if p.section == "Return" && arg.is_none() {
                match (p.how, &ty) {
                    (How::Slot(Slot::Local(off)), Ty::El(e)) => call.ret = Some((off, *e)),
                    (How::Ref(n), Ty::Text { .. } | Ty::Struct(_) | Ty::Array { .. }) => {
                        let Slot::Local(bit) = self.local(p.ty) else {
                            continue;
                        };
                        let place = Place {
                            base: Base::Local,
                            bit,
                            idx: vec![],
                        };
                        call.ins
                            .push(In::Ref(n, E::Addr(Box::new(place.clone()), p.ty)));
                        result = Some(self.load(place, p.ty));
                    }
                    _ => {}
                }
                continue;
            }
            let Some(arg) = arg else { continue };
            match (p.how, ty) {
                (How::Ref(n), ty) => {
                    let x = self.value(&arg.a)?;
                    if matches!(ty, Ty::Timer | Ty::Counter) {
                        continue;
                    }
                    let wrong = matches!(
                        (&ty, x.t),
                        (
                            Ty::Struct(_) | Ty::Array { .. },
                            T::El(_) | T::Int | T::Real
                        )
                    );
                    if wrong {
                        return Err(format!(
                            "{name}.{}: a value for {}",
                            p.name,
                            self.name(p.ty)
                        ));
                    }
                    let at = self.pointer_of(x)?;
                    call.ins.push(In::Ref(n, at));
                }
                (How::Slot(slot), Ty::El(e)) => {
                    let kept = standard && class == "FC" && matches!(arg.a, A::Ex(_));
                    if (p.section != "Output" && p.section != "Return") || kept {
                        let x = self.value(&arg.a)?;
                        // A box in the way of the current has nothing to hand in.
                        if !(writes && matches!(x.e, E::Reg(_))) {
                            let v = self.conv(x, e)?;
                            call.ins.push(In::El(slot, e, v));
                        }
                    }
                    // A constant at an input that is an output too takes nothing back.
                    let takes = matches!(&arg.a, A::Ex(Ex::Var(p)) if matches!(self.path(p), Ok(Target::At(..))))
                        || matches!(&arg.a, A::X(X { e: E::Reg(_), .. }) if p.section != "InOut");
                    if writes && takes {
                        let reg = self.reg(Some(e));
                        let mut worked = Ok(());
                        let then = self.inside(|s| worked = s.give(&arg.a, X::el(E::Reg(reg), e)));
                        worked?;
                        call.outs.push(Out {
                            from: slot,
                            elem: e,
                            reg,
                            then,
                        });
                    }
                }
                (How::Slot(slot), ty) => {
                    let Slot::Inst(off) = slot else { continue };
                    let bits = self.b.program.types.info(p.ty).bits;
                    if p.section == "Input" {
                        let x = self.value(&arg.a)?;
                        call.ins.push(match ty {
                            Ty::Text { max, wide } => In::Text(slot, max, wide, self.text(x)?),
                            _ => match x.t {
                                T::Agg(from) => In::Bits(
                                    slot,
                                    bits.min(self.b.program.types.info(from).bits),
                                    x.e,
                                ),
                                T::Ptr => In::Bits(slot, bits, x.e),
                                _ => {
                                    return Err(format!(
                                        "{name}.{}: a value for {}",
                                        p.name,
                                        self.name(p.ty)
                                    ))
                                }
                            },
                        });
                    } else if let Some(inst) = &inst {
                        let place = Place {
                            bit: inst.bit + off,
                            ..inst.clone()
                        };
                        after.push((arg.a.clone(), self.load(place, p.ty)));
                    }
                }
            }
        }
        let ret = call.ret;
        let call = E::Call(Box::new(call));
        if after.is_empty() && result.is_none() {
            if let Some((_, e)) = ret {
                return Ok(Some(X::el(call, e)));
            }
        }
        self.out.push(S::Eval(call));
        for (to, x) in after {
            self.give(&to, x)?;
        }
        Ok(result)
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
