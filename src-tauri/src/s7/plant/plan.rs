//! The description of a plant and its limits.

use super::*;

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
    pub drives: Vec<crate::s7::drive::Plan>,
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

/// Lines of a plan that are read, but that do not do what they say.
pub(super) fn doubts(plan: &Plan, prog: &Program, own: &[Goal]) -> Vec<Problem> {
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
