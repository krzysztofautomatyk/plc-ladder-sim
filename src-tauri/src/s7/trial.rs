//! A program tried out on a CPU of its own, in virtual time. The one that the window works
//! with is not touched.

use super::exec::{Cpu, Event, Force};
use super::find;
use super::ir::Program;
use super::plant::{Missing, Plan, Plant, When};
use super::sim::Twin;
use super::types::Ty;
use super::value::Ptr;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MAX_STEPS: usize = 100;
pub const MAX_VALUES: usize = 300;
pub const MAX_WATCH: usize = 100;
/// An hour of the simulated CPU, all steps together.
pub const MAX_RUN_MS: u64 = 3_600_000;
/// Shorter than a request may take.
const LIMIT: Duration = Duration::from_secs(60);
const MAX_CHANGES: usize = 300;
const MAX_EVENTS: usize = 50;
/// The first of January 2024, 08:00: a test gives the same result every time.
const CLOCK: i64 = 1_704_096_000_000_000_000;
/// As much as the CPU of the window has; blocks call each other deeply.
const STACK: usize = 16 << 20;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    /// Presses the start buttons of the plant at the beginning of the step.
    #[serde(default)]
    pub launch: bool,
    #[serde(default)]
    pub set: BTreeMap<String, Value>,
    /// Held against the program; null lets a variable go.
    #[serde(default)]
    pub force: BTreeMap<String, Value>,
    pub run_ms: u32,
    #[serde(default)]
    pub expect: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Missed {
    pub name: String,
    pub expected: String,
    pub actual: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    pub step: usize,
    pub at_ms: i64,
    pub passed: bool,
    pub failed: Vec<Missed>,
    pub watch: BTreeMap<String, String>,
    /// Conditions of the plant that are not fulfilled at the end of the step.
    pub not_ready: Vec<NotReady>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotReady {
    pub label: String,
    /// Its time after the start is over, so it should be there.
    pub due: bool,
    /// What of the condition the program does not have.
    pub error: Option<String>,
    pub missing: Vec<Missing>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub at_ms: i64,
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Outcome {
    /// What was expected of the values; it says nothing about the line.
    pub passed: bool,
    /// Whether every condition of the plant for the start is fulfilled at the end. None: the
    /// line was not started, nobody has said what makes it run, or it still has time.
    pub line_runs: Option<bool>,
    /// Why it ended early.
    pub error: Option<String>,
    pub steps: Vec<Done>,
    /// Watched bits, every time that they changed.
    pub changes: Vec<Change>,
    pub events: Vec<Event>,
}

/// Where the test begins.
pub enum From {
    /// The start values, with these machines around the CPU.
    Start(Arc<Program>, Option<Box<Plan>>, i64),
    /// As the CPU of the window stood at that moment.
    Present(Box<Twin>),
}

/// A value of a client as the text that a user would type.
pub fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::Bool(on) => Some(on.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

struct Trial {
    cpu: Cpu,
    plant: Option<Plant>,
    /// When the line was started in this test.
    launched: Option<i64>,
}

impl Trial {
    fn new(from: From) -> Self {
        match from {
            From::Start(program, plan, cycle) => {
                let mut cpu = Cpu::new(program, CLOCK, 0);
                cpu.cycle = cycle;
                let plant = plan.map(|plan| {
                    let mut plant = Plant::new(*plan, &cpu.program);
                    plant.begin(&mut cpu);
                    plant
                });
                Self {
                    cpu,
                    plant,
                    launched: None,
                }
            }
            From::Present(twin) => {
                let mut cpu = Cpu::new(twin.program, twin.clock, twin.zone);
                cpu.cycle = twin.cycle_ms;
                cpu.restore(&twin.saved);
                cpu.forces = twin.forces;
                Self {
                    cpu,
                    plant: twin.plant,
                    launched: None,
                }
            }
        }
    }

    fn place(&self, name: &str) -> Result<Ptr, String> {
        find::locate(&self.cpu.program, name).ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))
    }

    fn prepare(&mut self, step: &Step) -> Result<(), String> {
        for (name, value) in &step.set {
            let at = self.place(name)?;
            let text = text_of(value).ok_or_else(|| format!("S7_BAD_VALUE: {name}"))?;
            if !find::write(&mut self.cpu, at, &text) {
                return Err(format!("S7_BAD_VALUE: {name} := {text}"));
            }
        }
        for (name, value) in &step.force {
            if value.is_null() {
                self.cpu.forces.remove(name);
                continue;
            }
            let at = self.place(name)?;
            let bad = || format!("S7_BAD_VALUE: {name}");
            let Ty::El(elem) = self.cpu.program.types.info(at.ty).ty else {
                return Err(bad());
            };
            let text = text_of(value).ok_or_else(bad)?;
            let value = find::typed(&text, elem).ok_or_else(bad)?;
            self.cpu.write(at, elem, &value);
            self.cpu
                .forces
                .insert(name.clone(), Force { at, elem, value });
        }
        Ok(())
    }

    fn not_ready(&self) -> Vec<NotReady> {
        let all = self.plant.iter().flat_map(|p| &p.plan.ready);
        let one = |r: &super::plant::Ready| {
            let since = self.launched.map(|at| self.cpu.now - at);
            let mut out = NotReady {
                label: r.label.clone(),
                due: r.within_ms <= 0 || since.is_some_and(|t| t >= r.within_ms),
                error: None,
                missing: Vec::new(),
            };
            match When::read(&self.cpu.program, &r.when) {
                Ok(when) if when.holds(&self.cpu) => return None,
                Ok(when) => when.why(&self.cpu, true, &mut out.missing),
                Err(e) => out.error = Some(e),
            }
            Some(out)
        };
        all.filter_map(one).collect()
    }

    fn line_runs(&self) -> Option<bool> {
        self.launched?;
        self.plant.as_ref().filter(|p| !p.plan.ready.is_empty())?;
        let open = self.not_ready();
        if open.iter().any(|r| r.due || r.error.is_some()) {
            return Some(false);
        }
        open.is_empty().then_some(true)
    }

    fn scan(&mut self) -> bool {
        let goes = self.cpu.scan();
        if let Some(plant) = self.plant.as_mut().filter(|_| goes) {
            plant.step(&mut self.cpu);
        }
        goes
    }

    fn show(&self, at: Ptr) -> String {
        find::read(&self.cpu, at).unwrap_or_default()
    }
}

fn work(from: From, steps: &[Step], watch: &[String]) -> Result<Outcome, String> {
    let begun = Instant::now();
    let mut trial = Trial::new(from);
    let old = trial.cpu.now;
    trial.cpu.events.clear();
    let mut places = Vec::new();
    for name in watch {
        places.push((name, trial.place(name)?));
    }
    // A mistake is told before anything runs.
    for name in steps
        .iter()
        .flat_map(|s| s.set.keys().chain(s.force.keys()).chain(s.expect.keys()))
    {
        trial.place(name)?;
    }
    let program = Arc::clone(&trial.cpu.program);
    let bit = |at: &Ptr| matches!(program.types.info(at.ty).ty, Ty::El(e) if e.bits() == 1);
    let mut bits: Vec<(&String, Ptr, String)> = places
        .iter()
        .filter(|(_, at)| bit(at))
        .map(|(name, at)| (*name, *at, trial.show(*at)))
        .collect();
    let mut out = Outcome {
        passed: true,
        ..Outcome::default()
    };
    let cycle = trial.cpu.cycle.max(1) as u64;
    'steps: for (i, step) in steps.iter().enumerate() {
        if step.launch {
            let Trial { cpu, plant, .. } = &mut trial;
            let plant = plant.as_mut();
            plant
                .ok_or(format!("steps[{i}]: S7_NO_PLACE: there is no plant"))?
                .launch(cpu);
            trial.launched = Some(trial.cpu.now);
        }
        trial
            .prepare(step)
            .map_err(|e| format!("steps[{i}]: {e}"))?;
        for _ in 0..u64::from(step.run_ms).div_ceil(cycle).max(1) {
            if begun.elapsed() > LIMIT {
                out.error = Some(format!(
                    "TEST_TIME: the test took longer than {} s; {} ms of the CPU are done",
                    LIMIT.as_secs(),
                    trial.cpu.now - old
                ));
                break 'steps;
            }
            let goes = trial.scan();
            for (name, at, last) in &mut bits {
                let value = trial.show(*at);
                if value != *last && out.changes.len() < MAX_CHANGES {
                    out.changes.push(Change {
                        at_ms: trial.cpu.now - old,
                        name: (*name).clone(),
                        value: value.clone(),
                    });
                }
                *last = value;
            }
            if !goes {
                out.error = Some(format!("CPU_STOPPED: an error stopped the CPU in step {i}"));
                break 'steps;
            }
        }
        let mut failed = Vec::new();
        for (name, wanted) in &step.expect {
            let at = trial.place(name)?;
            let bad = || format!("steps[{i}]: S7_BAD_VALUE: {name}");
            let expected = text_of(wanted).ok_or_else(bad)?;
            if !find::agrees(&trial.cpu, at, &expected).ok_or_else(bad)? {
                failed.push(Missed {
                    name: name.clone(),
                    expected,
                    actual: trial.show(at),
                });
            }
        }
        out.passed &= failed.is_empty();
        let seen = |(name, at): &(&String, Ptr)| ((*name).clone(), trial.show(*at));
        out.steps.push(Done {
            step: i,
            at_ms: trial.cpu.now - old,
            passed: failed.is_empty(),
            failed,
            watch: places.iter().map(seen).collect(),
            not_ready: trial.not_ready(),
        });
    }
    out.passed &= out.error.is_none();
    out.line_runs = match out.error {
        Some(_) => trial.launched.map(|_| false),
        None => trial.line_runs(),
    };
    out.events = trial.cpu.events.iter().take(MAX_EVENTS).cloned().collect();
    Ok(out)
}

/// Runs the steps one after the other. It takes as long as the computation, `LIMIT` at most.
pub fn run(from: From, steps: Vec<Step>, watch: Vec<String>) -> Result<Outcome, String> {
    if steps.is_empty() || steps.len() > MAX_STEPS {
        return Err(format!("BAD_TEST: 1 to {MAX_STEPS} steps"));
    }
    let many = |s: &Step| {
        [&s.set, &s.force, &s.expect]
            .iter()
            .any(|m| m.len() > MAX_VALUES)
    };
    if watch.len() > MAX_WATCH || steps.iter().any(many) {
        let text = format!("at most {MAX_WATCH} watched names and {MAX_VALUES} values in a step");
        return Err(format!("BAD_TEST: {text}"));
    }
    if steps.iter().map(|s| u64::from(s.run_ms)).sum::<u64>() > MAX_RUN_MS {
        return Err(format!("BAD_TEST: at most {MAX_RUN_MS} ms in all"));
    }
    aside(move || work(from, &steps, &watch))
}

/// Runs a copy of the CPU in a thread of its own, whose stack is big enough for every program.
pub(super) fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let made = std::thread::Builder::new()
        .name("s7-test".into())
        .stack_size(STACK)
        .spawn(work);
    let ended = made.map_err(|e| format!("INTERNAL: {e}"))?.join();
    ended.map_err(|_| "INTERNAL: the test broke off".to_string())?
}
