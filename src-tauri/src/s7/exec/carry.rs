//! A changed program takes over the state of the one that runs. Nothing goes by its place in
//! the memory: a new member moves all that stand behind it, so everything goes by its name.

use super::*;
use crate::s7::find;
use crate::s7::types::{Section, TyId};
use std::collections::{BTreeSet, HashMap};

/// More names than that nobody reads.
const MAX_NAMES: usize = 100;

/// What did not come over as it was.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Carried {
    /// Variables that begin with their start value: they are new or have another type.
    pub fresh: Vec<String>,
    /// Data blocks whose structure has changed. A real CPU can give all of their variables
    /// the start values.
    pub changed: Vec<String>,
    /// Sequences of which an active step is gone.
    pub steps: Vec<String>,
    /// Forced variables that the new program does not have, or has with another type.
    pub forces: Vec<String>,
}

fn name(list: &mut Vec<String>, name: String) {
    if list.len() < MAX_NAMES && !list.contains(&name) {
        list.push(name);
    }
}

/// The index of an element as the program writes it: `[2, 1]`.
fn index(dims: &[(i64, i64)], element: u32) -> String {
    let mut rest = i64::from(element);
    let mut parts: Vec<String> = Vec::new();
    for (low, high) in dims.iter().rev() {
        let size = (high - low + 1).max(1);
        parts.push((low + rest % size).to_string());
        rest /= size;
    }
    parts.reverse();
    format!("[{}]", parts.join(", "))
}

/// The sequence in the code of a function block.
fn sequencer<'a>(program: &'a Program, fb: Option<&String>) -> Option<&'a Sequencer> {
    let code = program.codes.get(*program.code_names.get(fb?)? as usize)?;
    code.body.iter().find_map(|s| match s {
        S::Sequence(q) => Some(q.as_ref()),
        _ => None,
    })
}

struct Carrier<'a> {
    old: &'a Cpu,
    from: &'a Program,
    to: &'a Program,
    mem: &'a mut Mem,
    marks: BTreeMap<(u32, u32), sequence::Marks>,
    /// Pairs of types that lie in the memory alike.
    alike: HashMap<(TyId, TyId), bool>,
    /// Types with a sequence somewhere inside.
    graphs: HashMap<TyId, bool>,
    path: Vec<String>,
    out: Carried,
}

impl Carrier<'_> {
    fn alike(&mut self, a: TyId, b: TyId) -> bool {
        if let Some(known) = self.alike.get(&(a, b)) {
            return *known;
        }
        let (from, to) = (self.from, self.to);
        let (x, y) = (from.types.info(a), to.types.info(b));
        let same = x.bits == y.bits
            && match (&x.ty, &y.ty) {
                (Ty::El(x), Ty::El(y)) => x == y,
                (Ty::Text { max, wide }, Ty::Text { max: m, wide: w }) => max == m && wide == w,
                (Ty::Struct(x), Ty::Struct(y)) => {
                    x.fb == y.fb
                        && x.system == y.system
                        && x.fields.len() == y.fields.len()
                        && x.fields.iter().zip(&y.fields).all(|(x, y)| {
                            x.off == y.off
                                && x.section == y.section
                                && x.name.eq_ignore_ascii_case(&y.name)
                                && self.alike(x.ty, y.ty)
                        })
                }
                (
                    Ty::Array { dims, of, stride },
                    Ty::Array {
                        dims: d,
                        of: o,
                        stride: s,
                    },
                ) => dims == d && stride == s && self.alike(*of, *o),
                (Ty::Pointer, Ty::Pointer)
                | (Ty::Timer, Ty::Timer)
                | (Ty::Counter, Ty::Counter)
                | (Ty::Void, Ty::Void) => true,
                _ => false,
            };
        self.alike.insert((a, b), same);
        same
    }

    fn graphs(&mut self, ty: TyId) -> bool {
        if let Some(known) = self.graphs.get(&ty) {
            return *known;
        }
        let from = self.from;
        let has = match &from.types.info(ty).ty {
            Ty::Struct(s) => {
                sequencer(from, s.fb.as_ref()).is_some()
                    || s.fields.iter().any(|f| self.graphs(f.ty))
            }
            Ty::Array { of, .. } => self.graphs(*of),
            _ => false,
        };
        self.graphs.insert(ty, has);
        has
    }

    fn copy(&mut self, a: Ptr, b: Ptr, bits: u32) {
        let from = self.old.mem.get(a.area as usize);
        let to = self.mem.get_mut(b.area as usize);
        if let (Some(from), Some(to)) = (from, to) {
            copy_bits(from, a.bit, to, b.bit, bits);
        }
    }

    fn fresh(&mut self) {
        let path = self.path.concat();
        name(&mut self.out.fresh, path);
    }

    fn walk(&mut self, a: Ptr, b: Ptr) {
        let same = self.alike(a.ty, b.ty);
        if same && !self.graphs(a.ty) {
            return self.copy(a, b, self.from.types.info(a.ty).bits);
        }
        let (from, to) = (self.from, self.to);
        match (&from.types.info(a.ty).ty, &to.types.info(b.ty).ty) {
            (Ty::Struct(x), Ty::Struct(y)) if x.system == y.system => {
                for f in &y.fields {
                    // The instance has only a pointer to it, which every call sets anew.
                    if f.section == Section::InOut && !matches!(to.types.info(f.ty).ty, Ty::El(_)) {
                        continue;
                    }
                    self.path.push(format!(".{}", f.name));
                    match x.field(&f.name) {
                        Some(old)
                            if (old.section == Section::InOut) == (f.section == Section::InOut) =>
                        {
                            let inner = |p: Ptr, off, ty| Ptr {
                                bit: p.bit + off,
                                ty,
                                ..p
                            };
                            self.walk(inner(a, old.off, old.ty), inner(b, f.off, f.ty));
                        }
                        _ => self.fresh(),
                    }
                    self.path.pop();
                }
                self.sequence(a, b, x.fb.as_ref(), y.fb.as_ref());
            }
            (
                Ty::Array { dims, of, stride },
                Ty::Array {
                    dims: d,
                    of: o,
                    stride: s,
                },
            ) if dims == d => {
                let count = dims.iter().fold(1i64, |n, (low, high)| {
                    n.saturating_mul((high - low + 1).max(0))
                });
                for i in 0..u32::try_from(count).unwrap_or(0) {
                    self.path.push(index(dims, i));
                    let inner = |p: Ptr, stride: u32, ty| {
                        let bit = p.bit.checked_add(i.checked_mul(stride)?)?;
                        Some(Ptr { bit, ty, ..p })
                    };
                    if let (Some(a), Some(b)) = (inner(a, *stride, *of), inner(b, *s, *o)) {
                        self.walk(a, b);
                    }
                    self.path.pop();
                }
            }
            _ => self.fresh(),
        }
    }

    /// What a sequence remembers goes by the numbers of its steps.
    fn sequence(&mut self, a: Ptr, b: Ptr, was: Option<&String>, is: Option<&String>) {
        let (Some(old), Some(new)) = (sequencer(self.from, was), sequencer(self.to, is)) else {
            return;
        };
        let Some(marks) = self.old.marks.get(&(a.area, a.bit)) else {
            return;
        };
        let active = |mem: &Mem, at: Ptr, q: &Sequencer| -> BTreeSet<u32> {
            let on = |s: &&Step| {
                let off = s.bits.fields.get("X").map(|x| at.bit + s.bits.at + x);
                let bit = off.and_then(|o| value::load(mem.get(at.area as usize)?, o, Elem::Bool));
                bit.is_some_and(|v| v.bool())
            };
            q.steps.iter().filter(on).map(|s| s.number).collect()
        };
        let before = active(&self.old.mem, a, old);
        let after = active(self.mem, b, new);
        if !before.is_subset(&after) {
            let path = self.path.concat();
            name(&mut self.out.steps, path);
            // Without marks it begins with its initial step, instead of never again.
            if after.is_empty() {
                return;
            }
        }
        let step = |i: usize| {
            let number = old.steps.get(i)?.number;
            new.steps.iter().position(|s| s.number == number)
        };
        self.marks.insert((b.area, b.bit), marks.moved(step));
    }
}

impl Cpu {
    /// A CPU with another program that goes on where this one stands. The organization blocks
    /// for the start do not run again.
    pub fn carried(&self, program: Arc<Program>) -> (Self, Carried) {
        let mut new = Self::new(Arc::clone(&program), self.clock, self.zone);
        for area in [INPUTS, OUTPUTS, MARKERS].map(|a| a as usize) {
            if let (Some(to), Some(from)) = (new.mem.get_mut(area), self.mem.get(area)) {
                to.copy_from_slice(from);
            }
        }
        let mut carrier = Carrier {
            old: self,
            from: &self.program,
            to: &program,
            mem: &mut new.mem,
            marks: BTreeMap::new(),
            alike: HashMap::new(),
            graphs: HashMap::new(),
            path: Vec::new(),
            out: Carried::default(),
        };
        for (i, block) in program.blocks.iter().enumerate() {
            carrier.path = vec![format!("\"{}\"", block.name)];
            let known = self.program.db_names.get(&block.name.to_lowercase());
            let old = known.and_then(|area| {
                let of = self
                    .program
                    .blocks
                    .get(area.checked_sub(BLOCKS)? as usize)?;
                Some((*area, of.ty))
            });
            let Some((area, ty)) = old else {
                carrier.fresh();
                continue;
            };
            if !carrier.alike(ty, block.ty) {
                name(&mut carrier.out.changed, block.name.clone());
            }
            let at = |area, ty| Ptr { area, bit: 0, ty };
            carrier.walk(at(area, ty), at(BLOCKS + i as u32, block.ty));
        }
        let (marks, mut out) = (carrier.marks, carrier.out);
        new.marks = marks;
        new.old.clone_from(&self.old);
        new.counts.clone_from(&self.counts);
        (new.now, new.scans, new.cycle) = (self.now, self.scans, self.cycle);
        new.begun = self.begun;
        new.events.clone_from(&self.events);
        new.due = self.due_in(&program);
        // Whoever looks at a block goes on looking at it.
        new.watch.code = self.watch.code.and_then(|c| {
            let item = self.program.codes.get(c as usize)?.item;
            let found = program.codes.iter().position(|c| c.item == item)?;
            Some(found as u32)
        });
        for (key, force) in &self.forces {
            let at = find::locate(&program, key);
            let at =
                at.filter(|p| matches!(program.types.info(p.ty).ty, Ty::El(e) if e == force.elem));
            match at {
                Some(at) => {
                    let force = Force {
                        at,
                        ..force.clone()
                    };
                    new.forces.insert(key.clone(), force);
                }
                None => out.forces.push(key.clone()),
            }
        }
        (new, out)
    }

    /// When the cyclic blocks of another program are due: the ones that are known keep their
    /// moment, the others begin now and do not catch up with the time before them.
    fn due_in(&self, program: &Program) -> Vec<i64> {
        let title =
            |p: &Program, code: u32| p.codes.get(code as usize).map(|c| c.name.to_lowercase());
        let of = |c: &Cyclic| {
            let known = self.program.cyclic.iter().position(|o| {
                (o.period_ms, o.offset_ms) == (c.period_ms, c.offset_ms)
                    && title(&self.program, o.code) == title(program, c.code)
            });
            let due = known.and_then(|i| self.due.get(i).copied());
            due.unwrap_or(self.now + c.period_ms.max(1) + c.offset_ms)
        };
        program.cyclic.iter().map(of).collect()
    }
}
