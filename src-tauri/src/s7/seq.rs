//! Sequences of GRAPH: which steps are active, when they are left, and what they do.

use super::ir::{E, S};
use super::lower::{Low, Target, X};
use super::scl::{Ex, Parser, St};
use super::types::{Elem, Ty};
use super::value::V;
use crate::tia::mirror::{Body, Sequence};
use std::collections::{HashMap, HashSet};

/// Bits and times of a step in the instance, from the begin of the step.
#[derive(Debug, Clone, Default)]
pub struct StepBits {
    pub at: u32,
    pub fields: HashMap<&'static str, u32>,
}

#[derive(Debug, Clone)]
pub struct Action {
    /// `N`, `S`, `R`, `D`, `L` or empty for one that runs at an event.
    pub kind: char,
    /// `S1`, `S0`, `V1` and so on; empty while the step is active.
    pub event: String,
    pub interlock: bool,
    /// For a bit: switched on and off. Else the first list runs.
    pub on: Vec<S>,
    pub off: Vec<S>,
    pub time: Option<E>,
}

#[derive(Debug, Clone)]
pub struct Step {
    pub number: u32,
    pub init: bool,
    pub bits: StepBits,
    pub supervision: Vec<S>,
    pub supervised: u32,
    pub interlock: Vec<S>,
    pub interlocked: u32,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone)]
pub struct Way {
    pub condition: Vec<S>,
    pub met: u32,
    pub from: Vec<usize>,
    pub to: Vec<usize>,
    /// `TT` of the transition in the instance.
    pub shown: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Sequencer {
    pub before: Vec<S>,
    pub after: Vec<S>,
    pub steps: Vec<Step>,
    pub ways: Vec<Way>,
    /// Bits of the instance by the names of the parameters, for example `INIT_SQ`.
    pub pins: HashMap<&'static str, u32>,
}

const FIELDS: [&str; 17] = [
    "X", "X1", "S1", "S0", "LA", "L1", "L0", "VA", "V1", "V0", "RA", "A1", "SNO", "T", "U", "_ST",
    "_US",
];
const PINS: [&str; 7] = [
    "OFF_SQ", "INIT_SQ", "ACK_EF", "S_NO", "S_MORE", "S_ACTIVE", "ERR_FLT",
];

/// Steps before and behind a transition. Several transitions behind a step are
/// alternatives; several steps behind a transition run at the same time.
fn ends(
    sequence: &Sequence,
    at: &str,
    forward: bool,
    found: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    for (from, to) in &sequence.links {
        let (here, there) = if forward { (from, to) } else { (to, from) };
        if here != at || !seen.insert(there.clone()) {
            continue;
        }
        if there.starts_with('B') {
            ends(sequence, there, forward, found, seen);
        } else if there.starts_with('S') {
            found.push(there.clone());
        }
    }
}

impl Low<'_, '_> {
    /// The register that the coil of a condition writes to.
    pub fn condition_reg(&mut self) -> u32 {
        self.probe(0, "met", Some(Elem::Bool))
    }

    fn step_bits(&self, name: &str) -> Option<StepBits> {
        let s = self.b.program.types.structure(self.code.inst)?;
        let f = s.field(name)?;
        let inner = self.b.program.types.structure(f.ty)?;
        let fields = FIELDS
            .iter()
            .filter_map(|n| Some((*n, inner.field(n)?.off)));
        Some(StepBits {
            at: f.off,
            fields: fields.collect(),
        })
    }

    fn met(&mut self, body: &[S]) -> u32 {
        // The last probe that was made is the one of the coil.
        let _ = body;
        let coil = self.code.probes.iter().rev().find(|(_, p)| p.pin == "met");
        coil.map_or(0, |(reg, _)| *reg)
    }

    pub fn sequence(&mut self, sequence: &Sequence, _body: &Body) {
        self.net = 1;
        let around = |s: &mut Self, nets: &[crate::tia::mirror::Net], of: &str| {
            s.condition(of, |s| {
                nets.iter()
                    .filter_map(|n| n.graph.as_ref())
                    .for_each(|g| s.graph(g));
            })
        };
        let before = around(self, &sequence.before, "before");
        let after = around(self, &sequence.after, "after");
        let mut steps = Vec::new();
        for step in &sequence.steps {
            let Some(bits) = self.step_bits(&step.name) else {
                self.note("structure", &step.name);
                continue;
            };
            let mut out = Step {
                number: step.number,
                init: step.init,
                bits,
                supervision: vec![],
                supervised: 0,
                interlock: vec![],
                interlocked: 0,
                actions: vec![],
            };
            for (kind, graph) in &step.conditions {
                let safe = kind.starts_with("Super");
                let of = format!("S{}{}", step.number, if safe { "V" } else { "C" });
                let body = self.condition(&of, |s| s.graph(graph));
                let reg = self.met(&body);
                if safe {
                    (out.supervision, out.supervised) = (body, reg);
                } else {
                    (out.interlock, out.interlocked) = (body, reg);
                }
            }
            for (head, text) in step.actions.iter().filter(|(_, text)| !text.is_empty()) {
                match self.action(head, text) {
                    Ok(action) => out.actions.push(action),
                    Err(e) => self.note("instruction", format!("{}: {e}", step.name)),
                }
            }
            steps.push(out);
        }
        let number = |key: &str| steps.iter().position(|s| format!("S{}", s.number) == *key);
        let mut found = Vec::new();
        for t in &sequence.transitions {
            let key = format!("T{}", t.number);
            let look = |forward| {
                let mut out = Vec::new();
                ends(sequence, &key, forward, &mut out, &mut HashSet::new());
                out.iter().filter_map(|k| number(k)).collect::<Vec<usize>>()
            };
            found.push((t, key.clone(), look(false), look(true)));
        }
        let mut ways = Vec::new();
        for (t, key, from, to) in found {
            let condition = self.condition(&key, |s| match &t.graph {
                Some(graph) if !graph.parts.is_empty() => s.graph(graph),
                _ => {
                    let reg = s.condition_reg();
                    s.out.push(S::Reg(reg, E::Const(V::B(true))));
                }
            });
            let met = self.met(&condition);
            let s = self.b.program.types.structure(self.code.inst);
            let own = s.and_then(|s| s.field(&t.name));
            let shown = own
                .and_then(|f| Some(f.off + self.b.program.types.structure(f.ty)?.field("TT")?.off));
            ways.push(Way {
                condition,
                met,
                from,
                to,
                shown,
            });
        }
        let s = self.b.program.types.structure(self.code.inst);
        let pins = PINS
            .iter()
            .filter_map(|n| Some((*n, s?.field(n)?.off)))
            .collect();
        self.out.push(S::Sequence(Box::new(Sequencer {
            before,
            after,
            steps,
            ways,
            pins,
        })));
    }

    /// `N "Lamp"`, `S1 S "Bit"`, `D "Motor", T#5s`, `N "a" := "b" + 1;`, `N "Block"(...)`.
    fn action(&mut self, head: &str, text: &str) -> Result<Action, String> {
        let interlock = head.contains("(C)");
        let words: Vec<&str> = head
            .split_whitespace()
            .filter(|w| !w.contains("(C)"))
            .collect();
        let kind = words.last().copied().unwrap_or("N");
        let event = if words.len() > 1 {
            words.first().copied().unwrap_or("")
        } else {
            ""
        };
        let letter = kind.chars().next().unwrap_or('N');
        let mut out = Action {
            kind: letter,
            event: event.to_string(),
            interlock,
            on: vec![],
            off: vec![],
            time: None,
        };
        // A delay or a limit stands behind the operand.
        let (operand, time) = match (letter, text.rsplit_once(',')) {
            ('D' | 'L', Some((operand, time))) => (operand.trim(), Some(time.trim())),
            _ => (text.trim().trim_end_matches(';'), None),
        };
        let bit = match Parser::operand(operand) {
            Ok(Ex::Var(path)) => match self.path(&path)? {
                Target::At(_, ty) if matches!(self.ty(ty), Ty::El(Elem::Bool)) => Some(path),
                _ => None,
            },
            _ => None,
        };
        let Some(mut path) = bit else {
            let program: Vec<St> = Parser::program(text)?;
            let mut sees = false;
            std::mem::swap(&mut self.watched, &mut sees);
            out.on = self.inside(|s| program.iter().for_each(|st| s.statement(st)));
            std::mem::swap(&mut self.watched, &mut sees);
            out.kind = if letter == 'N' || letter == 'S' {
                'C'
            } else {
                letter
            };
            return Ok(out);
        };
        path.at = (0, 0);
        if let Some(time) = time {
            let x = self.ex(&Parser::operand(time)?)?;
            out.time = Some(self.conv(x, Elem::Time)?);
        }
        let mut worked = Ok(());
        let on = E::Const(V::B(true));
        out.on = self.inside(|s| worked = s.assign(&path, X::bool(on)));
        out.off = self.inside(|s| worked = s.assign(&path, X::bool(E::Const(V::B(false)))));
        worked?;
        Ok(out)
    }
}
