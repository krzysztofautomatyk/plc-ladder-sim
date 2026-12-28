//! The code of a block without everything that is only there for the one who watches it,
//! and with its registers in the memory of the block. What it does stays the same.

use super::build::room;
use super::ir::*;
use super::stl::Step;
use super::types::Types;
use super::value::V;
use std::collections::HashMap;

type Edit<'x> = &'x mut dyn FnMut(&mut E);

// ---------------------------------------------------------------------------
// Walking through the code
// ---------------------------------------------------------------------------

fn in_place(p: &mut Place, f: Edit) {
    match &mut p.base {
        Base::Number(e) => in_value(e, f),
        Base::Far(far) => {
            if let Err(e) = &mut far.from {
                in_value(e, f);
            }
        }
        _ => {}
    }
    p.idx.iter_mut().for_each(|i| in_value(&mut i.e, f));
}

/// Every value inside of a value, and then the value itself.
pub fn in_value(e: &mut E, f: Edit) {
    match e {
        E::Const(_) | E::At(..) | E::Reg(_) | E::Good => {}
        E::Load(p, _) | E::Text(p, ..) | E::Addr(p, _) => in_place(p, f),
        E::Keep(_, x) | E::Not(x) | E::Inv(_, x) | E::Cast(_, _, x) => in_value(x, f),
        E::All(all) | E::Any(all) | E::Odd(all) | E::Fun(_, _, all) => {
            all.iter_mut().for_each(|x| in_value(x, f));
        }
        E::Bin(_, _, a, b) | E::Same(_, a, b) => {
            in_value(a, f);
            in_value(b, f);
        }
        E::Call(call) => {
            call.inst.iter_mut().for_each(|p| in_place(p, f));
            for i in &mut call.ins {
                match i {
                    In::El(_, _, x) | In::Text(_, _, _, x) | In::Bits(_, _, x) | In::Ref(_, x) => {
                        in_value(x, f);
                    }
                }
            }
            for o in &mut call.outs {
                o.then.iter_mut().for_each(|s| in_statement(s, f));
            }
        }
    }
    f(e);
}

fn in_step(s: &mut Step, f: Edit) {
    match s {
        Step::Bit(_, _, e)
        | Step::Load(e, _)
        | Step::Edge(_, e)
        | Step::Block(_, e)
        | Step::Address(e, _) => {
            in_value(e, f);
        }
        Step::Word(_, _, Some(e)) => in_value(e, f),
        Step::Rlo(_, then) | Step::Transfer(_, then) | Step::Run(then) => {
            then.iter_mut().for_each(|s| in_statement(s, f));
        }
        Step::Many(all) => all.iter_mut().for_each(|s| in_step(s, f)),
        _ => {}
    }
}

/// The values of the statement itself, without those of the lists in it.
fn own_values(s: &mut S, f: Edit) {
    match s {
        S::Put(_, _, e) | S::Reg(_, e) | S::Eval(e) | S::Eno(e) | S::Jump(e, _) => in_value(e, f),
        S::Set(p, _, e) | S::SetText(p, _, _, e) | S::Copy(p, _, e) => {
            in_value(e, f);
            in_place(p, f);
        }
        S::If(ways, _) => ways.iter_mut().for_each(|(e, _)| in_value(e, f)),
        S::Case(e, ..) | S::While(e, _) | S::Repeat(_, e) => in_value(e, f),
        S::For(x) => {
            in_place(&mut x.var, f);
            [&mut x.from, &mut x.to, &mut x.by]
                .into_iter()
                .for_each(|e| in_value(e, f));
        }
        S::Sequence(q) => {
            let limits = q.steps.iter_mut().flat_map(|s| &mut s.actions);
            limits
                .filter_map(|a| a.time.as_mut())
                .for_each(|e| in_value(e, f));
        }
        S::Stl(stl) => stl.steps.iter_mut().for_each(|s| in_step(s, f)),
        S::Line(..) | S::Fresh | S::Exit | S::Continue | S::Return => {}
    }
}

/// The lists of statements in a statement. Those of STL belong to its steps.
fn lists<'s>(s: &'s mut S) -> Vec<&'s mut Vec<S>> {
    match s {
        S::If(ways, or) => ways.iter_mut().map(|(_, b)| b).chain([or]).collect(),
        S::Case(_, ways, or) => ways.iter_mut().map(|(_, b)| b).chain([or]).collect(),
        S::For(x) => vec![&mut x.body],
        S::While(_, body) | S::Repeat(body, _) => vec![body],
        S::Sequence(q) => {
            let mut out: Vec<&'s mut Vec<S>> = vec![&mut q.before, &mut q.after];
            for s in &mut q.steps {
                out.extend([&mut s.supervision, &mut s.interlock]);
                for a in &mut s.actions {
                    out.extend([&mut a.on, &mut a.off]);
                }
            }
            out.extend(q.ways.iter_mut().map(|w| &mut w.condition));
            out
        }
        _ => vec![],
    }
}

pub fn in_statement(s: &mut S, f: Edit) {
    own_values(s, f);
    for list in lists(s) {
        list.iter_mut().for_each(|s| in_statement(s, f));
    }
}

/// Every list of statements, the inner ones first.
fn every_list(list: &mut Vec<S>, f: &mut dyn FnMut(&mut Vec<S>)) {
    fn of_step(s: &mut Step, f: &mut dyn FnMut(&mut Vec<S>)) {
        match s {
            Step::Rlo(_, then) | Step::Transfer(_, then) | Step::Run(then) => every_list(then, f),
            Step::Many(all) => all.iter_mut().for_each(|s| of_step(s, f)),
            _ => {}
        }
    }
    for s in list.iter_mut() {
        lists(s).into_iter().for_each(|l| every_list(l, f));
        if let S::Stl(stl) = s {
            stl.steps.iter_mut().for_each(|s| of_step(s, f));
        }
        own_values(s, &mut |e| {
            if let E::Call(call) = e {
                call.outs
                    .iter_mut()
                    .for_each(|o| every_list(&mut o.then, f));
            }
        });
    }
    f(list);
}

// ---------------------------------------------------------------------------
// Making it smaller
// ---------------------------------------------------------------------------

fn take(e: &mut E) -> E {
    std::mem::replace(e, E::Good)
}

fn simpler(e: &mut E) {
    let sure = |e: &E, on: bool| matches!(e, E::Const(V::B(b)) if *b == on);
    let (all, neutral) = match e {
        E::Keep(reg, inner) if *reg >= SHOWN => {
            *e = take(inner);
            return;
        }
        E::All(all) => (all, true),
        E::Any(all) => (all, false),
        _ => return,
    };
    all.retain(|x| !sure(x, neutral));
    match all.as_mut_slice() {
        [] => *e = E::Const(V::B(neutral)),
        [one] => *e = take(one),
        _ => {}
    }
}

/// Reads and nothing else, so that it does not matter when it is worked out.
fn pure(e: &E) -> bool {
    match e {
        E::Const(_) | E::At(..) | E::Reg(_) => true,
        E::Load(p, _) => p.idx.is_empty() && matches!(p.base, Base::Ref(_)),
        E::Not(x) => pure(x),
        E::All(all) | E::Any(all) | E::Odd(all) => all.iter().all(pure),
        // Arithmetic reports errors at ENO, and that has its time.
        E::Bin(op, _, a, b) => {
            use super::scl::Op::*;
            matches!(op, Eq | Ne | Lt | Le | Gt | Ge) && pure(a) && pure(b)
        }
        _ => false,
    }
}

/// Whether nothing with an effect is worked out before the register is read.
fn reaches(e: &E, reg: u32) -> bool {
    match e {
        E::Reg(r) => *r == reg,
        E::Not(x) | E::Cast(_, _, x) | E::Inv(_, x) | E::Keep(_, x) => reaches(x, reg),
        E::All(all) | E::Any(all) | E::Odd(all) => first_of(all, reg),
        E::Fun(_, _, all) => {
            let place = |e: &E| matches!(e, E::Addr(p, _) if p.idx.is_empty());
            let skip = all
                .iter()
                .take_while(|e| place(e) || pure(e) && !has(e, reg))
                .count();
            all.get(skip).is_some_and(|e| reaches(e, reg)) || first_of(all, reg)
        }
        E::Bin(_, _, a, b) => reaches(a, reg) || pure(a) && reaches(b, reg),
        _ => false,
    }
}

/// Whether the register is the first thing that is read at all.
fn leads(e: &E, reg: u32) -> bool {
    match e {
        E::Reg(r) => *r == reg,
        E::Not(x) | E::Cast(_, _, x) | E::Inv(_, x) => leads(x, reg),
        E::All(all) | E::Any(all) | E::Odd(all) => all.first().is_some_and(|e| leads(e, reg)),
        E::Bin(_, _, a, _) => leads(a, reg),
        _ => false,
    }
}

fn first_of(all: &[E], reg: u32) -> bool {
    let skip = all.iter().take_while(|e| pure(e) && !has(e, reg)).count();
    all.get(skip).is_some_and(|e| reaches(e, reg))
}

fn has(e: &E, reg: u32) -> bool {
    match e {
        E::Reg(r) => *r == reg,
        E::Not(x) | E::Cast(_, _, x) | E::Inv(_, x) | E::Keep(_, x) => has(x, reg),
        E::All(all) | E::Any(all) | E::Odd(all) | E::Fun(_, _, all) => {
            all.iter().any(|e| has(e, reg))
        }
        E::Bin(_, _, a, b) => has(a, reg) || has(b, reg),
        _ => false,
    }
}

/// The value that the statement works out before anything else.
fn head(s: &S) -> Option<&E> {
    match s {
        S::Put(_, _, e) | S::Reg(_, e) | S::Eval(e) | S::Jump(e, _) => Some(e),
        S::Set(_, _, e) => Some(e),
        S::If(ways, _) => ways.first().map(|(e, _)| e),
        _ => None,
    }
}

fn head_mut(s: &mut S) -> Option<&mut E> {
    match s {
        S::Put(_, _, e) | S::Reg(_, e) | S::Eval(e) | S::Jump(e, _) => Some(e),
        S::Set(_, _, e) => Some(e),
        S::If(ways, _) => ways.first_mut().map(|(e, _)| e),
        _ => None,
    }
}

/// A register that only the next statement reads needs no place of its own. What is left
/// of the statement that wrote it does nothing, so that jumps still find their goals.
fn join(list: &mut [S], uses: &HashMap<u32, (u32, u32)>) {
    for i in 1..list.len() {
        let (before, rest) = list.split_at_mut(i);
        let (Some(S::Reg(reg, e)), Some(next)) = (before.last_mut(), rest.first_mut()) else {
            continue;
        };
        let reg = *reg;
        // One with an effect has to stay in front of everything that reads.
        let fits = |goal: &E| {
            if pure(e) {
                reaches(goal, reg)
            } else {
                leads(goal, reg)
            }
        };
        if uses.get(&reg) != Some(&(1, 1)) || !head(next).is_some_and(fits) {
            continue;
        }
        let value = take(e);
        if let Some(last) = before.last_mut() {
            *last = S::If(vec![], vec![]);
        }
        let mut value = Some(value);
        if let Some(goal) = head_mut(next) {
            in_value(goal, &mut |e| {
                if matches!(e, E::Reg(r) if *r == reg) {
                    if let Some(value) = value.take() {
                        *e = value;
                    }
                }
            });
            in_value(goal, &mut simpler);
        }
    }
}

/// The body for a block that nobody watches, and the bits of its frame.
pub fn body(code: &Code, types: &Types) -> (Vec<S>, u32) {
    let mut out = code.body.clone();
    let empty = |s: &S| match s {
        S::Reg(reg, _) => *reg >= SHOWN,
        S::If(ways, or) => ways.is_empty() && or.is_empty(),
        _ => false,
    };
    let mut each = |f: Edit| out.iter_mut().for_each(|s| in_statement(s, f));
    each(&mut simpler);
    // Jumps lead to places of the outer list, so that one keeps its length until the end.
    let lengths = out.len();
    every_list(&mut out, &mut |list| {
        for s in list.iter_mut().filter(|s| empty(s)) {
            *s = S::If(vec![], vec![]);
        }
    });
    let mut uses: HashMap<u32, (u32, u32)> = HashMap::new();
    for s in &mut out {
        in_statement(s, &mut |e| {
            if let E::Reg(r) = e {
                uses.entry(*r).or_default().0 += 1;
            }
        });
    }
    every_list(&mut out, &mut |list| {
        for s in list.iter() {
            if let S::Reg(r, _) = s {
                uses.entry(*r).or_default().1 += 1;
            }
        }
    });
    // Statements that do nothing would stand between the two.
    let mut moved: Vec<u32> = Vec::with_capacity(lengths + 1);
    let mut kept = 0;
    for s in &out {
        moved.push(kept);
        kept += u32::from(!empty(s));
    }
    moved.push(kept);
    every_list(&mut out, &mut |list| list.retain(|s| !empty(s)));
    // A register of the statement before a goal is read behind it only once, and that one
    // is reached from there alone if no jump ends between the two.
    for s in &out {
        if let S::Jump(_, to) = s {
            let before = moved
                .get(*to as usize)
                .and_then(|i| out.get((*i as usize).checked_sub(1)?));
            if let Some(S::Reg(reg, _)) = before {
                uses.insert(*reg, (2, 1));
            }
        }
    }
    every_list(&mut out, &mut |list| join(list, &uses));
    let mut again = Vec::with_capacity(out.len() + 1);
    let mut kept = 0;
    for s in &out {
        again.push(kept);
        kept += u32::from(!empty(s));
    }
    again.push(kept);
    every_list(&mut out, &mut |list| list.retain(|s| !empty(s)));
    for s in &mut out {
        if let S::Jump(_, to) = s {
            let first = moved.get(*to as usize);
            *to = first
                .and_then(|i| again.get(*i as usize))
                .copied()
                .unwrap_or(u32::MAX);
        }
    }

    // Registers get a place in the frame, but for those that nobody needs any more.
    let mut alive = vec![false; code.kinds.len()];
    let mut mark = |reg: u32| {
        if let Some(a) = alive.get_mut(reg as usize) {
            *a = true;
        }
    };
    for s in &mut out {
        in_statement(s, &mut |e| match e {
            E::Reg(r) => mark(*r),
            E::Call(call) => call.outs.iter().for_each(|o| mark(o.reg)),
            _ => {}
        });
    }
    every_list(&mut out, &mut |list| {
        for s in list.iter() {
            match s {
                S::Reg(r, _) => mark(*r),
                S::Stl(stl) => stl.steps.iter().for_each(|s| {
                    let all = if let Step::Many(all) = s {
                        all.as_slice()
                    } else {
                        std::slice::from_ref(s)
                    };
                    for s in all {
                        if let Step::Rlo(r, _) | Step::Transfer(r, _) = s {
                            mark(*r);
                        }
                    }
                }),
                S::Sequence(q) => {
                    q.steps.iter().for_each(|s| {
                        mark(s.supervised);
                        mark(s.interlocked);
                    });
                    q.ways.iter().for_each(|w| mark(w.met));
                }
                _ => {}
            }
        }
    });
    let mut frame = code.local;
    let places: Vec<Option<(u32, super::types::Elem)>> = code
        .kinds
        .iter()
        .zip(&alive)
        .map(|(kind, alive)| {
            let kind = kind.filter(|_| *alive);
            kind.map(|e| (room(&mut frame, types.info(types.elem(e))), e))
        })
        .collect();
    let place = |reg: u32| places.get(reg as usize).copied().flatten();
    let moved = |reg: &mut u32| {
        if let Some((at, e)) = place(*reg) {
            *reg = SLOT | if e.bits() == 32 { WIDE } else { 0 } | at;
        }
    };
    for s in &mut out {
        in_statement(s, &mut |e| match e {
            E::Reg(r) => {
                if let Some((at, elem)) = place(*r) {
                    *e = E::At(Spot::Local(at), elem);
                }
            }
            E::Call(call) => call.outs.iter_mut().for_each(|o| moved(&mut o.reg)),
            _ => {}
        });
    }
    every_list(&mut out, &mut |list| {
        for s in list.iter_mut() {
            match s {
                S::Reg(reg, e) => {
                    if let Some((at, elem)) = place(*reg) {
                        *s = S::Put(Spot::Local(at), elem, take(e));
                    }
                }
                S::Stl(stl) => stl.steps.iter_mut().for_each(|s| {
                    if let Step::Rlo(reg, _) | Step::Transfer(reg, _) = s {
                        moved(reg);
                    }
                    if let Step::Many(all) = s {
                        for s in all {
                            if let Step::Rlo(reg, _) | Step::Transfer(reg, _) = s {
                                moved(reg);
                            }
                        }
                    }
                }),
                S::Sequence(q) => {
                    q.steps.iter_mut().for_each(|s| {
                        moved(&mut s.supervised);
                        moved(&mut s.interlocked);
                    });
                    q.ways.iter_mut().for_each(|w| moved(&mut w.met));
                }
                _ => {}
            }
        }
    });
    out.shrink_to_fit();
    (out, frame.div_ceil(16) * 16)
}
