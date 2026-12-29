//! Which drives lose their torque when a contact of the safety circuit opens.
//!
//! It is tried on a copy of the simulated CPU: everything is as at the beginning, one contact
//! opens, and the copy runs until nothing changes any more. The answer is what this model does.
//! Where safety blocks have no code, the plant description stands in for them, so it says
//! nothing about the real safety function.

use super::exec::Cpu;
use super::find;
use super::ir::{Program, OUTPUTS};
use super::plant::{Plan, Plant};
use super::scl::{Ex, Parser};
use super::sim::Twin;
use super::types::{Elem, Ty};
use super::value::{Ptr, V};
use serde::Serialize;
use std::collections::HashSet;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);
/// Scans until the copy has settled, and without a change until it counts as settled.
const MOST: usize = 60;
const QUIET: usize = 3;
const MAX_SOURCES: usize = 300;

/// What one contact does when it opens.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Effect {
    pub name: String,
    pub label: String,
    /// The value that it was given.
    pub value: String,
    /// Drives of the plan without torque then.
    pub drives: Vec<String>,
    /// Other signals of the safety circuit that have changed.
    pub changed: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Effects {
    pub sources: Vec<Effect>,
    /// Drives that have no torque even with everything closed.
    pub dead: Vec<String>,
    /// Drives without a safety telegram: nothing can be said about them.
    pub unknown: Vec<String>,
    /// So many lines of the description stand in for safety blocks.
    pub assumed: usize,
    /// It took too long, so some contacts are missing.
    pub cut: bool,
}

fn names(ex: &Ex, out: &mut Vec<String>) {
    match ex {
        Ex::Var(path) => out.push(find::spell(path)),
        Ex::Not(x) | Ex::Neg(x) => names(x, out),
        Ex::Bin(_, a, b) => {
            names(a, out);
            names(b, out);
        }
        Ex::Lit(_) | Ex::Call(..) => {}
    }
}

/// The contacts at the beginning of the safety circuit, with what somebody has called them.
fn sources(plan: &Plan) -> Vec<(String, String)> {
    let key = |name: &str| name.to_lowercase();
    let driven: HashSet<String> = plan.links.iter().map(|l| key(&l.to)).collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let given = plan.initial.iter().filter(|i| i.origin == "safety");
    let read = plan.links.iter().filter(|l| l.origin == "safety");
    let read = read.flat_map(|l| {
        let mut all = Vec::new();
        if let Ok(ex) = Parser::operand(&l.when) {
            names(&ex, &mut all);
        }
        all
    });
    let named = given.map(|i| i.to.clone()).chain(read);
    for name in named {
        if !driven.contains(&key(&name)) && seen.insert(key(&name)) {
            let own = plan.initial.iter().find(|i| key(&i.to) == key(&name));
            out.push((name, own.map(|i| i.label.clone()).unwrap_or_default()));
        }
    }
    out
}

struct Try {
    cpu: Cpu,
    plant: Plant,
}

impl Try {
    fn torque(&self, plan: &Plan) -> Vec<Option<bool>> {
        let bit = |at: u32| Ptr {
            area: OUTPUTS,
            bit: at.saturating_mul(8),
            ty: 0,
        };
        let on = |d: &super::drive::Plan| {
            let v = self.cpu.read(bit(d.safety?.output), Elem::Bool)?;
            Some(v.bool())
        };
        plan.drives.iter().map(on).collect()
    }

    /// Runs until the bits of the safety circuit stand still.
    fn settle(&mut self, held: Option<(Ptr, bool)>, watched: &[Ptr], plan: &Plan) {
        let mut last = Vec::new();
        let mut quiet = 0;
        for _ in 0..MOST {
            if let Some((at, on)) = held {
                self.cpu.write(at, Elem::Bool, &V::B(on));
            }
            if !self.cpu.scan() {
                break;
            }
            if let Some((at, on)) = held {
                self.cpu.write(at, Elem::Bool, &V::B(on));
            }
            self.plant.step(&mut self.cpu);
            let now = (self.bits(watched), self.torque(plan));
            quiet = if last.first() == Some(&now) {
                quiet + 1
            } else {
                0
            };
            last = vec![now];
            if quiet >= QUIET {
                break;
            }
        }
    }

    fn bits(&self, of: &[Ptr]) -> Vec<bool> {
        let bit = |at: &Ptr| self.cpu.read(*at, Elem::Bool).is_some_and(|v| v.bool());
        of.iter().map(bit).collect()
    }
}

fn bit_of(prog: &Program, name: &str) -> Option<Ptr> {
    let at = find::locate(prog, name)?;
    matches!(prog.types.info(at.ty).ty, Ty::El(Elem::Bool)).then_some(at)
}

pub fn work(twin: Twin) -> Result<Effects, String> {
    let begun = Instant::now();
    let plan = twin.plant.as_ref().map(|p| p.plan.clone());
    let plan = plan.ok_or("S7_NO_PLACE: there is no plant")?;
    let prog = twin.program;
    let mut cpu = Cpu::new(prog.clone(), twin.clock, twin.zone);
    cpu.cycle = twin.cycle_ms;
    let mut plant = Plant::new(Plan::clone(&plan), &prog);
    plant.begin(&mut cpu);
    let mut now = Try { cpu, plant };
    let links = plan.links.iter().filter(|l| l.origin == "safety");
    let watched: Vec<(String, Ptr)> = links
        .filter_map(|l| Some((l.to.clone(), bit_of(&prog, &l.to)?)))
        .collect();
    let places: Vec<Ptr> = watched.iter().map(|w| w.1).collect();
    now.settle(None, &places, &plan);
    let (rest, torque) = (now.bits(&places), now.torque(&plan));
    let (saved, plant) = (now.cpu.save(), now.plant.clone());
    let drive = |wanted: Option<bool>| {
        let all = plan.drives.iter().zip(&torque);
        let all = all.filter(|(_, on)| **on == wanted);
        all.map(|(d, _)| d.name.clone()).collect::<Vec<_>>()
    };
    let mut out = Effects {
        dead: drive(Some(false)),
        unknown: drive(None),
        assumed: plan.links.iter().filter(|l| l.origin == "safety").count(),
        ..Effects::default()
    };
    let all = sources(&plan);
    let mut known = HashSet::new();
    out.cut = all.len() > MAX_SOURCES;
    for (name, label) in all.into_iter().take(MAX_SOURCES) {
        if begun.elapsed() > LIMIT {
            out.cut = true;
            break;
        }
        // The same contact may be written in two ways.
        let Some(at) = bit_of(&prog, &name).filter(|at| known.insert((at.area, at.bit))) else {
            continue;
        };
        now.cpu.restore(&saved);
        now.plant = plant.clone();
        let on = now.cpu.read(at, Elem::Bool).is_some_and(|v| v.bool());
        now.settle(Some((at, !on)), &places, &plan);
        let lost = plan.drives.iter().zip(&torque).zip(now.torque(&plan));
        let lost = lost.filter(|((_, was), is)| **was == Some(true) && *is == Some(false));
        let bits = now.bits(&places);
        let mut seen = HashSet::new();
        let changed = watched.iter().zip(&rest).zip(&bits);
        let changed = changed
            .filter(|((_, was), is)| was != is)
            .map(|((w, _), _)| &w.0);
        out.sources.push(Effect {
            name,
            label,
            value: if on { "FALSE" } else { "TRUE" }.into(),
            drives: lost.map(|((d, _), _)| d.name.clone()).collect(),
            changed: changed.filter(|n| seen.insert(*n)).cloned().collect(),
        });
    }
    Ok(out)
}

/// A program is recursive as deep as its blocks; this has a stack of its own for it.
pub fn effects(twin: Twin) -> Result<Effects, String> {
    super::trial::aside(move || work(twin))
}
