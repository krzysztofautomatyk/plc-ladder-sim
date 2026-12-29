//! Sequences of GRAPH: which steps are active, when they are left, and what they do.

use super::exec::{Count, System};
use super::ir::{E, S};
use super::lib::bcd;
use super::lower::{Low, Target, T, X};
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

/// The qualifier of an action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Does {
    /// `N`: on while the step is active.
    Hold,
    Set,
    Reset,
    /// `D` and `L`.
    Late,
    Limited,
    /// Statements that run while the step is active, or at an event.
    Text,
    /// Another step begins or ends.
    On,
    Off,
    /// `TL`, `TD`, `TF`; none is `TR`.
    Timer(Option<System>),
    /// The same with a timer of S5, by its kind.
    Old(Option<i64>),
    Count(Count),
}

#[derive(Debug, Clone)]
pub struct Action {
    pub does: Does,
    /// `S1`, `S0`, `V1` and so on; empty while the step is active.
    pub event: String,
    pub interlock: bool,
    /// It calls a block.
    pub calls: bool,
    /// For a bit: switched on and off. Else the first list runs.
    pub on: Vec<S>,
    pub off: Vec<S>,
    /// Time, or the start value of a counter.
    pub time: Option<E>,
    /// Timer or counter.
    pub target: Option<E>,
    /// For `ON` and `OFF`; none are all of them.
    pub steps: Vec<usize>,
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
    "X", "S1", "S0", "LA", "L1", "L0", "VA", "V1", "V0", "RA", "R1", "A1", "SNO", "T", "U", "_ST",
    "_US",
];
const PINS: [&str; 42] = [
    "OFF_SQ",
    "INIT_SQ",
    "ACK_EF",
    "SW_AUTO",
    "SW_TAP",
    "SW_TOP",
    "SW_MAN",
    "S_SEL",
    "S_ON",
    "S_OFF",
    "S_NEXT",
    "S_PREV",
    "T_PUSH",
    "HALT_SQ",
    "S_NO",
    "S_TIME",
    "S_MORE",
    "S_ACTIVE",
    "SQ_ISOFF",
    "ERR_FLT",
    "ERROR",
    "FAULT",
    "AUTO_ON",
    "TAP_ON",
    "TOP_ON",
    "MAN_ON",
    "HALT_TM",
    "ZERO_OP",
    "EN_IL",
    "EN_SV",
    "EN_ACKREQ",
    "REG_EF",
    "REG_S",
    "ACK_S",
    "S_SELOK",
    "S_TIMEOK",
    "SQ_HALTED",
    "TM_HALTED",
    "OP_ZEROED",
    "IL_ENABLED",
    "SV_ENABLED",
    "ACKREQ_ENABLED",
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

    /// A condition and the register that its coil writes to. Without a coil it is `bare`.
    fn judged(&mut self, of: &str, bare: bool, make: impl FnOnce(&mut Self)) -> (Vec<S>, u32) {
        let coils = |s: &Self| {
            let all = s.code.probes.iter().filter(|(_, p)| p.pin == "met");
            all.map(|(reg, _)| *reg).collect::<Vec<u32>>()
        };
        let seen = coils(self).len();
        let body = self.condition(of, |s| {
            make(s);
            if coils(s).len() == seen {
                let reg = s.condition_reg();
                s.out.push(S::Reg(reg, E::Const(V::B(bare))));
            }
        });
        (body, coils(self).last().copied().unwrap_or_default())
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
        let names: Vec<(u32, String)> = sequence
            .steps
            .iter()
            .map(|s| (s.number, s.name.clone()))
            .collect();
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
                let (body, reg) = self.judged(&of, !safe, |s| s.graph(graph));
                if safe {
                    (out.supervision, out.supervised) = (body, reg);
                } else {
                    (out.interlock, out.interlocked) = (body, reg);
                }
            }
            for (head, text) in step.actions.iter().filter(|(_, text)| !text.is_empty()) {
                match self.action(head, text, &names) {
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
            let (condition, met) = match &t.graph {
                Some(graph) if !graph.parts.is_empty() => {
                    self.judged(&key, false, |s| s.graph(graph))
                }
                _ => self.judged(&key, true, |_| {}),
            };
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
            .chain(self.settings())
            .collect();
        self.out.push(S::Sequence(Box::new(Sequencer {
            before,
            after,
            steps,
            ways,
            pins,
        })));
    }

    /// `RT_DATA.MOP.ACKREQ`: a supervision that came has to be acknowledged.
    fn settings(&self) -> Option<(&'static str, u32)> {
        let types = &self.b.program.types;
        let data = types.structure(self.code.inst)?.field("RT_DATA")?;
        let mop = types.structure(data.ty)?.field("MOP")?;
        let ack = types.structure(mop.ty)?.field("ACKREQ")?;
        Some(("ACKREQ", data.off + mop.off + ack.off))
    }

    /// `N "Lamp"`, `S1 S "Bit"`, `D "Motor", T#5s`, `N "a" := "b" + 1;`, `N "Block"(...)`.
    fn action(
        &mut self,
        head: &str,
        text: &str,
        names: &[(u32, String)],
    ) -> Result<Action, String> {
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
        let kind = kind.to_ascii_uppercase();
        // `NC`, `SC`, `RC`, `DC`, `LC` are the old names of the same with the interlock.
        let old = matches!(kind.as_str(), "NC" | "SC" | "RC" | "DC" | "LC");
        let interlock = old || head.contains("(C)");
        let does = match kind.as_str() {
            "N" | "NC" => Does::Hold,
            "S" | "SC" => Does::Set,
            "R" | "RC" => Does::Reset,
            "D" | "DC" => Does::Late,
            "L" | "LC" => Does::Limited,
            "ON" => Does::On,
            "OFF" => Does::Off,
            "TL" => Does::Timer(Some(System::Tp)),
            "TD" => Does::Timer(Some(System::Ton)),
            "TF" => Does::Timer(Some(System::Tof)),
            "TR" => Does::Timer(None),
            "CS" => Does::Count(Count::Set),
            "CU" => Does::Count(Count::Up),
            "CD" => Does::Count(Count::Down),
            "CR" => Does::Count(Count::Reset),
            // Only an event stands there: `S1` with a statement.
            event if event.len() == 2 && event.ends_with(['0', '1']) => {
                return self.action(&format!("{head} N"), text, names);
            }
            other => return Err(other.to_string()),
        };
        let mut out = Action {
            does,
            event: event.to_ascii_uppercase(),
            interlock,
            calls: false,
            on: vec![],
            off: vec![],
            time: None,
            target: None,
            steps: vec![],
        };
        // A time or a start value stands behind the operand.
        let two = matches!(
            does,
            Does::Late | Does::Limited | Does::Timer(_) | Does::Count(_)
        );
        let (operand, time) = match text.rsplit_once(',').filter(|_| two) {
            Some((operand, time)) => (operand.trim(), Some(time.trim())),
            None => (text.trim().trim_end_matches(';').trim(), None),
        };
        if let Some(time) = time {
            let x = self.ex(&Parser::operand(time)?)?;
            out.time = Some(match does {
                // `C#100` is a word in BCD, as at the box of the counter.
                Does::Count(_) if matches!(x.t, T::El(Elem::Word)) => {
                    bcd(self.conv(x, Elem::Word)?)
                }
                Does::Count(_) => self.conv(x, Elem::Int)?,
                _ => self.conv(x, Elem::Time)?,
            });
        }
        match does {
            Does::On | Does::Off => {
                let name = operand.trim_matches(['"', '#']);
                if !name.eq_ignore_ascii_case("S_ALL") {
                    let found = names.iter().position(|(n, step)| {
                        step.eq_ignore_ascii_case(name) || name == format!("S{n}")
                    });
                    out.steps.push(found.ok_or_else(|| name.to_string())?);
                }
                return Ok(out);
            }
            Does::Timer(_) => {
                let Ex::Var(path) = Parser::operand(operand)? else {
                    return Err(operand.into());
                };
                match self.path(&path)? {
                    Target::At(place, ty) => out.target = Some(E::Addr(Box::new(place), ty)),
                    Target::Value(X { t: T::Timer(n), .. }) => {
                        out.does = Does::Old(match kind.as_str() {
                            "TL" => Some(1),
                            "TD" => Some(3),
                            "TF" => Some(4),
                            _ => None,
                        });
                        out.target = Some(E::Const(V::I(i64::from(n))));
                    }
                    Target::Value(_) => return Err(operand.into()),
                }
                return Ok(out);
            }
            Does::Count(_) => {
                let Ex::Var(path) = Parser::operand(operand)? else {
                    return Err(operand.into());
                };
                let Target::Value(X {
                    t: T::Counter(n), ..
                }) = self.path(&path)?
                else {
                    return Err(operand.into());
                };
                out.target = Some(E::Const(V::I(i64::from(n))));
                return Ok(out);
            }
            _ => {}
        }
        let bit = match Parser::operand(operand) {
            Ok(Ex::Var(path)) => match self.path(&path)? {
                Target::At(_, ty) if matches!(self.ty(ty), Ty::El(Elem::Bool)) => Some(path),
                _ => None,
            },
            _ => None,
        };
        let Some(mut path) = bit else {
            let text = if text.trim_end().ends_with(';') {
                text.to_string()
            } else {
                format!("{text};")
            };
            let program: Vec<St> = Parser::program(&text)?;
            out.calls = matches!(program.as_slice(), [St::Call(..)]);
            let mut sees = false;
            std::mem::swap(&mut self.watched, &mut sees);
            out.on = self.inside(|s| program.iter().for_each(|st| s.statement(st)));
            std::mem::swap(&mut self.watched, &mut sees);
            out.does = Does::Text;
            return Ok(out);
        };
        path.at = (0, 0);
        let mut worked = Ok(());
        let on = E::Const(V::B(true));
        out.on = self.inside(|s| worked = s.assign(&path, X::bool(on)));
        out.off = self.inside(|s| worked = s.assign(&path, X::bool(E::Const(V::B(false)))));
        worked?;
        Ok(out)
    }
}
