//! The simulated CPU that the window works with: it runs in a thread of its own, scan
//! after scan, and stands still the moment it is asked to.

use super::build::build;
use super::exec::{Cpu, Event, Force, Saved, Way};
use super::find;
use super::ir::{Note, Probe, Program};
use super::plant::{Missing, Picture, Plan, Plant, Problem, ValueSet, When};
use super::types::Ty;
use super::value::{self, Ptr, V};
use crate::tia::mirror::Mirror;
use parking_lot::{Mutex, MutexGuard};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Nothing is loaded.
    Empty,
    Stop,
    Run,
    Pause,
    /// An error of the program has stopped it.
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Run,
    Pause,
    Stop,
    /// One scan, and then a pause.
    Step,
    /// Start values everywhere; `Warm` leaves what is retentive.
    Cold,
    Warm,
    Save,
    Restore,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub state: State,
    pub mirror: String,
    pub cpu: String,
    pub scans: u64,
    pub now_ms: i64,
    pub clock: String,
    pub cycle_ms: i64,
    /// 0 is as fast as it can.
    pub speed: f64,
    /// Seconds of the simulated CPU for one real second.
    pub pace: f64,
    pub scan_us: u64,
    pub scan_us_max: u64,
    pub events: Vec<Event>,
    pub forces: Vec<(String, String)>,
    pub saved: bool,
    pub notes: usize,
    pub blocks: usize,
    /// The set whose values can be taken back.
    pub set: Option<String>,
    /// What that set has written, and where each value came from; the set itself may have
    /// been changed since.
    pub written: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reading {
    pub value: String,
    pub r#type: String,
    pub forced: bool,
}

/// One way in which the block on the screen is called.
#[derive(Debug, Clone, Serialize)]
pub struct Called {
    pub caller: String,
    pub item: usize,
    pub network: u32,
    /// The instance as the program names it; empty for a function.
    pub instance: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Live {
    pub ways: Vec<Called>,
    pub chosen: usize,
    /// In the order of the probes; none has not been worked out.
    pub values: Vec<Option<String>>,
}

/// The state of the simulated CPU at one moment, taken apart from it.
pub struct Twin {
    pub program: Arc<Program>,
    pub clock: i64,
    pub zone: i64,
    pub cycle_ms: i64,
    pub saved: Saved,
    pub forces: BTreeMap<String, Force>,
    pub plant: Option<Plant>,
}

struct Machine {
    cpu: Cpu,
    mirror: String,
    state: State,
    speed: f64,
    saved: Option<(Saved, Option<Plant>)>,
    /// The machines around it, if somebody has described them.
    plant: Option<Plant>,
    times: VecDeque<u64>,
    longest: u64,
    /// When the pace was counted last, and what the clocks showed then.
    pace: (Instant, i64, f64),
    places: HashMap<String, Option<Ptr>>,
    /// Conditions that a visualization asks for, again and again.
    conditions: HashMap<String, Result<When, String>>,
    /// What stood in the variables before the last set was written.
    before: Option<Before>,
}

/// A value as it lies in the memory; only a text goes the way through its spelling.
enum Kept {
    Plain(super::types::Elem, V),
    Text(String),
}

struct Before {
    set: String,
    /// Name and origin.
    written: Vec<(String, String)>,
    values: Vec<(String, Ptr, Kept)>,
}

/// Why a variable of a set cannot be written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    pub to: String,
    /// `missing`, `value`, `forced` or `twice`.
    pub why: &'static str,
}

/// What a set has done; with a refusal nothing at all was written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub refused: Vec<Refusal>,
    /// Name, value before, value after.
    pub values: Vec<(String, String, String)>,
}

/// What a condition says now.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Said {
    pub value: String,
    pub holds: bool,
    /// What of it the program does not have.
    pub error: Option<String>,
    /// Why it is not fulfilled; only where that was asked for.
    pub missing: Vec<Missing>,
}

pub struct Simulator {
    machine: Mutex<Option<Machine>>,
    /// Counts up with every start; a thread of an older one ends itself.
    turn: AtomicU64,
}

impl Machine {
    fn new(cpu: Cpu, mirror: String) -> Self {
        Self {
            cpu,
            mirror,
            state: State::Stop,
            speed: 1.0,
            saved: None,
            plant: None,
            times: VecDeque::new(),
            longest: 0,
            pace: (Instant::now(), 0, 0.0),
            places: HashMap::new(),
            conditions: HashMap::new(),
            before: None,
        }
    }

    /// The CPU begins anew, and the machines stand where the plan puts them.
    fn fresh(&mut self, warm: bool) {
        self.before = None;
        self.cpu.fresh(warm);
        if let Some(old) = self.plant.take() {
            let mut plant = Plant::new(Plan::clone(&old.plan), &self.cpu.program);
            plant.begin(&mut self.cpu);
            self.plant = Some(plant);
        }
    }

    fn scan(&mut self) -> bool {
        let begin = Instant::now();
        let goes = self.cpu.scan();
        if let Some(plant) = self.plant.as_mut().filter(|_| goes) {
            plant.step(&mut self.cpu);
        }
        let us = begin.elapsed().as_micros() as u64;
        self.longest = self.longest.max(us);
        self.times.push_back(us);
        if self.times.len() > 50 {
            self.times.pop_front();
        }
        let spent = self.pace.0.elapsed().as_secs_f64();
        if spent > 1.0 {
            let done = (self.cpu.now - self.pace.1).max(0) as f64 / 1000.0;
            self.pace = (Instant::now(), self.cpu.now, done / spent);
        }
        if !goes {
            self.state = State::Fault;
        }
        goes
    }

    fn place(&mut self, name: &str) -> Option<Ptr> {
        if let Some(known) = self.places.get(name) {
            return *known;
        }
        if self.places.len() > 20_000 {
            self.places.clear();
        }
        let found = find::locate(&self.cpu.program, name);
        self.places.insert(name.into(), found);
        found
    }

    fn check_all(&mut self, values: &[(String, String)]) -> Result<(), String> {
        for (name, text) in values {
            let at = self
                .place(name)
                .ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))?;
            if !find::takes(&self.cpu.program, at, text) {
                return Err(format!("S7_BAD_VALUE: {name} := {text}"));
            }
        }
        Ok(())
    }

    /// A set is for a CPU that works, or that somebody has paused.
    fn runs(&self) -> Result<(), String> {
        match self.state {
            State::Run | State::Pause => Ok(()),
            _ => Err("S7_NOT_RUNNING: the CPU does not run".into()),
        }
    }

    fn held(&self, at: Ptr) -> bool {
        self.cpu.forces.values().any(|f| f.at == at)
    }

    fn kept(&self, at: Ptr) -> Option<Kept> {
        match self.cpu.program.types.info(at.ty).ty {
            Ty::El(elem) => Some(Kept::Plain(elem, self.cpu.read(at, elem)?)),
            _ => find::read(&self.cpu, at).map(Kept::Text),
        }
    }

    fn status(&self) -> Status {
        let average = self.times.iter().sum::<u64>() / (self.times.len() as u64).max(1);
        let local = value::moment(self.cpu.time() + self.cpu.zone);
        let elem = |f: &Force| value::show(&f.value, Some(f.elem));
        Status {
            state: self.state,
            mirror: self.mirror.clone(),
            cpu: self.cpu.program.cpu.clone(),
            scans: self.cpu.scans,
            now_ms: self.cpu.now,
            clock: local.format("%Y-%m-%d %H:%M:%S").to_string(),
            cycle_ms: self.cpu.cycle,
            speed: self.speed,
            pace: if self.state == State::Run {
                self.pace.2
            } else {
                0.0
            },
            scan_us: average,
            scan_us_max: self.longest,
            events: self.cpu.events.iter().rev().cloned().collect(),
            forces: self
                .cpu
                .forces
                .iter()
                .map(|(k, f)| (k.clone(), elem(f)))
                .collect(),
            saved: self.saved.is_some(),
            notes: self.cpu.program.notes.len(),
            blocks: self.cpu.program.codes.iter().filter(|c| !c.empty).count(),
            set: self.before.as_ref().map(|b| b.set.clone()),
            written: self
                .before
                .as_ref()
                .map(|b| b.written.clone())
                .unwrap_or_default(),
        }
    }
}

const MAX_CONDITIONS: usize = 20_000;
const NOT_LOADED: &str = "S7_NOT_LOADED: no program is loaded";

impl Simulator {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            machine: Mutex::new(None),
            turn: AtomicU64::new(0),
        })
    }

    pub fn load(&self, mirror: &Mirror, id: &str, cpu: usize) -> Result<Status, String> {
        let source = mirror
            .cpus
            .get(cpu)
            .ok_or("S7_NO_CPU: the import has no such CPU")?;
        let program = build(mirror, source);
        let now = chrono::Local::now();
        let clock = now.timestamp_nanos_opt().unwrap_or_default();
        let zone = i64::from(now.offset().local_minus_utc()) * value::NS;
        let machine = Machine::new(Cpu::new(Arc::new(program), clock, zone), id.into());
        let mut held = self.machine.lock();
        self.turn.fetch_add(1, Ordering::SeqCst);
        Ok(held.insert(machine).status())
    }

    /// A changed program takes the place of the old one: the machines around it, the cycle,
    /// the speed and the forces stay, and it runs on if it has run. The variables begin
    /// with their start values. Gives the forces whose variables are gone.
    pub fn reload(
        self: &Arc<Self>,
        mirror: &Mirror,
        id: &str,
        cpu: usize,
    ) -> Result<(Status, Vec<String>), String> {
        let old = self.with(|m| {
            let plan = m.plant.as_ref().map(|p| Plan::clone(&p.plan));
            Ok((m.status(), plan))
        })?;
        self.load(mirror, id, cpu)?;
        let (before, plan) = old;
        self.settings(before.cycle_ms, before.speed)?;
        if plan.is_some() {
            self.plant(plan)?;
        }
        let mut lost = Vec::new();
        for (name, value) in &before.forces {
            if self.force(name, Some(value)).is_err() {
                lost.push(name.clone());
            }
        }
        if before.state == State::Run {
            self.control(Action::Run)?;
        }
        Ok((self.status(), lost))
    }

    /// Everything that a run apart from this one needs. The two share nothing that changes.
    pub fn twin(&self) -> Result<Twin, String> {
        self.with(|m| {
            Ok(Twin {
                program: Arc::clone(&m.cpu.program),
                clock: m.cpu.clock,
                zone: m.cpu.zone,
                cycle_ms: m.cpu.cycle,
                saved: m.cpu.save(),
                forces: m.cpu.forces.clone(),
                plant: m.plant.clone(),
            })
        })
    }

    pub fn program(&self) -> Option<Arc<Program>> {
        let held = self.machine.lock();
        held.as_ref().map(|m| Arc::clone(&m.cpu.program))
    }

    /// The machines around the CPU: what they are, how they stand and what is wrong.
    pub fn machines(&self) -> Option<(Arc<Plan>, Picture, Vec<Problem>)> {
        let held = self.machine.lock();
        let m = held.as_ref()?;
        let p = m.plant.as_ref()?;
        Some((Arc::clone(&p.plan), p.picture(&m.cpu), p.problems.clone()))
    }

    /// The names under a name: a whole data block or structure, or the variable itself.
    pub fn names(&self, name: &str, limit: usize) -> Result<Vec<String>, String> {
        self.with(|m| {
            let mut out = Vec::new();
            if let Some(at) = m.place(name) {
                find::leaves(&m.cpu.program, name, at, limit, &mut out);
            }
            Ok(out)
        })
    }

    pub fn unload(&self) {
        self.turn.fetch_add(1, Ordering::SeqCst);
        *self.machine.lock() = None;
    }

    fn with<X>(&self, work: impl FnOnce(&mut Machine) -> Result<X, String>) -> Result<X, String> {
        work(self.machine.lock().as_mut().ok_or(NOT_LOADED)?)
    }

    pub fn status(&self) -> Status {
        match self.machine.lock().as_ref() {
            Some(m) => m.status(),
            None => Status {
                state: State::Empty,
                mirror: String::new(),
                cpu: String::new(),
                scans: 0,
                now_ms: 0,
                clock: String::new(),
                cycle_ms: 10,
                speed: 1.0,
                pace: 0.0,
                scan_us: 0,
                scan_us_max: 0,
                events: vec![],
                forces: vec![],
                saved: false,
                notes: 0,
                blocks: 0,
                set: None,
                written: Vec::new(),
            },
        }
    }

    /// The import that the program is from; empty without one.
    pub fn mirror(&self) -> String {
        let held = self.machine.lock();
        held.as_ref().map(|m| m.mirror.clone()).unwrap_or_default()
    }

    pub fn notes(&self) -> Vec<Note> {
        self.machine
            .lock()
            .as_ref()
            .map(|m| m.cpu.program.notes.clone())
            .unwrap_or_default()
    }

    pub fn control(self: &Arc<Self>, action: Action) -> Result<Status, String> {
        let mut begins = false;
        let status = self.with(|m| {
            match action {
                Action::Run => {
                    if m.state == State::Fault {
                        return Err("S7_FAULT: restart the CPU first".into());
                    }
                    begins = m.state != State::Run;
                    // From STOP a CPU starts with a warm restart.
                    if m.state == State::Stop && m.cpu.scans > 0 {
                        m.fresh(true);
                    }
                    m.pace = (Instant::now(), m.cpu.now, 0.0);
                    m.longest = 0;
                    m.state = State::Run;
                }
                Action::Pause if m.state == State::Run => m.state = State::Pause,
                Action::Pause => {}
                Action::Stop => {
                    m.state = State::Stop;
                    if let Some(q) = m.cpu.mem.get_mut(super::ir::OUTPUTS as usize) {
                        q.fill(0);
                    }
                }
                Action::Step => {
                    if m.state == State::Fault {
                        return Err("S7_FAULT: restart the CPU first".into());
                    }
                    m.state = State::Pause;
                    m.scan();
                }
                Action::Cold | Action::Warm => {
                    m.cpu.events.clear();
                    m.fresh(action == Action::Warm);
                    m.times.clear();
                    m.longest = 0;
                    m.pace = (Instant::now(), 0, 0.0);
                    if m.state == State::Fault {
                        m.state = State::Stop;
                    }
                }
                Action::Save => m.saved = Some((m.cpu.save(), m.plant.clone())),
                Action::Restore => {
                    let saved = m.saved.clone().ok_or("S7_NO_STATE: no state was saved")?;
                    m.cpu.restore(&saved.0);
                    m.plant = saved.1;
                    m.before = None;
                    m.pace = (Instant::now(), m.cpu.now, 0.0);
                    if m.state != State::Run {
                        m.state = State::Pause;
                    }
                }
            }
            Ok(m.status())
        })?;
        if begins {
            self.begin();
        }
        Ok(status)
    }

    pub fn settings(&self, cycle_ms: i64, speed: f64) -> Result<Status, String> {
        self.with(|m| {
            m.cpu.cycle = cycle_ms.clamp(1, 1000);
            m.speed = if speed.is_finite() {
                speed.clamp(0.0, 100.0)
            } else {
                1.0
            };
            Ok(m.status())
        })
    }

    fn begin(self: &Arc<Self>) {
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        let own = Arc::clone(self);
        let made = std::thread::Builder::new()
            .name("s7-cpu".into())
            .stack_size(16 << 20)
            .spawn(move || own.cycle(turn));
        if let Err(e) = made {
            tracing::error!(error = %e, "the simulated CPU did not start");
            if let Some(m) = self.machine.lock().as_mut() {
                m.state = State::Stop;
            }
        }
    }

    fn cycle(&self, turn: u64) {
        let mut next = Instant::now();
        while self.turn.load(Ordering::SeqCst) == turn {
            let wait = {
                let mut held = self.machine.lock();
                let Some(m) = held.as_mut().filter(|m| m.state == State::Run) else {
                    return;
                };
                if !m.scan() {
                    return;
                }
                let wait = match m.speed {
                    s if s > 0.0 => Duration::from_secs_f64(m.cpu.cycle as f64 / 1000.0 / s),
                    _ => Duration::ZERO,
                };
                // The window gets its turn, also when there is no pause.
                MutexGuard::unlock_fair(held);
                wait
            };
            next += wait;
            let now = Instant::now();
            match next.checked_duration_since(now) {
                Some(rest) => std::thread::sleep(rest),
                // Time that was lost for good is not caught up with.
                None if now - next > Duration::from_millis(250) => next = now,
                None => {}
            }
        }
    }

    /// Puts machines around the CPU, and says what of them the program does not have.
    pub fn plant(&self, plan: Option<Plan>) -> Result<Vec<Problem>, String> {
        self.with(|m| {
            match (&mut m.plant, plan) {
                // Only texts are new: nothing moves and no value goes back.
                (Some(plant), Some(plan)) if plant.plan.same_machines(&plan) => {
                    plant.describe(plan, &m.cpu.program);
                }
                (own, plan) => {
                    *own = plan.map(|plan| Plant::new(plan, &m.cpu.program));
                    if let Some(plant) = own {
                        plant.begin(&mut m.cpu);
                    }
                }
            }
            Ok(m.plant
                .as_ref()
                .map(|p| p.problems.clone())
                .unwrap_or_default())
        })
    }

    /// What these conditions say, all from the same scan; with `why` also what they wait for.
    pub fn ask(&self, conditions: &[String], why: bool) -> Result<Vec<Said>, String> {
        self.with(|m| {
            if m.conditions.len() > MAX_CONDITIONS {
                m.conditions.clear();
            }
            let one = |text: &String| {
                if !m.conditions.contains_key(text) {
                    let read = When::read(&m.cpu.program, text);
                    m.conditions.insert(text.clone(), read);
                }
                match m.conditions.get(text) {
                    Some(Ok(when)) => {
                        let mut missing = Vec::new();
                        if why {
                            when.why(&m.cpu, true, &mut missing);
                        }
                        Said {
                            value: when.shown(&m.cpu),
                            holds: when.holds(&m.cpu),
                            error: None,
                            missing,
                        }
                    }
                    Some(Err(e)) => Said {
                        error: Some(e.clone()),
                        ..Said::default()
                    },
                    None => Said::default(),
                }
            };
            Ok(conditions.iter().map(one).collect())
        })
    }

    pub fn picture(&self) -> Result<Option<Picture>, String> {
        self.with(|m| Ok(m.plant.as_ref().map(|p| p.picture(&m.cpu))))
    }

    /// Presses the buttons that start the plant.
    pub fn launch(&self) -> Result<(), String> {
        self.with(|m| match &mut m.plant {
            Some(plant) => {
                plant.launch(&m.cpu);
                Ok(())
            }
            None => Err("S7_NO_PLACE: there is no plant".into()),
        })
    }

    /// Moves a carrier by hand.
    pub fn carry(&self, carrier: usize, track: usize, at: f64) -> Result<(), String> {
        self.with(
            |m| match m.plant.as_mut().is_some_and(|p| p.put(carrier, track, at)) {
                true => Ok(()),
                false => Err("S7_NO_PLACE: there is no such place".into()),
            },
        )
    }

    /// Lets a drive fail, or takes the reason of its fault away.
    pub fn trip(&self, drive: usize, on: bool) -> Result<(), String> {
        self.with(
            |m| match m.plant.as_mut().is_some_and(|p| p.trip(drive, on)) {
                true => Ok(()),
                false => Err("S7_NO_PLACE: there is no such drive".into()),
            },
        )
    }

    pub fn read(&self, names: &[String]) -> Result<Vec<Option<Reading>>, String> {
        self.with(|m| {
            let read = |name: &String| {
                let at = m.place(name)?;
                Some(Reading {
                    value: find::read(&m.cpu, at)?,
                    r#type: m.cpu.program.types.info(at.ty).name.clone(),
                    forced: m.cpu.forces.contains_key(name),
                })
            };
            Ok(names.iter().map(read).collect())
        })
    }

    pub fn write(&self, name: &str, text: &str) -> Result<(), String> {
        self.with(|m| {
            let at = m
                .place(name)
                .ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))?;
            match find::write(&mut m.cpu, at, text) {
                true => Ok(()),
                false => Err(format!("S7_BAD_VALUE: {text}")),
            }
        })
    }

    /// Says what is wrong with the first of these values that a variable cannot have.
    pub fn check_all(&self, values: &[(String, String)]) -> Result<(), String> {
        self.with(|m| m.check_all(values))
    }

    /// All between the same two scans, or none.
    pub fn write_all(&self, values: &[(String, String)]) -> Result<(), String> {
        self.with(|m| {
            m.check_all(values)?;
            for (name, text) in values {
                let at = m.place(name);
                if !at.is_some_and(|at| find::write(&mut m.cpu, at, text)) {
                    return Err(format!("S7_BAD_VALUE: {name} := {text}"));
                }
            }
            Ok(())
        })
    }

    /// Writes the values of a set between two scans, all of them or none, and remembers what
    /// was there. The set has to be the one that the user sees, and approved by them.
    pub fn apply_set(&self, set: &ValueSet) -> Result<Applied, String> {
        self.with(|m| {
            m.runs()?;
            let known = m.plant.as_ref().map(|p| &p.plan.sets);
            let known = known.and_then(|all| all.iter().find(|s| s.id == set.id));
            match known {
                None => return Err(format!("S7_NO_SET: {}", set.id)),
                Some(known) if known != set => return Err(format!("S7_SET_CHANGED: {}", set.id)),
                Some(known) if known.proposed => {
                    return Err(format!("S7_SET_PROPOSED: {}", set.id))
                }
                Some(_) => {}
            }
            let mut out = Applied::default();
            let mut places: Vec<Ptr> = Vec::new();
            for v in &set.values {
                let at = m.place(&v.to);
                let why = match at {
                    None => "missing",
                    Some(at) if !find::takes(&m.cpu.program, at, &v.value) => "value",
                    Some(at) if m.held(at) => "forced",
                    Some(at) if places.contains(&at) => "twice",
                    Some(at) => {
                        places.push(at);
                        continue;
                    }
                };
                let to = v.to.clone();
                out.refused.push(Refusal { to, why });
            }
            if !out.refused.is_empty() {
                return Ok(out);
            }
            let mut before = Vec::new();
            for (v, at) in set.values.iter().zip(&places) {
                let kept = m.kept(*at);
                let kept = kept.ok_or_else(|| format!("S7_NO_VARIABLE: {}", v.to))?;
                before.push((v.to.clone(), *at, kept));
            }
            for (v, at) in set.values.iter().zip(places) {
                let old = find::read(&m.cpu, at).unwrap_or_default();
                find::write(&mut m.cpu, at, &v.value);
                let new = find::read(&m.cpu, at).unwrap_or_default();
                out.values.push((v.to.clone(), old, new));
            }
            // A second click changes nothing and must not make the first one final.
            if m.before.is_none() || out.values.iter().any(|(_, old, new)| old != new) {
                m.before = Some(Before {
                    set: set.id.clone(),
                    written: set
                        .values
                        .iter()
                        .map(|v| (v.to.clone(), v.origin.clone()))
                        .collect(),
                    values: before,
                });
            }
            Ok(out)
        })
    }

    /// Writes back what stood in the variables before the last set. What the program has done
    /// with the values in the meantime stays.
    pub fn take_set_back(&self) -> Result<(String, Applied), String> {
        self.with(|m| {
            m.runs()?;
            let before = m.before.take().ok_or("S7_NO_SET: nothing to take back")?;
            let mut out = Applied::default();
            for (to, at, _) in &before.values {
                if m.held(*at) {
                    let to = to.clone();
                    out.refused.push(Refusal { to, why: "forced" });
                }
            }
            if !out.refused.is_empty() {
                let set = before.set.clone();
                m.before = Some(before);
                return Ok((set, out));
            }
            for (to, at, kept) in before.values {
                let old = find::read(&m.cpu, at).unwrap_or_default();
                match kept {
                    Kept::Plain(elem, v) => drop(m.cpu.write(at, elem, &v)),
                    Kept::Text(text) => drop(find::write(&mut m.cpu, at, &text)),
                }
                let new = find::read(&m.cpu, at).unwrap_or_default();
                out.values.push((to, old, new));
            }
            Ok((before.set, out))
        })
    }

    /// Holds a variable at a value, or lets it go.
    pub fn force(&self, name: &str, text: Option<&str>) -> Result<Status, String> {
        self.with(|m| {
            let Some(text) = text else {
                m.cpu.forces.remove(name);
                return Ok(m.status());
            };
            let at = m
                .place(name)
                .ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))?;
            let Ty::El(elem) = m.cpu.program.types.info(at.ty).ty else {
                return Err(format!("S7_BAD_VALUE: {text}"));
            };
            let value = find::typed(text, elem).ok_or_else(|| format!("S7_BAD_VALUE: {text}"))?;
            m.cpu.write(at, elem, &value);
            m.cpu.forces.insert(name.into(), Force { at, elem, value });
            Ok(m.status())
        })
    }

    pub fn release_all(&self) -> Result<Status, String> {
        self.with(|m| {
            m.cpu.forces.clear();
            Ok(m.status())
        })
    }

    /// Where the values belong that [`Simulator::live`] gives.
    pub fn probes(&self, item: usize) -> Result<Vec<Probe>, String> {
        self.with(|m| {
            let code = m.cpu.program.codes.iter().find(|c| c.item == item);
            Ok(code
                .map(|c| c.probes.iter().map(|(_, p)| p.clone()).collect())
                .unwrap_or_default())
        })
    }

    /// Values of the block on the screen, for one of the ways in which it is called.
    pub fn live(&self, item: Option<usize>, way: usize) -> Result<Live, String> {
        self.with(|m| {
            let index =
                item.and_then(|item| m.cpu.program.codes.iter().position(|c| c.item == item));
            let Some(index) = index else {
                m.cpu.watch.code = None;
                m.cpu.watch.ways.clear();
                return Ok(Live::default());
            };
            if m.cpu.watch.code != Some(index as u32) {
                m.cpu.watch.code = Some(index as u32);
                m.cpu.watch.ways.clear();
                // While it stands still nothing would come.
                return Ok(Live::default());
            }
            let prog = Arc::clone(&m.cpu.program);
            let called = |w: &Way| called(&prog, w);
            let ways: Vec<Called> = m.cpu.watch.ways.keys().map(called).collect();
            let chosen = if way < ways.len() { way } else { 0 };
            let found = m.cpu.watch.ways.values().nth(chosen);
            let probes = prog
                .codes
                .get(index)
                .map(|c| c.probes.as_slice())
                .unwrap_or_default();
            // One that did not run lately has nothing to show.
            let fresh = found
                .filter(|seen| seen.scan + 2 + 1000 / m.cpu.cycle.max(1) as u64 * 5 >= m.cpu.scans);
            let values = probes
                .iter()
                .map(|(reg, p)| {
                    let seen = fresh?;
                    let v = match reg.checked_sub(super::ir::SHOWN) {
                        Some(n) => seen.shown.get(n as usize),
                        None => seen.regs.get(*reg as usize),
                    };
                    let v = v.filter(|v| **v != V::None)?;
                    Some(value::show(v, p.elem))
                })
                .collect();
            Ok(Live {
                ways,
                chosen,
                values,
            })
        })
    }
}

fn called(prog: &Program, way: &Way) -> Called {
    let caller = prog.codes.get(way.caller as usize);
    Called {
        caller: caller.map(|c| c.name.clone()).unwrap_or_default(),
        item: caller.map_or(0, |c| c.item),
        network: way.net,
        instance: if way.inst == Ptr::default() {
            String::new()
        } else {
            find::name_of(prog, way.inst)
        },
    }
}
