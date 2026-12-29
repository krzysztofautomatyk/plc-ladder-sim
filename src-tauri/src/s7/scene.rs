//! What belongs to the simulation of a project besides its program: the machines around the
//! CPU (`plant`) and the drawing of them (`hmi`). Both are JSON in the metadata of the project.
//!
//! An AI client changes them entry by entry and against a revision that it has read, so that
//! nothing of the user gets lost and a big plant does not have to be sent again.

use super::ir::Program;
use super::plant::{Fault, Goal, Plan, Problem, When};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const MAX_PLANT: usize = 256 * 1024;
pub const MAX_HMI: usize = 512 * 1024;
pub const MAX_SCREENS: usize = 20;
pub const MAX_ITEMS: usize = 500;
pub const MAX_SYMBOLS: usize = 200;
pub const MAX_SVG: usize = 64 * 1024;
const MAX_ELEMENTS: usize = 1_000;
const MAX_RULES: usize = 40;
const MAX_ENTRIES: usize = 5_000;
/// Marks in one group, and on one screen.
pub const MAX_SIGNALS: usize = 64;
pub const MAX_MARKS: usize = 2_000;
pub const MAX_CONDITION: usize = 8_000;
/// Conditions about the drive that an item shows; the window knows the answers.
pub const OF_DRIVE: [&str; 4] = ["@run", "@ready", "@fault", "@dead"];
pub const SPEED: &str = "@speed";

// ---------------------------------------------------------------------------
// The drawing
// ---------------------------------------------------------------------------

/// While `when` holds, a layer of a symbol or the whole item looks different.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Rule {
    pub layer: String,
    pub when: String,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub text: Option<String>,
    pub opacity: Option<f64>,
    pub hide: Option<bool>,
    pub blink: Option<bool>,
    pub turn: Option<f64>,
    pub dx: Option<f64>,
    pub dy: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Symbol {
    pub id: String,
    pub name: String,
    pub w: f64,
    pub h: f64,
    pub svg: String,
    pub params: Vec<String>,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Do {
    Hold,
    Toggle,
    Set,
    Screen,
    Launch,
    /// Writes the values of a set of the plant.
    Apply,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Act {
    pub r#do: Do,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Symbol,
    Text,
    Value,
    Track,
    Signals,
}

/// A signal of the plant in a group on the drawing.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mark {
    pub to: String,
    /// The other channel of the same device.
    pub second: String,
    pub label: String,
    /// The user has looked at it and says that it is about safety: when, and its address then.
    pub confirmed: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub turn: Option<f64>,
    pub rules: Vec<Rule>,
    pub action: Option<Act>,
    pub r#use: String,
    pub with: HashMap<String, String>,
    pub drive: String,
    pub label: String,
    pub text: String,
    pub size: Option<f64>,
    pub color: String,
    pub align: String,
    pub value: String,
    pub unit: String,
    pub decimals: Option<u8>,
    pub track: String,
    pub points: Vec<(f64, f64)>,
    pub width: Option<f64>,
    pub carrier: String,
    pub signals: Vec<Mark>,
    pub columns: Option<u32>,
    /// The application or a client has put it there, and the user has not approved it yet.
    pub proposed: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub back: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hmi {
    pub format: u32,
    pub name: String,
    pub symbols: Vec<Symbol>,
    pub screens: Vec<Screen>,
}

/// The symbols that every project has; the window draws the same ones.
pub static LIBRARY: LazyLock<Vec<Symbol>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/features/hmi/library.json")).unwrap_or_default()
});

#[derive(Default, Deserialize)]
struct Allowed {
    elements: Vec<String>,
    attributes: Vec<String>,
    ignored: Vec<String>,
}

static ALLOWED: LazyLock<Allowed> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/features/hmi/svgAllowed.json"))
        .unwrap_or_default()
});

/// The ids of the layers of a drawing, or why it is refused. The window leaves out by itself
/// what is not allowed; here a client is told, instead of wondering what is missing.
fn layers(svg: &str) -> Result<HashSet<String>, String> {
    use quick_xml::events::Event;
    if svg.len() > MAX_SVG {
        return Err(format!("the SVG is longer than {MAX_SVG} bytes"));
    }
    let mut reader = quick_xml::Reader::from_str(svg);
    let (mut ids, mut count) = (HashSet::new(), 0usize);
    loop {
        match reader.read_event().map_err(|e| format!("no XML: {e}"))? {
            Event::Start(e) | Event::Empty(e) => {
                count += 1;
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if count == 1 && name != "svg" {
                    return Err("the SVG has to begin with <svg>".into());
                }
                if !ALLOWED.elements.contains(&name) {
                    return Err(format!("<{name}> is not allowed"));
                }
                for a in e.attributes() {
                    let a = a.map_err(|e| format!("no XML: {e}"))?;
                    let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
                    let text = String::from_utf8_lossy(&a.value).into_owned();
                    let known = |list: &[String]| list.contains(&key);
                    if key.starts_with("xmlns:") || known(&ALLOWED.ignored) {
                        continue;
                    }
                    if !known(&ALLOWED.attributes) {
                        return Err(format!("the attribute {key} is not allowed"));
                    }
                    let link = text.to_lowercase();
                    if link.contains("url(") && !link.trim().starts_with("url(#") {
                        return Err(format!("{key}: only url(#id) is allowed"));
                    }
                    if key == "id" {
                        ids.insert(text);
                    }
                }
            }
            Event::DocType(_) => return Err("a DTD is not allowed".into()),
            Event::Eof => break,
            _ => {}
        }
    }
    match count {
        0 => Err("the SVG is empty".into()),
        n if n > MAX_ELEMENTS => Err(format!("more than {MAX_ELEMENTS} elements")),
        _ => Ok(ids),
    }
}

fn once<'a>(what: &str, ids: impl Iterator<Item = &'a String>) -> Result<(), String> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.trim().is_empty() {
            return Err(format!("{what}: an id is missing"));
        }
        if !seen.insert(id) {
            return Err(format!("{what}: the id {id} is there twice"));
        }
    }
    Ok(())
}

impl Hmi {
    pub fn read(value: &Value) -> Result<Self, String> {
        let hmi = Self::deserialize(value).map_err(|e| e.to_string())?;
        hmi.limits()?;
        Ok(hmi)
    }

    fn limits(&self) -> Result<(), String> {
        if self.screens.len() > MAX_SCREENS || self.symbols.len() > MAX_SYMBOLS {
            return Err(format!(
                "at most {MAX_SCREENS} screens and {MAX_SYMBOLS} symbols"
            ));
        }
        once("hmi.screens", self.screens.iter().map(|s| &s.id))?;
        once("hmi.symbols", self.symbols.iter().map(|s| &s.id))?;
        for s in &self.symbols {
            layers(&s.svg).map_err(|e| format!("symbol {}: {e}", s.id))?;
            if !(s.w > 0.0 && s.h > 0.0) || s.rules.len() > MAX_RULES {
                return Err(format!(
                    "symbol {}: w and h, and at most {MAX_RULES} rules",
                    s.id
                ));
            }
        }
        for s in &self.screens {
            if !((100.0..=10_000.0).contains(&s.width) && (100.0..=10_000.0).contains(&s.height)) {
                return Err(format!(
                    "screen {}: width and height are 100 to 10000",
                    s.id
                ));
            }
            if s.items.len() > MAX_ITEMS {
                return Err(format!("screen {}: at most {MAX_ITEMS} items", s.id));
            }
            once(&format!("screen {}", s.id), s.items.iter().map(|i| &i.id))?;
            if s.items.iter().map(|i| i.signals.len()).sum::<usize>() > MAX_MARKS {
                return Err(format!("screen {}: at most {MAX_MARKS} signals", s.id));
            }
            for i in &s.items {
                if i.signals.len() > MAX_SIGNALS {
                    return Err(format!("item {}: at most {MAX_SIGNALS} signals", i.id));
                }
                if i.rules.len() > MAX_RULES || i.points.len() > 200 {
                    return Err(format!(
                        "item {}: at most {MAX_RULES} rules, 200 points",
                        i.id
                    ));
                }
            }
        }
        Ok(())
    }
}

/// A condition of a symbol with what an item puts into its places; `None`: one stays empty.
fn filled(when: &str, with: &HashMap<String, String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = when;
    while let Some(at) = rest.find('{') {
        let end = at + rest.get(at..)?.find('}')?;
        let value = with.get(rest.get(at + 1..end)?)?;
        if value.trim().is_empty() {
            return None;
        }
        out.push_str(rest.get(..at)?);
        out.push_str(&format!("({value})"));
        rest = rest.get(end + 1..)?;
    }
    out.push_str(rest);
    Some(out)
}

struct Look<'a> {
    prog: &'a Program,
    out: Vec<Problem>,
    /// Conditions that were in order already.
    good: HashSet<String>,
}

impl Look<'_> {
    fn tell(&mut self, kind: Fault, place: &str, text: &str) {
        self.out.push(Problem {
            kind,
            place: place.into(),
            text: text.into(),
        });
    }

    fn condition(&mut self, place: &str, text: &str, of_drive: bool) {
        let text = text.trim();
        if of_drive && (OF_DRIVE.contains(&text) || text == SPEED) || self.good.contains(text) {
            return;
        }
        match When::read(self.prog, text) {
            Ok(_) => {
                self.good.insert(text.into());
            }
            Err(e) => self.tell(Fault::Missing, place, &e),
        }
    }
}

/// What of a drawing the program, the machines or the drawing itself do not have.
pub fn check(hmi: &Hmi, plan: &Plan, prog: &Program) -> Vec<Problem> {
    let mut look = Look {
        prog,
        out: vec![],
        good: HashSet::new(),
    };
    let own: Vec<(&Symbol, HashSet<String>)> = hmi
        .symbols
        .iter()
        .chain(LIBRARY.iter())
        .map(|s| (s, layers(&s.svg).unwrap_or_default()))
        .collect();
    let driven: HashSet<&str> = plan.links.iter().map(|l| l.to.as_str()).collect();
    for s in &hmi.symbols {
        let layers = own.iter().find(|(o, _)| o.id == s.id).map(|(_, l)| l);
        for r in &s.rules {
            if !r.layer.is_empty() && !layers.is_some_and(|l| l.contains(&r.layer)) {
                look.tell(Fault::Missing, &s.id, &format!("layer {}", r.layer));
            }
        }
    }
    for screen in &hmi.screens {
        for i in &screen.items {
            let place = format!("{}/{}", screen.id, i.id);
            let named = own.iter().find(|(s, _)| s.id == i.r#use);
            match i.kind {
                Kind::Symbol => {
                    match named {
                        Some((s, _)) => {
                            for r in &s.rules {
                                if let Some(when) = filled(&r.when, &i.with) {
                                    let own = !i.drive.is_empty() || when.trim().starts_with('@');
                                    look.condition(&place, &when, own);
                                }
                            }
                            for name in i.with.keys().filter(|n| !s.params.contains(n)) {
                                look.tell(Fault::Word, &place, &format!("with {name}"));
                            }
                        }
                        None => look.tell(Fault::Missing, &place, &format!("symbol {}", i.r#use)),
                    }
                    if !i.drive.is_empty() && !plan.drives.iter().any(|d| d.name == i.drive) {
                        look.tell(Fault::Missing, &place, &format!("drive {}", i.drive));
                    }
                }
                Kind::Value => look.condition(&place, &i.value, !i.drive.is_empty()),
                Kind::Track => {
                    if !plan.tracks.iter().any(|t| t.name == i.track) {
                        look.tell(Fault::Missing, &place, &format!("track {}", i.track));
                    }
                    if i.points.len() < 2 {
                        look.tell(Fault::Value, &place, "points");
                    }
                }
                Kind::Signals => {
                    for name in i.signals.iter().flat_map(|m| [&m.to, &m.second]) {
                        if !name.is_empty() {
                            look.condition(&place, name, false);
                        }
                    }
                }
                Kind::Text => {}
            }
            for r in &i.rules {
                look.condition(&place, &r.when, !i.drive.is_empty());
                let known = r.layer.is_empty() || named.is_some_and(|(_, l)| l.contains(&r.layer));
                if !known {
                    look.tell(Fault::Missing, &place, &format!("layer {}", r.layer));
                }
            }
            if let Some(a) = &i.action {
                match a.r#do {
                    Do::Launch => {}
                    Do::Apply => {
                        if !plan.sets.iter().any(|s| s.id == a.to) {
                            look.tell(Fault::Missing, &place, &format!("set {}", a.to));
                        }
                    }
                    Do::Screen => {
                        if !hmi.screens.iter().any(|s| s.id == a.to) {
                            look.tell(Fault::Missing, &place, &format!("screen {}", a.to));
                        }
                    }
                    Do::Hold | Do::Toggle | Do::Set => {
                        let goal = Goal::read(prog, &a.to);
                        let fits = goal.as_ref().is_ok_and(|g| g.takes(&a.value));
                        if let Err(e) = &goal {
                            look.tell(Fault::Missing, &place, e);
                        } else if !fits && (a.r#do == Do::Set || !a.value.is_empty()) {
                            look.tell(Fault::Value, &place, &a.value);
                        } else if driven.contains(a.to.as_str()) {
                            look.tell(Fault::Driven, &place, &a.to);
                        }
                    }
                }
            }
        }
    }
    look.out
}

// ---------------------------------------------------------------------------
// Both together, as they are saved
// ---------------------------------------------------------------------------

/// The texts in the metadata of the project; empty where there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Texts {
    pub plant: String,
    pub hmi: String,
}

impl Texts {
    /// Says whether two states are the same.
    pub fn revision(&self) -> String {
        let mut sum = Sha256::new();
        sum.update(self.plant.as_bytes());
        sum.update([0]);
        sum.update(self.hmi.as_bytes());
        hex::encode(sum.finalize()).chars().take(12).collect()
    }

    pub fn values(&self) -> Result<(Value, Value), String> {
        let read = |text: &str, fresh: Value| match text.trim() {
            "" => Ok(fresh),
            text => serde_json::from_str(text).map_err(|e| format!("BAD_SCENE: {e}")),
        };
        Ok((
            read(&self.plant, json!({"name": "Instalacja", "spacing": 1}))?,
            read(
                &self.hmi,
                json!({"format": 1, "name": "Wizualizacja", "symbols": [], "screens": []}),
            )?,
        ))
    }
}

/// One list of the scene, and what changes in it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    /// `plant.links`, `hmi.items` ...
    pub list: String,
    /// The screen of `hmi.items`.
    #[serde(default)]
    pub screen: String,
    /// Empties the list first.
    #[serde(default)]
    pub clear: bool,
    #[serde(default)]
    pub put: Vec<Map<String, Value>>,
    #[serde(default)]
    pub remove: Vec<String>,
    /// Groups of signals for `hmi.items`, named by what they have in common.
    #[serde(default)]
    pub fill: Vec<super::signals::Fill>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub plant_name: Option<String>,
    pub spacing: Option<f64>,
    pub hmi_name: Option<String>,
}

/// The lists that a client can read and change, and what tells their entries apart.
pub const LISTS: [(&str, &str); 13] = [
    ("plant.initial", "to"),
    ("plant.start", "to"),
    ("plant.links", "to"),
    ("plant.drives", "name"),
    ("plant.pulses", "to"),
    ("plant.tracks", "name"),
    ("plant.carriers", "name"),
    ("plant.controls", "to"),
    ("plant.ready", "label"),
    ("plant.sets", "id"),
    ("hmi.symbols", "id"),
    ("hmi.screens", "id"),
    ("hmi.items", "id"),
];

fn array<'a>(of: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>, String> {
    let of = of.as_object_mut().ok_or("BAD_SCENE: no object")?;
    let list = of.entry(key).or_insert_with(|| json!([]));
    list.as_array_mut()
        .ok_or_else(|| format!("BAD_SCENE: {key} is no list"))
}

fn is(entry: &Value, key: &str, wanted: &str) -> bool {
    entry.get(key).and_then(Value::as_str) == Some(wanted)
}

fn list_of<'a>(
    plant: &'a mut Value,
    hmi: &'a mut Value,
    list: &str,
    screen: &str,
) -> Result<(&'a mut Vec<Value>, &'static str), String> {
    let known = LISTS.iter().find(|(name, _)| *name == list);
    let (name, key) = *known.ok_or_else(|| {
        let all: Vec<&str> = LISTS.iter().map(|l| l.0).collect();
        format!("BAD_SCENE: list is one of {}", all.join(", "))
    })?;
    let entries = match name.split_once('.') {
        Some(("plant", own)) => array(plant, own)?,
        Some((_, "items")) => {
            let screens = array(hmi, "screens")?;
            let found = screens.iter_mut().find(|s| is(s, "id", screen));
            let found = found.ok_or_else(|| format!("BAD_SCENE: there is no screen {screen}"))?;
            array(found, "items")?
        }
        Some((_, own)) => array(hmi, own)?,
        None => return Err("BAD_SCENE: list".into()),
    };
    Ok((entries, key))
}

/// The entries of one list as they are saved. Screens come without their items.
pub fn entries(texts: &Texts, list: &str, screen: &str) -> Result<Vec<Value>, String> {
    let (mut plant, mut hmi) = texts.values()?;
    let mut out = list_of(&mut plant, &mut hmi, list, screen)?.0.clone();
    if list == "hmi.screens" {
        for s in out.iter_mut().filter_map(Value::as_object_mut) {
            let n = s.remove("items").and_then(|i| Some(i.as_array()?.len()));
            s.insert("itemCount".into(), json!(n.unwrap_or(0)));
        }
    }
    Ok(out)
}

/// The scene with these changes, or the first mistake in them.
pub fn patch(
    old: &Texts,
    settings: &Settings,
    changes: &[Change],
) -> Result<(Texts, Plan, Hmi), String> {
    let (mut plant, mut hmi) = old.values()?;
    for (at, c) in changes.iter().enumerate() {
        let (entries, key) = list_of(&mut plant, &mut hmi, &c.list, &c.screen)
            .map_err(|e| format!("{e} (changes[{at}])"))?;
        // A screen that is put again keeps its items.
        let mut kept: HashMap<String, Value> = HashMap::new();
        if c.list == "hmi.screens" {
            for s in entries.iter() {
                if let (Some(id), Some(items)) = (s["id"].as_str(), s.get("items")) {
                    kept.insert(id.into(), items.clone());
                }
            }
        }
        if c.clear {
            entries.clear();
        }
        entries.retain(|e| !c.remove.iter().any(|gone| is(e, key, gone)));
        let mut fresh = HashSet::new();
        for new in &c.put {
            let id = new.get(key).and_then(Value::as_str).unwrap_or_default();
            if id.is_empty() {
                return Err(format!("BAD_SCENE: changes[{at}]: an entry has no {key}"));
            }
            let mut new = new.clone();
            if c.list == "hmi.screens" {
                new.remove("itemCount");
                if new.contains_key("items") {
                    return Err("BAD_SCENE: put the items of a screen with hmi.items".into());
                }
                let items = kept.get(id).cloned().unwrap_or_else(|| json!([]));
                new.insert("items".into(), items);
            }
            // The first one with this key takes the place of all older ones.
            let place = entries.iter().position(|e| is(e, key, id));
            match place.filter(|_| fresh.insert(id.to_string())) {
                Some(place) => {
                    entries.retain(|e| !is(e, key, id));
                    entries.insert(place.min(entries.len()), Value::Object(new));
                }
                None => entries.push(Value::Object(new)),
            }
        }
        if entries.len() > MAX_ENTRIES {
            return Err(format!(
                "BAD_SCENE: at most {MAX_ENTRIES} entries in a list"
            ));
        }
    }
    if let Some(name) = &settings.plant_name {
        plant["name"] = json!(name);
    }
    if let Some(spacing) = settings.spacing {
        plant["spacing"] = json!(spacing);
    }
    if let Some(name) = &settings.hmi_name {
        hmi["name"] = json!(name);
    }
    let bad = |part: &str, e: String| format!("BAD_SCENE: {part}: {e}");
    // Older versions do not know this list, so it is there only when it is needed.
    if let Some(all) = plant.as_object_mut() {
        if all.get("sets").is_some_and(|s| *s == json!([])) {
            all.remove("sets");
        }
    }
    let plan = Plan::deserialize(&plant).map_err(|e| bad("plant", e.to_string()))?;
    plan.limits().map_err(|e| bad("plant", e))?;
    let drawn = Hmi::read(&hmi).map_err(|e| bad("hmi", e))?;
    let text = |v: &Value| serde_json::to_string(v).map_err(|e| e.to_string());
    let used = |v: &Value, key: &str| v[key].as_array().is_some_and(|a| !a.is_empty());
    let new = Texts {
        plant: text(&plant)?,
        // A project without a drawing gets none by a change of its machines.
        hmi: match old.hmi.is_empty() && !used(&hmi, "screens") && !used(&hmi, "symbols") {
            true => String::new(),
            false => text(&hmi)?,
        },
    };
    room(&new)?;
    Ok((new, plan, drawn))
}

/// What only the user decides stays theirs in the drawing of a client: groups that they have
/// approved, sets of values likewise, and what they have confirmed to be about safety. New
/// groups and sets are proposals.
pub fn of_client(old: &Texts, new: Texts) -> Result<Texts, String> {
    let (machines, before) = old.values()?;
    let (mut plant, mut after) = new.values()?;
    let mut approved: HashMap<(String, String), Value> = HashMap::new();
    let mut confirmed: HashSet<(String, String)> = HashSet::new();
    let word = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
    let all = |v: &Value, key: &str| v[key].as_array().cloned().unwrap_or_default();
    for s in all(&before, "screens") {
        for i in all(&s, "items") {
            for m in all(&i, "signals") {
                confirmed.insert((word(&m, "to"), word(&m, "confirmed")));
            }
            if i["kind"] == "signals" && i["proposed"] != true {
                approved.insert((word(&s, "id"), word(&i, "id")), i);
            }
        }
    }
    let mut changed = false;
    for s in after["screens"].as_array_mut().into_iter().flatten() {
        let screen = word(s, "id");
        for i in s["items"].as_array_mut().into_iter().flatten() {
            if i["kind"] != "signals" {
                continue;
            }
            for m in all(i, "signals") {
                let one = (word(&m, "to"), word(&m, "confirmed"));
                if !one.1.is_empty() && !confirmed.contains(&one) {
                    return Err(format!(
                        "BAD_SCENE: {}: only the user confirms a safety signal in the window",
                        one.0
                    ));
                }
            }
            match approved.remove(&(screen.clone(), word(i, "id"))) {
                Some(own) if own == *i => {}
                Some(_) => return Err(theirs(&word(i, "id"))),
                None => {
                    changed |= i["proposed"] != true;
                    i["proposed"] = json!(true);
                }
            }
        }
    }
    if let Some((_, id)) = approved.into_keys().next() {
        return Err(theirs(&id));
    }
    let mut own: HashMap<String, Value> = all(&machines, "sets")
        .into_iter()
        .filter(|s| s["proposed"] != true)
        .map(|s| (word(&s, "id"), s))
        .collect();
    let mut offered = false;
    let sets = plant.get_mut("sets").and_then(Value::as_array_mut);
    for s in sets.into_iter().flatten() {
        match own.remove(&word(s, "id")) {
            Some(own) if own == *s => {}
            Some(_) => return Err(theirs(&word(s, "id"))),
            None => {
                offered |= s["proposed"] != true;
                s["proposed"] = json!(true);
            }
        }
    }
    if let Some(id) = own.into_keys().min() {
        return Err(theirs(&id));
    }
    let new = Texts {
        hmi: if changed { after.to_string() } else { new.hmi },
        plant: if offered {
            plant.to_string()
        } else {
            new.plant
        },
    };
    room(&new)?;
    Ok(new)
}

fn theirs(id: &str) -> String {
    format!("BAD_SCENE: the user has approved {id}; leave it as it is, or ask them to take the approval back in the window")
}

fn room(texts: &Texts) -> Result<(), String> {
    if texts.plant.len() > MAX_PLANT || texts.hmi.len() > MAX_HMI {
        return Err(format!(
            "BAD_SCENE: at most {MAX_PLANT} bytes of the plant and {MAX_HMI} of the drawing"
        ));
    }
    Ok(())
}

/// Whether a scene from a file can be used, as strictly as one of a client. What does not
/// fit the program is another question; this is about what no program could use.
pub fn verify(texts: &Texts) -> Result<Option<Plan>, String> {
    room(texts)?;
    let bad = |part: &str, e: String| format!("BAD_SCENE: {part}: {e}");
    let plan = match texts.plant.is_empty() {
        true => None,
        false => Some(
            serde_json::from_str::<Plan>(&texts.plant).map_err(|e| bad("plant", e.to_string()))?,
        ),
    };
    if let Some(plan) = &plan {
        plan.limits().map_err(|e| bad("plant", e))?;
    }
    if !texts.hmi.is_empty() {
        let hmi = serde_json::from_str(&texts.hmi).map_err(|e| bad("hmi", e.to_string()))?;
        Hmi::read(&hmi).map_err(|e| bad("hmi", e))?;
    }
    Ok(plan)
}
