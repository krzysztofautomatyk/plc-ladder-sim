//! The machines around the simulated CPU: drives that follow their control words, signals
//! that answer to outputs, and tracks on which carriers move from stop to stop.
//!
//! What stands where is no part of the application. It comes as a file that names the
//! variables of the program, so every plant can have one.

use super::drive::{Drive, Motion};
use super::exec::{cast, Cpu};
use super::find;
use super::ir::Program;
use super::scl::{Ex, Op, Parser};
use super::types::{Elem, Ty};
use super::value::{self, Kind, Ptr, V};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A variable follows a condition, for example a limit switch its valve.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Link {
    pub to: String,
    /// SCL: `"Valve" AND NOT "Stop"`, `TRUE`, `5`.
    pub when: String,
    /// Where it stands, the variable comes only with this one and stays as long as `when`
    /// holds: an emergency stop that waits for its acknowledgement.
    pub start: String,
    /// `rise` or `fall`: it is there for one scan when the condition comes or goes.
    pub edge: String,
    /// Delays for coming and going.
    pub on_ms: i64,
    pub off_ms: i64,
    pub note: String,
    pub label: String,
    /// Where the signal comes from, as in `Initial`.
    pub origin: String,
    /// Not proven by the program: somebody has assumed it.
    pub assumed: bool,
}

/// A value that is there from the beginning, and that everybody may change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Initial {
    pub to: String,
    pub value: String,
    pub note: String,
    pub label: String,
    pub group: String,
    /// One of `ORIGINS`.
    pub origin: String,
    /// Not proven by the program: somebody has assumed it.
    pub assumed: bool,
}

/// Where a signal comes from: a contact, another PLC, a panel, the safety program, a device,
/// a parameter.
pub const ORIGINS: [&str; 7] = ["", "contact", "plc", "hmi", "safety", "device", "parameter"];

/// A signal that the user works with while the plant runs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Control {
    pub to: String,
    pub label: String,
    pub group: String,
    /// `switch`, `button` or `value`.
    pub mode: String,
    /// A contact that opens: off while the button is pressed.
    pub inverted: bool,
    pub unit: String,
    pub note: String,
}

/// One value of a set.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct SetValue {
    pub to: String,
    pub value: String,
    /// Why it gets this value.
    pub note: String,
    /// One of `ORIGINS`.
    pub origin: String,
    pub assumed: bool,
}

/// Values that one click writes, all of them or none: a button on the drawing says
/// `{"do": "apply", "to": <id>}`. They are written once and not held.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ValueSet {
    pub id: String,
    pub name: String,
    pub note: String,
    /// A client or a file has brought it, and the user has not approved it yet.
    pub proposed: bool,
    pub values: Vec<SetValue>,
}

pub const MAX_SETS: usize = 20;
pub const MAX_SET_VALUES: usize = 100;

/// Something that has to be fulfilled so that the plant runs, in the order of the search.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Ready {
    pub when: String,
    pub label: String,
    pub hint: String,
    pub group: String,
    /// Has to be fulfilled so long after the start; 0 is a condition for the start.
    pub within_ms: i64,
}

/// A button that somebody presses when the plant is started.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Press {
    pub to: String,
    /// Milliseconds after the start, and how long it is held.
    pub at: i64,
    pub hold: i64,
    pub note: String,
    pub label: String,
}

/// A counter or a sensor that goes on and off with the way of a drive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Pulse {
    pub to: String,
    pub drive: String,
    /// Way of one period in metres; the signal is there for its first half.
    pub every: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Stop {
    pub at: f64,
    /// Carriers pass while this is fulfilled.
    pub open: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Sensor {
    pub to: String,
    /// The signal is there while a carrier stands between the two.
    pub from: f64,
    pub until: f64,
    /// Off instead of on.
    pub inverted: bool,
    /// It sees only carriers of this kind.
    pub kind: String,
}

/// Where a track goes on, and when: the first way that is fulfilled counts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Exit {
    pub to: String,
    pub when: String,
    /// Only carriers of this kind go there.
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Track {
    pub name: String,
    pub length: f64,
    /// Whose chain takes the carriers along.
    pub drive: String,
    /// Metres per second where no drive of this program moves it.
    pub speed: f64,
    pub stops: Vec<Stop>,
    pub sensors: Vec<Sensor>,
    pub exits: Vec<Exit>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Carrier {
    pub name: String,
    pub track: String,
    pub at: f64,
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub name: String,
    /// Room that a carrier takes on its track, in metres.
    pub spacing: f64,
    pub initial: Vec<Initial>,
    pub start: Vec<Press>,
    pub links: Vec<Link>,
    pub drives: Vec<super::drive::Plan>,
    pub pulses: Vec<Pulse>,
    pub tracks: Vec<Track>,
    pub carriers: Vec<Carrier>,
    pub controls: Vec<Control>,
    pub ready: Vec<Ready>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<ValueSet>,
}

impl Plan {
    /// What no set may be, whatever the program has.
    pub fn limits(&self) -> Result<(), String> {
        if self.sets.len() > MAX_SETS {
            return Err(format!("at most {MAX_SETS} sets"));
        }
        let mut ids = std::collections::HashSet::new();
        for set in &self.sets {
            let id = &set.id;
            if id.trim().is_empty() || !ids.insert(id) {
                return Err(format!("sets: the id {id} is empty or there twice"));
            }
            if set.values.len() > MAX_SET_VALUES {
                return Err(format!("set {id}: at most {MAX_SET_VALUES} values"));
            }
            let mut names = std::collections::HashSet::new();
            for v in &set.values {
                if v.to.trim().is_empty() || !names.insert(v.to.to_lowercase()) {
                    return Err(format!("set {id}: {} is empty or there twice", v.to));
                }
            }
        }
        Ok(())
    }

    /// Whether the machines are the same, whatever is written about them.
    pub fn same_machines(&self, other: &Self) -> bool {
        let bare = |plan: &Self| {
            let mut plan = plan.clone();
            (plan.name, plan.controls, plan.ready, plan.sets) = Default::default();
            for v in &mut plan.initial {
                *v = Initial {
                    to: std::mem::take(&mut v.to),
                    value: std::mem::take(&mut v.value),
                    ..Initial::default()
                };
            }
            for l in &mut plan.links {
                (l.note, l.label, l.origin, l.assumed) = Default::default();
            }
            for p in &mut plan.start {
                (p.note, p.label) = Default::default();
            }
            plan
        };
        bare(self) == bare(other)
    }
}

impl Plan {
    /// So much of it the program does not prove, and how much of that is about safety. What
    /// stands in for a safety signal is always assumed, whether somebody has said so or not.
    pub fn assumed(&self) -> (usize, usize) {
        let initial = self.initial.iter().map(|i| (i.assumed, &i.origin));
        let links = self.links.iter().map(|l| (l.assumed, &l.origin));
        let mut found = (0, 0);
        for (assumed, origin) in initial.chain(links) {
            let safety = origin == "safety";
            found.0 += usize::from(assumed || safety);
            found.1 += usize::from(safety);
        }
        found
    }
}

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
// Conditions
// ---------------------------------------------------------------------------

/// A condition whose variables have been found.
#[derive(Debug, Clone)]
pub enum When {
    Value(V, Elem),
    /// With its name as it is written, for `why`.
    Var(Ptr, Elem, std::sync::Arc<str>),
    Not(Box<When>),
    Bin(Op, Box<When>, Box<When>),
}

impl When {
    pub fn read(prog: &Program, text: &str) -> Result<Self, String> {
        if text.len() > super::scene::MAX_CONDITION {
            return Err("a condition that is too long".into());
        }
        Self::of(prog, &Parser::operand(text)?)
    }

    fn of(prog: &Program, ex: &Ex) -> Result<Self, String> {
        Ok(match ex {
            Ex::Lit(text) => {
                let (v, kind) = value::literal(text).ok_or_else(|| text.clone())?;
                let elem = match kind {
                    Kind::El(e) => e,
                    Kind::Int => Elem::LInt,
                    Kind::Real => Elem::LReal,
                    Kind::Text => return Err(text.clone()),
                };
                Self::Value(v, elem)
            }
            Ex::Var(path) => {
                let at = find::locate_path(prog, path).ok_or_else(|| find::spell(path))?;
                match prog.types.info(at.ty).ty {
                    Ty::El(e) => Self::Var(at, e, find::spell(path).into()),
                    _ => return Err(find::spell(path)),
                }
            }
            Ex::Not(x) => Self::Not(Box::new(Self::of(prog, x)?)),
            Ex::Neg(x) => {
                let zero = Self::Value(V::I(0), Elem::LInt);
                Self::Bin(Op::Sub, Box::new(zero), Box::new(Self::of(prog, x)?))
            }
            Ex::Bin(op, a, b) => Self::Bin(
                *op,
                Box::new(Self::of(prog, a)?),
                Box::new(Self::of(prog, b)?),
            ),
            Ex::Call(..) => return Err("a call".into()),
        })
    }

    pub fn work(&self, cpu: &Cpu) -> (V, Elem) {
        match self {
            Self::Value(v, e) => (v.clone(), *e),
            Self::Var(at, e, _) => (cpu.read(*at, *e).unwrap_or_default(), *e),
            Self::Not(x) => (V::B(!x.holds(cpu)), Elem::Bool),
            Self::Bin(op, a, b) => {
                let ((x, p), (y, q)) = (a.work(cpu), b.work(cpu));
                bin(
                    *op,
                    &cast(&x, p, wide(p)),
                    &cast(&y, q, wide(q)),
                    p.float() || q.float(),
                )
            }
        }
    }

    pub fn holds(&self, cpu: &Cpu) -> bool {
        self.work(cpu).0.bool()
    }

    /// Its value as a watch table shows it.
    pub fn shown(&self, cpu: &Cpu) -> String {
        let (v, e) = self.work(cpu);
        value::show(&v, Some(e))
    }

    fn spelt(&self) -> String {
        match self {
            Self::Value(v, e) => value::show(v, Some(*e)),
            Self::Var(_, _, name) => name.to_string(),
            Self::Not(_) | Self::Bin(..) => "(…)".into(),
        }
    }

    /// The signals that keep this from being `wanted`.
    pub fn why(&self, cpu: &Cpu, wanted: bool, out: &mut Vec<Missing>) {
        if self.holds(cpu) == wanted {
            return;
        }
        match self {
            Self::Value(..) => {}
            Self::Var(_, _, name) => {
                let text = |on: bool| if on { "TRUE" } else { "FALSE" }.to_string();
                let one = Missing {
                    name: name.to_string(),
                    value: self.shown(cpu),
                    wanted: text(wanted),
                    choice: false,
                };
                if !out
                    .iter()
                    .any(|m| m.name == one.name && m.wanted == one.wanted)
                {
                    out.push(one);
                }
            }
            Self::Not(x) => x.why(cpu, !wanted, out),
            Self::Bin(op @ (Op::And | Op::Or), a, b) => {
                let begin = out.len();
                a.why(cpu, wanted, out);
                b.why(cpu, wanted, out);
                // One side of an OR is enough, and so is one side to end an AND.
                if (*op == Op::Or) == wanted {
                    for one in out.iter_mut().skip(begin) {
                        one.choice = true;
                    }
                }
            }
            Self::Bin(op, a, b) => {
                let sign = match op {
                    Op::Eq => "=",
                    Op::Ne | Op::Xor => "<>",
                    Op::Lt => "<",
                    Op::Le => "<=",
                    Op::Gt => ">",
                    Op::Ge => ">=",
                    _ => "…",
                };
                let not = if wanted { "" } else { "NOT " };
                out.push(Missing {
                    name: a.spelt(),
                    value: a.shown(cpu),
                    wanted: format!("{not}{sign} {} ({})", b.spelt(), b.shown(cpu)),
                    choice: false,
                });
            }
        }
    }
}

fn wide(e: Elem) -> Elem {
    match e {
        Elem::Bool => Elem::Bool,
        e if e.float() => Elem::LReal,
        _ => e,
    }
}

fn bin(op: Op, a: &V, b: &V, float: bool) -> (V, Elem) {
    let yes = |b| (V::B(b), Elem::Bool);
    let order = a.float().partial_cmp(&b.float());
    match op {
        Op::And => return yes(a.bool() && b.bool()),
        Op::Or => return yes(a.bool() || b.bool()),
        Op::Xor => return yes(a.bool() != b.bool()),
        Op::Eq => return yes(order.is_some_and(|o| o.is_eq())),
        Op::Ne => return yes(!order.is_some_and(|o| o.is_eq())),
        Op::Lt => return yes(order.is_some_and(|o| o.is_lt())),
        Op::Le => return yes(order.is_some_and(|o| o.is_le())),
        Op::Gt => return yes(order.is_some_and(|o| o.is_gt())),
        Op::Ge => return yes(order.is_some_and(|o| o.is_ge())),
        _ => {}
    }
    if float {
        let (x, y) = (a.float(), b.float());
        let v = match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            Op::Div => x / y,
            Op::Mod => x % y,
            _ => x.powf(y),
        };
        return (V::F(v), Elem::LReal);
    }
    let (x, y) = (a.int(), b.int());
    let v = match op {
        Op::Add => x.checked_add(y),
        Op::Sub => x.checked_sub(y),
        Op::Mul => x.checked_mul(y),
        Op::Div => x.checked_div(y),
        Op::Mod => x.checked_rem(y),
        _ => None,
    };
    (V::I(v.unwrap_or(0)), Elem::LInt)
}

/// A variable that the plant writes.
#[derive(Debug, Clone, Copy)]
pub struct Goal {
    at: Ptr,
    elem: Elem,
}

impl Goal {
    pub fn read(prog: &Program, text: &str) -> Result<Self, String> {
        let at = find::locate(prog, text).ok_or_else(|| text.to_string())?;
        match prog.types.info(at.ty).ty {
            Ty::El(elem) => Ok(Self { at, elem }),
            _ => Err(text.to_string()),
        }
    }

    /// Whether somebody can type this for it.
    pub fn takes(&self, text: &str) -> bool {
        find::typed(text, self.elem).is_some()
    }

    pub fn write(&self, cpu: &mut Cpu, v: &V, from: Elem) {
        cpu.write(self.at, self.elem, &cast(v, from, self.elem));
    }

    pub fn bit(&self, cpu: &mut Cpu, on: bool) {
        self.write(cpu, &V::B(on), Elem::Bool);
    }
}

// ---------------------------------------------------------------------------
// The plant as it runs
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Linked {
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
        for l in &plan.links {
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
        for p in &plan.start {
            match Goal::read(prog, &p.to) {
                Ok(to) => presses.push(Button {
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

    /// What is there before the first scan: contacts that are closed, doors that are shut.
    pub fn begin(&mut self, cpu: &mut Cpu) {
        for (at, value) in &self.initial {
            find::write(cpu, *at, value);
        }
        // What stays by itself begins as it was told.
        for l in self
            .links
            .iter_mut()
            .filter(|l| l.start.is_some() && l.to.elem == Elem::Bool)
        {
            l.now = cpu.read(l.to.at, Elem::Bool).is_some_and(|v| v.bool());
        }
    }

    /// Presses the buttons that start the plant, one after the other.
    pub fn launch(&mut self, cpu: &Cpu) {
        self.started = Some(cpu.now);
        for p in &mut self.presses {
            p.stage = Stage::Waits;
        }
    }

    fn press(&mut self, cpu: &mut Cpu) {
        let Some(begin) = self.started else { return };
        let t = cpu.now - begin;
        for p in &mut self.presses {
            // For one scan at least, however long the scans are.
            p.stage = match p.stage {
                Stage::Waits if t >= p.at => {
                    p.to.bit(cpu, true);
                    Stage::Down
                }
                Stage::Down if t >= p.at + p.hold => {
                    p.to.bit(cpu, false);
                    Stage::Done
                }
                stage => stage,
            };
        }
        if self.presses.iter().all(|p| p.stage == Stage::Done) {
            self.started = None;
        }
    }

    /// Runs the plant for the time of one scan. It reads the outputs that the program has
    /// just written and leaves the inputs for the next scan.
    pub fn step(&mut self, cpu: &mut Cpu) {
        let ms = cpu.cycle.max(1);
        self.press(cpu);
        for l in &mut self.links {
            let (v, elem) = l.when.work(cpu);
            if l.to.elem != Elem::Bool {
                l.to.write(cpu, &v, elem);
                continue;
            }
            let mut wanted = v.bool();
            if let Some(start) = &l.start {
                wanted &= l.now || start.holds(cpu);
            }
            if let Some(rising) = l.edge {
                let came = wanted != l.was && wanted == rising;
                l.was = wanted;
                l.to.bit(cpu, came);
                continue;
            }
            if wanted == l.now {
                l.since = None;
            } else {
                let since = *l.since.get_or_insert(cpu.now);
                let delay = if wanted { l.delays.0 } else { l.delays.1 };
                if cpu.now - since >= delay {
                    l.now = wanted;
                    l.since = None;
                }
            }
            l.to.bit(cpu, l.now);
        }
        for d in &mut self.drives {
            d.step(cpu, ms as f64 / 1000.0);
        }
        for (to, drive, every) in &self.pulses {
            let way = self.drives.get(*drive).map_or(0.0, |d| d.way);
            to.bit(cpu, way.rem_euclid(*every) < every / 2.0);
        }
        self.carry(cpu, ms as f64 / 1000.0);
        for eye in &self.eyes {
            let there = self.loads.iter().enumerate().any(|(n, l)| {
                eye.looks.iter().any(|(track, from, until, kind)| {
                    l.track == *track && l.at >= *from && l.at <= *until && self.is(n, kind)
                })
            });
            eye.to.bit(cpu, there != eye.inverted);
        }
    }

    /// Whether a carrier is of this kind; without one all of them are.
    fn is(&self, carrier: usize, kind: &str) -> bool {
        kind.is_empty()
            || self
                .plan
                .carriers
                .get(self.loads.get(carrier).map_or(usize::MAX, |l| l.of))
                .is_some_and(|c| c.kind == kind)
    }

    fn carry(&mut self, cpu: &Cpu, seconds: f64) {
        let spacing = self.plan.spacing.max(0.0);
        // Those in front go first, so that a queue moves as one.
        let mut order: Vec<usize> = (0..self.loads.len()).collect();
        let at = |i: &usize| self.loads.get(*i).map_or(0.0, |l| l.at);
        order.sort_by(|a, b| at(b).total_cmp(&at(a)));
        for i in order {
            let Some(load) = self.loads.get(i).copied() else {
                continue;
            };
            let Some(way) = self.ways.get(load.track) else {
                continue;
            };
            let speed = way
                .drive
                .and_then(|d| self.drives.get(d))
                .map_or(way.speed, |d| d.metres.abs());
            // Which way a motor turns depends on how it is mounted; a chain has one direction.
            if speed <= 0.0 {
                continue;
            }
            let mut goal = load.at + speed * seconds;
            // A closed stop holds what stands in front of it, and not what has passed it.
            let held = way
                .stops
                .iter()
                .find(|(at, open, _)| *at >= load.at && *at < goal && !open.holds(cpu));
            if let Some((at, ..)) = held {
                goal = *at;
            }
            let ahead = self.ahead(i, load.track, load.at);
            if let Some(next) = ahead {
                goal = goal.min((next - spacing).max(load.at));
            }
            let mut new = Load { at: goal, ..load };
            // A closed stop at the very end holds it too.
            if goal >= way.length && held.is_none() {
                let exit = way
                    .exits
                    .iter()
                    .find(|(_, when, kind)| self.is(i, kind) && when.holds(cpu));
                // Without a way on it waits at the end.
                new.at = way.length;
                if let Some((to, ..)) = exit {
                    let first = self.ahead(i, *to, -1.0);
                    if first.is_none_or(|first| first >= spacing) {
                        new = Load {
                            track: *to,
                            at: goal - way.length,
                            ..load
                        };
                    }
                }
            }
            if let Some(l) = self.loads.get_mut(i) {
                *l = new;
            }
        }
    }

    /// The next carrier in front on the same track.
    fn ahead(&self, me: usize, track: usize, at: f64) -> Option<f64> {
        let others = self.loads.iter().enumerate();
        let front = others
            .filter(|(i, l)| *i != me && l.track == track && (l.at > at || l.at == at && *i > me));
        front.map(|(_, l)| l.at).min_by(f64::total_cmp)
    }

    pub fn picture(&self, cpu: &Cpu) -> Picture {
        let motion = |of: &Option<usize>| Some(self.drives.get((*of)?)?.motion());
        let mut carriers = vec![None; self.plan.carriers.len()];
        for l in &self.loads {
            if let Some(place) = carriers.get_mut(l.of) {
                *place = Some((l.track, l.at));
            }
        }
        let stops = self.plan.tracks.iter().zip(&self.ways).map(|(t, w)| {
            let open = |n| w.stops.iter().find(|s| s.2 == n);
            let open = |n| open(n).is_some_and(|s| s.1.holds(cpu));
            (0..t.stops.len()).map(open).collect()
        });
        Picture {
            drives: self.drive_of.iter().map(motion).collect(),
            carriers,
            stops: stops.collect(),
        }
    }

    /// Takes a carrier of the plan by hand to another place.
    pub fn put(&mut self, carrier: usize, track: usize, at: f64) -> bool {
        let known = self
            .ways
            .get(track)
            .is_some_and(|w| (0.0..=w.length).contains(&at));
        let load = self.loads.iter_mut().find(|l| l.of == carrier);
        match load.filter(|_| known) {
            Some(l) => {
                *l = Load { track, at, ..*l };
                true
            }
            None => false,
        }
    }

    pub fn trip(&mut self, drive: usize, on: bool) -> bool {
        let own = self.drive_of.get(drive).copied().flatten();
        match own.and_then(|n| self.drives.get_mut(n)) {
            Some(d) => {
                d.trip(on);
                true
            }
            None => false,
        }
    }
}

/// Lines of a plan that are read, but that do not do what they say.
fn doubts(plan: &Plan, prog: &Program, own: &[Goal]) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut tell = |kind, place: &str, text: &str| {
        out.push(Problem {
            kind,
            place: place.into(),
            text: text.into(),
        });
    };
    let driven = |at: Ptr| own.iter().any(|g| g.at == at);
    let mut seen = std::collections::HashSet::new();
    for v in &plan.initial {
        if !ORIGINS.contains(&v.origin.as_str()) {
            tell(Fault::Word, &v.to, &v.origin);
        }
        let Some(at) = find::locate(prog, &v.to) else {
            continue;
        };
        if !find::takes(prog, at, &v.value) {
            tell(Fault::Value, &v.to, &v.value);
        }
        if !seen.insert((at.area, at.bit, at.ty)) {
            tell(Fault::Twice, &v.to, &v.value);
        }
        if driven(at) {
            tell(Fault::Driven, &v.to, &v.value);
        }
    }
    for l in &plan.links {
        if !ORIGINS.contains(&l.origin.as_str()) {
            tell(Fault::Word, &l.to, &l.origin);
        }
    }
    let pressed = plan.start.iter().map(|p| &p.to);
    for to in pressed.chain(plan.controls.iter().map(|c| &c.to)) {
        if find::locate(prog, to).is_some_and(driven) {
            tell(Fault::Driven, to, "");
        }
    }
    for c in &plan.controls {
        if !["switch", "button", "value"].contains(&c.mode.as_str()) {
            tell(Fault::Word, &c.to, &c.mode);
        }
    }
    for set in &plan.sets {
        let mut seen = std::collections::HashSet::new();
        for v in &set.values {
            let place = format!("{}: {}", set.id, v.to);
            if !ORIGINS.contains(&v.origin.as_str()) {
                tell(Fault::Word, &place, &v.origin);
            }
            let Some(at) = find::locate(prog, &v.to) else {
                tell(Fault::Missing, &place, &v.to);
                continue;
            };
            if !find::takes(prog, at, &v.value) {
                tell(Fault::Value, &place, &v.value);
            }
            if !seen.insert((at.area, at.bit, at.ty)) {
                tell(Fault::Twice, &place, &v.value);
            }
            if driven(at) {
                tell(Fault::Driven, &place, &v.value);
            }
        }
    }
    out
}
