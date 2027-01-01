//! The simulated CPU that the window works with: it runs in a thread of its own, scan
//! after scan, and stands still the moment it is asked to.

mod change;
mod chart;
mod machine;
mod recorder;
mod values;

use super::build::{build, build_after};
use super::exec::{Carried, Cpu, Event, Force, Saved, Way};
use super::find;
use super::ir::{Note, Probe, Program};
use super::plant::{Missing, Picture, Plan, Plant, Problem, ValueSet, When};
use super::types::Ty;
use super::value::{self, Ptr, V};
use crate::tia::mirror::Mirror;
pub use change::Change;
pub use chart::Point;
use parking_lot::{Mutex, MutexGuard};
pub use recorder::{Order, Recording};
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

/// Below this a cycle would last minutes; 0 is no pause at all.
const SLOWEST: f64 = 0.01;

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
    curves: Vec<chart::Curve>,
    recorder: Option<recorder::Recorder>,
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

/// Of a thread that runs scans.
const STACK: usize = 16 << 20;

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
        let now = jiff::ZonedDateTime::now();
        let clock = i64::try_from(now.timestamp().as_nanosecond()).unwrap_or_default();
        let zone = i64::from(now.offset().seconds()) * value::NS;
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
        if action != Action::Step {
            return self.act(action);
        }
        // A scan of deep calls needs the stack that the running CPU has.
        let own = Arc::clone(self);
        std::thread::Builder::new()
            .name("s7-step".into())
            .stack_size(STACK)
            .spawn(move || own.act(action))
            .map_err(|e| format!("INTERNAL: {e}"))?
            .join()
            .map_err(|_| "INTERNAL: the scan broke off".to_string())?
    }

    fn act(self: &Arc<Self>, action: Action) -> Result<Status, String> {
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
                    m.clear_curves();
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
            m.speed = match speed {
                s if !s.is_finite() => 1.0,
                s if s <= 0.0 => 0.0,
                s => s.clamp(SLOWEST, 100.0),
            };
            Ok(m.status())
        })
    }

    fn begin(self: &Arc<Self>) {
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        let own = Arc::clone(self);
        let made = std::thread::Builder::new()
            .name("s7-cpu".into())
            .stack_size(STACK)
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
                    s if s > 0.0 => {
                        // A number without a duration would end the application here.
                        Duration::try_from_secs_f64(m.cpu.cycle as f64 / 1000.0 / s)
                            .unwrap_or_default()
                    }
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
