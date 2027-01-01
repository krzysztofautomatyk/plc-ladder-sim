//! A recording of single scans around a moment: what the trace of TIA Portal does for a real
//! CPU. Every scan is caught, so also what comes and goes between two readings of the window.

use super::*;

/// Variables of one recording.
const MOST_NAMES: usize = 16;
/// Samples of one recording, with those before the trigger.
const MOST_SAMPLES: usize = 10_000;

/// The moment that the recording is about: a value goes over a limit, or under it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trigger {
    pub name: String,
    pub rising: bool,
    /// A Bool is 0 or 1.
    pub level: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Order {
    pub names: Vec<String>,
    /// Without one the recording begins at once.
    pub trigger: Option<Trigger>,
    /// Every how many scans a sample is taken.
    pub every: u32,
    pub before: usize,
    pub after: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Waiting,
    Recording,
    Done,
    /// The program was exchanged or began anew before the end.
    Broken,
}

/// Time of the CPU, and a value for each name; none is no number.
pub type Sample = (i64, Vec<Option<f64>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub phase: Phase,
    pub names: Vec<String>,
    /// How many samples there are so far.
    pub taken: usize,
    pub trigger_ms: Option<i64>,
    /// Only when nothing more is added.
    pub samples: Vec<Sample>,
}

type Spot = (Ptr, super::super::types::Elem);

pub(super) struct Recorder {
    order: Order,
    spots: Vec<Spot>,
    trigger: Option<Spot>,
    phase: Phase,
    /// The value of the trigger one scan ago.
    last: Option<f64>,
    skipped: u32,
    since: usize,
    trigger_ms: Option<i64>,
    samples: VecDeque<Sample>,
}

fn number(cpu: &Cpu, (at, elem): Spot) -> Option<f64> {
    match cpu.read(at, elem)? {
        V::B(b) => Some(f64::from(u8::from(b))),
        V::I(i) => Some(i as f64),
        V::F(f) if f.is_finite() => Some(f),
        _ => None,
    }
}

fn spot(program: &Program, name: &str) -> Result<Spot, String> {
    let at = find::locate(program, name).ok_or_else(|| format!("S7_NO_VARIABLE: {name}"))?;
    match program.types.info(at.ty).ty {
        Ty::El(elem) => Ok((at, elem)),
        _ => Err(format!("S7_NO_NUMBER: {name}")),
    }
}

impl Recorder {
    fn new(order: Order, program: &Program) -> Result<Self, String> {
        let samples = order.before.saturating_add(order.after);
        if order.names.is_empty() || order.names.len() > MOST_NAMES {
            return Err(format!("S7_TOO_MANY: 1 to {MOST_NAMES} variables"));
        }
        if order.after == 0 || samples > MOST_SAMPLES || order.every == 0 {
            return Err(format!("S7_TOO_MANY: 1 to {MOST_SAMPLES} samples"));
        }
        let spots = order.names.iter().map(|n| spot(program, n));
        let trigger = order.trigger.as_ref().map(|t| spot(program, &t.name));
        Ok(Self {
            spots: spots.collect::<Result<_, _>>()?,
            trigger: trigger.transpose()?,
            phase: Phase::Waiting,
            last: None,
            skipped: 0,
            since: 0,
            trigger_ms: None,
            samples: VecDeque::new(),
            order,
        })
    }

    fn open(&self) -> bool {
        matches!(self.phase, Phase::Waiting | Phase::Recording)
    }

    /// Whether the moment has come. It is looked for in every scan, also between samples.
    fn fires(&mut self, cpu: &Cpu) -> bool {
        let (Some(spot), Some(what)) = (self.trigger, self.order.trigger.as_ref()) else {
            return true;
        };
        let now = number(cpu, spot);
        let old = std::mem::replace(&mut self.last, now);
        let (Some(now), Some(old)) = (now, old) else {
            return false;
        };
        if what.rising {
            old < what.level && now >= what.level
        } else {
            old >= what.level && now < what.level
        }
    }

    pub(super) fn take(&mut self, cpu: &Cpu) {
        if !self.open() {
            return;
        }
        let fires = self.phase == Phase::Waiting && self.fires(cpu);
        if fires {
            self.phase = Phase::Recording;
            self.trigger_ms = Some(cpu.now);
        }
        self.skipped += 1;
        // The scan of the trigger itself is always there.
        if !fires && self.skipped < self.order.every {
            return;
        }
        self.skipped = 0;
        let values = self.spots.iter().map(|s| number(cpu, *s)).collect();
        self.samples.push_back((cpu.now, values));
        if self.phase == Phase::Waiting {
            while self.samples.len() > self.order.before {
                self.samples.pop_front();
            }
            return;
        }
        self.since += 1;
        if self.since >= self.order.after {
            self.phase = Phase::Done;
        }
    }

    fn end(&mut self) {
        if self.open() {
            self.phase = Phase::Broken;
        }
    }

    /// The variables lie at other places in a changed program.
    fn follow(&mut self, program: &Program) {
        if !self.open() {
            return;
        }
        let names = self.order.names.iter();
        let spots: Result<Vec<_>, _> = names.map(|n| spot(program, n)).collect();
        let trigger = self.order.trigger.as_ref().map(|t| spot(program, &t.name));
        match (spots, trigger.transpose()) {
            (Ok(spots), Ok(trigger)) => (self.spots, self.trigger) = (spots, trigger),
            _ => self.end(),
        }
    }

    fn reading(&self) -> Recording {
        Recording {
            phase: self.phase,
            names: self.order.names.clone(),
            taken: self.samples.len(),
            trigger_ms: self.trigger_ms,
            samples: if self.open() {
                Vec::new()
            } else {
                self.samples.iter().cloned().collect()
            },
        }
    }
}

impl Machine {
    /// The time has jumped, or the variables begin with their start values.
    pub(super) fn break_recording(&mut self) {
        if let Some(recorder) = &mut self.recorder {
            recorder.end();
        }
    }

    pub(super) fn move_recording(&mut self) {
        if let Some(recorder) = &mut self.recorder {
            recorder.follow(&self.cpu.program);
        }
    }
}

impl Simulator {
    /// Begins a recording, or ends the one that goes on.
    pub fn record(&self, order: Option<Order>) -> Result<Option<Recording>, String> {
        self.with(|m| {
            match order {
                Some(order) => m.recorder = Some(Recorder::new(order, &m.cpu.program)?),
                None => m.break_recording(),
            }
            Ok(m.recorder.as_ref().map(Recorder::reading))
        })
    }

    /// The recording as it stands; none was asked for since the program was loaded.
    pub fn recording(&self) -> Result<Option<Recording>, String> {
        self.with(|m| Ok(m.recorder.as_ref().map(Recorder::reading)))
    }
}
