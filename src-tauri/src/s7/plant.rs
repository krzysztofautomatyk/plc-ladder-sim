//! The machines around the simulated CPU: drives that follow their control words, signals
//! that answer to outputs, and tracks on which carriers move from stop to stop.
//!
//! What stands where is no part of the application. It comes as a file that names the
//! variables of the program, so every plant can have one.

mod goal;
mod plan;
mod run;
mod when;

pub use goal::*;
pub use plan::*;
pub use when::*;

use super::drive::{Drive, Motion};
use super::exec::{cast, Cpu};
use super::find;
use super::ir::Program;
use super::scl::{Ex, Op, Parser};
use super::types::{Elem, Ty};
use super::value::{self, Kind, Ptr, V};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What is wrong with a line of the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Fault {
    /// The program does not have it, so the line does nothing.
    Missing,
    /// The value does not fit the variable.
    Value,
    /// The plant itself writes this variable in every scan, so the line has no effect.
    Driven,
    Twice,
    /// A word that this application does not know.
    Word,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    pub kind: Fault,
    pub place: String,
    pub text: String,
}

/// A signal that keeps a condition from being fulfilled.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Missing {
    pub name: String,
    pub value: String,
    pub wanted: String,
    /// One of several ways: another one in its place does as well.
    pub choice: bool,
}

// ---------------------------------------------------------------------------
// The plant as it runs
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Linked {
    /// Its number in the plan.
    of: usize,
    to: Goal,
    when: When,
    start: Option<When>,
    /// Rising or falling edge, and what the condition was.
    edge: Option<bool>,
    was: bool,
    delays: (i64, i64),
    /// What is shown now, and since when the condition says something else.
    now: bool,
    since: Option<i64>,
}

#[derive(Clone)]
struct Way {
    length: f64,
    drive: Option<usize>,
    speed: f64,
    /// Place, condition and number in the plan.
    stops: Vec<(f64, When, usize)>,
    exits: Vec<(usize, When, String)>,
}

/// One signal can come from several places.
#[derive(Clone)]
struct Eye {
    to: Goal,
    inverted: bool,
    /// Track, begin, end and the kind of the carriers.
    looks: Vec<(usize, f64, f64, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Load {
    track: usize,
    at: f64,
    /// Its number in the plan.
    of: usize,
}

/// What the window draws, with the numbers of the plan: what the program does not have is `None`.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    pub drives: Vec<Option<Motion>>,
    /// Track and place of every carrier.
    pub carriers: Vec<Option<(usize, f64)>>,
    /// Which stops of every track are open.
    pub stops: Vec<Vec<bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Waits,
    Down,
    Done,
}

/// A button of the start and how far it is.
#[derive(Debug, Clone)]
struct Button {
    /// Its number in the plan.
    of: usize,
    to: Goal,
    at: i64,
    hold: i64,
    stage: Stage,
}

/// Everything that changes; a saved state of the CPU has a copy of it.
#[derive(Clone)]
pub struct Plant {
    pub plan: std::sync::Arc<Plan>,
    links: Vec<Linked>,
    drives: Vec<Drive>,
    /// Which of `drives` a drive of the plan is.
    drive_of: Vec<Option<usize>>,
    pulses: Vec<(Goal, usize, f64)>,
    ways: Vec<Way>,
    eyes: Vec<Eye>,
    initial: Vec<(Ptr, String)>,
    presses: Vec<Button>,
    /// When the start was asked for.
    started: Option<i64>,
    loads: Vec<Load>,
    pub problems: Vec<Problem>,
}
impl Plant {
    pub fn new(plan: Plan, prog: &Program) -> Self {
        let mut problems = Vec::new();
        let mut miss = |place: &str, text: String| {
            problems.push(Problem {
                kind: Fault::Missing,
                place: place.into(),
                text,
            });
        };
        let mut links = Vec::new();
        for (of, l) in plan.links.iter().enumerate() {
            let start = match l.start.trim() {
                "" => Ok(None),
                text => When::read(prog, text).map(Some),
            };
            let edge = match l.edge.as_str() {
                "" => Ok(None),
                "rise" => Ok(Some(true)),
                "fall" => Ok(Some(false)),
                other => Err(other.to_string()),
            };
            match (
                Goal::read(prog, &l.to),
                When::read(prog, &l.when),
                start,
                edge,
            ) {
                (Ok(to), Ok(when), Ok(start), Ok(edge)) => links.push(Linked {
                    of,
                    to,
                    when,
                    start,
                    edge,
                    was: false,
                    delays: (l.on_ms.max(0), l.off_ms.max(0)),
                    now: false,
                    since: None,
                }),
                (a, b, c, d) => {
                    let e = a.err().or(b.err()).or(c.err()).or(d.err());
                    miss(&l.to, e.unwrap_or_default());
                }
            }
        }
        let mut initial = Vec::new();
        for v in &plan.initial {
            match find::locate(prog, &v.to) {
                Some(at) => initial.push((at, v.value.clone())),
                None => miss(&v.to, v.to.clone()),
            }
        }
        let mut presses = Vec::new();
        for (of, p) in plan.start.iter().enumerate() {
            match Goal::read(prog, &p.to) {
                Ok(to) => presses.push(Button {
                    of,
                    to,
                    at: p.at,
                    hold: p.hold.max(1),
                    stage: Stage::Waits,
                }),
                Err(e) => miss(&p.to, e),
            }
        }
        let mut drives = Vec::new();
        let mut drive_of = Vec::new();
        let mut numbers: HashMap<&str, usize> = HashMap::new();
        for d in &plan.drives {
            match Drive::new(d, prog) {
                Ok(drive) => {
                    numbers.insert(&d.name, drives.len());
                    drive_of.push(Some(drives.len()));
                    drives.push(drive);
                }
                Err(e) => {
                    drive_of.push(None);
                    miss(&d.name, e);
                }
            }
        }
        let mut pulses = Vec::new();
        for p in &plan.pulses {
            match (Goal::read(prog, &p.to), numbers.get(p.drive.as_str())) {
                (Ok(to), Some(d)) if p.every > 0.0 => pulses.push((to, *d, p.every)),
                (Err(e), _) => miss(&p.to, e),
                _ => miss(&p.to, p.drive.clone()),
            }
        }
        let tracks: HashMap<&str, usize> = plan
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.name.as_str(), i))
            .collect();
        let mut ways = Vec::new();
        let mut eyes: Vec<Eye> = Vec::new();
        for (i, t) in plan.tracks.iter().enumerate() {
            let mut way = Way {
                length: t.length.max(0.01),
                drive: numbers.get(t.drive.as_str()).copied(),
                speed: t.speed.max(0.0),
                stops: vec![],
                exits: vec![],
            };
            if way.drive.is_none() && !t.drive.is_empty() {
                miss(&t.name, t.drive.clone());
            }
            for (n, s) in t.stops.iter().enumerate() {
                match When::read(prog, &s.open) {
                    Ok(open) => way.stops.push((s.at, open, n)),
                    Err(e) => miss(&t.name, e),
                }
            }
            way.stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            for s in &t.sensors {
                match Goal::read(prog, &s.to) {
                    Ok(to) => {
                        let look = (i, s.from, s.until, s.kind.clone());
                        match eyes
                            .iter_mut()
                            .find(|e| e.to.at == to.at && e.to.elem == to.elem)
                        {
                            Some(eye) => eye.looks.push(look),
                            None => eyes.push(Eye {
                                to,
                                inverted: s.inverted,
                                looks: vec![look],
                            }),
                        }
                    }
                    Err(e) => miss(&t.name, e),
                }
            }
            for e in &t.exits {
                let when = if e.when.trim().is_empty() {
                    "TRUE"
                } else {
                    &e.when
                };
                match (tracks.get(e.to.as_str()), When::read(prog, when)) {
                    (Some(to), Ok(when)) => way.exits.push((*to, when, e.kind.clone())),
                    (None, _) => miss(&t.name, e.to.clone()),
                    (_, Err(e)) => miss(&t.name, e),
                }
            }
            ways.push(way);
        }
        let mut loads = Vec::new();
        for (of, c) in plan.carriers.iter().enumerate() {
            match tracks.get(c.track.as_str()) {
                Some(track) => loads.push(Load {
                    track: *track,
                    at: c.at,
                    of,
                }),
                None => miss(&c.name, c.track.clone()),
            }
        }
        for c in &plan.controls {
            if let Err(e) = Goal::read(prog, &c.to) {
                miss(&c.to, e);
            }
        }
        for r in &plan.ready {
            if let Err(e) = When::read(prog, &r.when) {
                miss(
                    if r.label.is_empty() {
                        &r.when
                    } else {
                        &r.label
                    },
                    e,
                );
            }
        }
        let own = links.iter().filter(|l| l.start.is_none()).map(|l| l.to);
        let own = own.chain(pulses.iter().map(|p| p.0));
        let own: Vec<Goal> = own.chain(eyes.iter().map(|e| e.to)).collect();
        problems.extend(doubts(&plan, prog, &own));
        Self {
            plan: std::sync::Arc::new(plan),
            links,
            drives,
            drive_of,
            pulses,
            ways,
            eyes,
            initial,
            presses,
            started: None,
            loads,
            problems,
        }
    }

    /// Texts of a plan that is described anew while the machines stand where they are.
    pub fn describe(&mut self, plan: Plan, prog: &Program) {
        self.problems = Self::new(plan.clone(), prog).problems;
        self.plan = std::sync::Arc::new(plan);
    }

    /// The same machines around a changed program: they stand and move as they did.
    pub fn carried(&self, prog: &Program) -> Self {
        let mut new = Self::new(Plan::clone(&self.plan), prog);
        for l in &mut new.links {
            if let Some(old) = self.links.iter().find(|o| o.of == l.of) {
                (l.was, l.now, l.since) = (old.was, old.now, old.since);
            }
        }
        for p in &mut new.presses {
            if let Some(old) = self.presses.iter().find(|o| o.of == p.of) {
                p.stage = old.stage;
            }
        }
        for (to, from) in new.drive_of.iter().zip(&self.drive_of) {
            let to = to.and_then(|i| new.drives.get_mut(i));
            if let (Some(to), Some(from)) = (to, from.and_then(|i| self.drives.get(i))) {
                to.go_on(from);
            }
        }
        new.started = self.started;
        new.loads.clone_from(&self.loads);
        new
    }
}
