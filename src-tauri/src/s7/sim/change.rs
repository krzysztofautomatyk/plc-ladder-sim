//! A changed program for a CPU that runs: it is built and tried on a copy first, and takes
//! over the state between two scans. Without that the old program runs on, untouched.
//!
//! The trial is no proof. An error in a branch that nobody has been in comes later.

use super::*;
use crate::tia::mirror::MirrorCpu;

/// The trial: so much simulated time, but no more scans, and no more real time either.
const TRIAL_MS: i64 = 1000;
const TRIAL_SCANS: usize = 100;
const TRIAL_REAL: Duration = Duration::from_secs(3);

/// Notes after which a part of the program does not run, or runs otherwise than it reads.
const WRONG: [&str; 7] = [
    "code",
    "instruction",
    "structure",
    "text",
    "name",
    "type",
    "narrow",
];

/// Why a program is not taken.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reason {
    /// The kind of a note or, with `stops`, of an event; `force` is a forced variable that
    /// the program does not have any more.
    pub kind: String,
    pub text: String,
    pub block: String,
    pub item: usize,
    pub network: u32,
    /// The trial has ended with it.
    pub stops: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// With any of them nothing has changed.
    pub refused: Vec<Reason>,
    #[serde(flatten)]
    pub carried: Carried,
    /// Errors that the trial has met and that do not stop the CPU.
    pub events: Vec<Event>,
    /// Lines of the plant that have lost their variable.
    pub plant: Vec<String>,
    pub status: Status,
}

/// Notes that the running program does not have. One more of the same kind is a new one.
fn new_notes(old: &Program, new: &Program, source: &MirrorCpu) -> Vec<Reason> {
    let mut known: HashMap<(&str, &str, usize), usize> = HashMap::new();
    for n in &old.notes {
        *known.entry((&n.kind, &n.text, n.item)).or_default() += 1;
    }
    let mut out = Vec::new();
    for n in new.notes.iter().filter(|n| WRONG.contains(&&*n.kind)) {
        let left = known.entry((&n.kind, &n.text, n.item)).or_default();
        if *left > 0 {
            *left -= 1;
            continue;
        }
        let of = source.items.iter().find(|i| i.id == n.item);
        out.push(Reason {
            kind: n.kind.clone(),
            text: n.text.clone(),
            block: of.map(|i| i.name.clone()).unwrap_or_default(),
            item: n.item,
            network: n.network,
            stops: false,
        });
    }
    out
}

/// Errors that the program makes when it goes on from here, and whether it stops.
fn try_out(mut cpu: Cpu, mut plant: Option<Plant>) -> (Vec<Event>, bool) {
    cpu.events.clear();
    let begin = Instant::now();
    let scans = (TRIAL_MS / cpu.cycle.max(1)).clamp(2, TRIAL_SCANS as i64);
    for _ in 0..scans {
        if !cpu.scan() {
            return (cpu.events.into(), true);
        }
        if let Some(plant) = &mut plant {
            plant.step(&mut cpu);
        }
        if begin.elapsed() > TRIAL_REAL {
            break;
        }
    }
    (cpu.events.into(), false)
}

impl Machine {
    fn goes_on(&self, program: &Arc<Program>) -> (Cpu, Option<Plant>, Carried) {
        let (cpu, carried) = self.cpu.carried(Arc::clone(program));
        let plant = self.plant.as_ref().map(|p| p.carried(program));
        (cpu, plant, carried)
    }
}

fn plant_lost(old: Option<&Plant>, new: Option<&Plant>) -> Vec<String> {
    let (Some(old), Some(new)) = (old, new) else {
        return Vec::new();
    };
    let lost = new.problems.iter().filter(|p| !old.problems.contains(p));
    lost.map(|p| p.place.clone()).collect()
}

fn forced(names: &[String]) -> Vec<Reason> {
    let reason = |name: &String| Reason {
        kind: "force".into(),
        text: name.clone(),
        block: String::new(),
        item: 0,
        network: 0,
        stops: false,
    };
    names.iter().map(reason).collect()
}

impl Simulator {
    /// Lets a CPU in RUN or in a pause go on with a changed program, or says why not.
    pub fn change(&self, mirror: &Mirror, id: &str, cpu: usize) -> Result<Change, String> {
        let source = mirror
            .cpus
            .get(cpu)
            .ok_or("S7_NO_CPU: the import has no such CPU")?;
        let old = self.with(|m| {
            m.runs()?;
            Ok(Arc::clone(&m.cpu.program))
        })?;
        if old.cpu != source.name {
            return Err(format!("S7_OTHER_CPU: {}", old.cpu));
        }
        // The CPU runs on while all of this goes on.
        let program = Arc::new(build_after(mirror, source, old.modules.clone()));
        let mut out = Change {
            refused: new_notes(&old, &program, source),
            carried: Carried::default(),
            events: Vec::new(),
            plant: Vec::new(),
            status: self.status(),
        };
        if !out.refused.is_empty() {
            return Ok(out);
        }
        let (copy, plant, carried) = self.with(|m| Ok(m.goes_on(&program)))?;
        out.refused = forced(&carried.forces);
        if !out.refused.is_empty() {
            return Ok(out);
        }
        let (events, stops) = crate::s7::trial::aside(move || Ok(try_out(copy, plant)))?;
        if stops {
            let last = events.iter().rfind(|e| e.stopped);
            out.refused = last
                .map(|e| Reason {
                    kind: e.kind.clone(),
                    text: e.text.clone(),
                    block: e.block.clone(),
                    item: e.item,
                    network: e.network,
                    stops: true,
                })
                .into_iter()
                .collect();
            return Ok(out);
        }
        out.events = events;
        self.with(|m| {
            // Somebody else was faster: another program, STOP, or an error.
            if !Arc::ptr_eq(&m.cpu.program, &old) {
                return Err("S7_CHANGED: the program has changed meanwhile".into());
            }
            m.runs()?;
            // The state has gone on since the trial, so it is the one of now that counts.
            let (cpu, plant, carried) = m.goes_on(&program);
            if !carried.forces.is_empty() {
                out.refused = forced(&carried.forces);
                return Ok(());
            }
            out.plant = plant_lost(m.plant.as_ref(), plant.as_ref());
            out.carried = carried;
            (m.cpu, m.plant, m.mirror) = (cpu, plant, id.into());
            // All of these know places in the memory of the old program.
            m.saved = None;
            m.before = None;
            m.places.clear();
            m.conditions.clear();
            m.move_curves();
            out.status = m.status();
            Ok(())
        })?;
        Ok(out)
    }
}
