//! Every input and output of a project with what is known about it: its module, whether it is
//! about safety and how sure that is, and where the screens of the panels show its device.
//! From this come the marks of the signals on the drawing of the plant.
//!
//! Nothing here guesses a place. A signal without one stays out and is counted, and what is
//! only a name never counts as configured safety.

use super::scene::{self, Texts};
use crate::tia::mirror::{in_language, Mirror, Screen, Tag, Thing};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The screen that the map of the signals makes, and what the ids of its drawings begin with.
pub const MAP: &str = "sygnaly";
const DRAWN: &str = "mapa_";
/// The shortest name of a device that is looked for on a screen.
const LEAST: usize = 5;
const MAX_TILES: usize = 20;
const GAP: f64 = 60.0;
const CELL: f64 = 24.0;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signal {
    /// As conditions write it: `"Tag"`.
    pub name: String,
    /// The other channel of the same device.
    pub second: String,
    pub r#type: String,
    pub address: String,
    pub comment: String,
    /// `input`, `output`, `value` or `net`.
    pub shape: &'static str,
    pub device: String,
    pub module: String,
    /// `config`: its module is a fail-safe one. `name`: only its name or comment says so.
    pub safety: &'static str,
    /// `estop`, `rope`, `enabling`, `curtain`, `bypass`, `gate`, `sto`, `power`, `status` or
    /// nothing.
    pub what: &'static str,
    /// The device of the plant in its name, such as `03M1` of `03M1SG2`.
    pub unit: String,
    pub spare: bool,
}

impl Signal {
    /// Its tags: two of a device with two channels.
    pub fn count(&self) -> usize {
        1 + usize::from(!self.second.is_empty())
    }
}

/// A module and the addresses it has.
struct Module {
    device: String,
    name: String,
    net: bool,
    safe: bool,
    area: char,
    bits: std::ops::Range<u64>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v.get(key).and_then(Value::as_array).into_iter().flatten()
}

fn modules(devices: &Value) -> Vec<Module> {
    fn look(device: &Value, item: &Value, outer: &Value, depth: usize, out: &mut Vec<Module>) {
        // What one can touch is the module around a part that is built in.
        let inside = item.get("builtIn").and_then(Value::as_bool) == Some(true);
        let own = if inside { outer } else { item };
        let kind = text(own, "typeName");
        let params = item.get("params").and_then(Value::as_object);
        let addressed = params.is_some_and(|p| p.contains_key("Failsafe_FDestinationAddress"));
        for a in list(item, "addresses") {
            let area = match text(a, "io") {
                "Input" => 'I',
                "Output" => 'Q',
                _ => continue,
            };
            let (Some(start), Some(bits)) = (
                a.get("start").and_then(Value::as_u64),
                a.get("bits").and_then(Value::as_u64),
            ) else {
                continue;
            };
            if bits == 0 || start > 1 << 20 || bits > 1 << 20 {
                continue;
            }
            // The PROFIsafe telegram of a drive: a word and what secures it.
            let telegram = bits == 48 && kind.ends_with("-F");
            let of_station = format!("{} {kind}", text(device, "type")).to_uppercase();
            out.push(Module {
                device: text(device, "name").into(),
                name: if kind.is_empty() {
                    text(own, "name")
                } else {
                    kind
                }
                .into(),
                net: of_station.contains("PNPN") || of_station.contains("PN/PN"),
                safe: addressed || telegram,
                area,
                bits: start * 8..start * 8 + bits,
            });
        }
        if depth < 12 {
            for inner in list(item, "items") {
                look(device, inner, own, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    for device in devices.as_array().into_iter().flatten() {
        for item in list(device, "items") {
            look(device, item, item, 0, &mut out);
        }
    }
    out
}

/// Area, first bit and number of bits of `%I1.2` or `%QW4`.
fn address(text: &str) -> Option<(char, u64, u64)> {
    let mut rest = text.trim().trim_start_matches('%').chars();
    let area = match rest.next()?.to_ascii_uppercase() {
        'I' | 'E' => 'I',
        'Q' | 'A' => 'Q',
        _ => return None,
    };
    let rest = rest.as_str();
    let wide = match rest.chars().next()?.to_ascii_uppercase() {
        'B' => 8,
        'W' => 16,
        'D' => 32,
        _ => 1,
    };
    let digits = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let (byte, bit) = match digits.split_once('.') {
        Some((byte, bit)) => (byte, bit.parse::<u64>().ok().filter(|b| *b < 8)?),
        None => (digits, 0),
    };
    let byte: u64 = byte.parse().ok().filter(|b| *b < 1 << 20)?;
    Some((area, byte * 8 + bit, wide))
}

/// What a device is by the words in its name and comment. The first that fits counts.
fn word_of(text: &str) -> &'static str {
    let text = text.to_uppercase();
    let any = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if any(&["BYPASS", "MUTING"]) {
        "bypass"
    } else if any(&["SAFE TORQUE", "SAFETORQUE", "STO "]) {
        "sto"
    } else if any(&["CURTAIN", "LICHTVORHANG"]) {
        "curtain"
    } else if any(&[
        "DEADMAN",
        "DEAD MAN",
        "DEATHMAN",
        "DEATH MAN",
        "ENABLING SW",
        "ZUSTIMM",
    ]) {
        "enabling"
    } else if any(&["ROPE", "PULL CORD", "PULLCORD", "SAFETY LINE", "SEILZUG"]) {
        "rope"
    } else if any(&[
        "ESTOP",
        "E-STOP",
        "E STOP",
        "EMERGENCY",
        "NOT-HALT",
        "NOTHALT",
    ]) {
        "estop"
    } else if any(&["MGB", "SAFETY GATE", "SAFETY DOOR", "GUARD LOCK"]) {
        "gate"
    } else if any(&["SAFETY POWER"]) {
        "power"
    } else {
        ""
    }
}

/// `03M1`, `03M1F2`, `03M1F2SH1` of `03M1F2SH1_2`: a name grows by letters with a number.
fn stems(name: &str) -> Vec<&str> {
    let end = name.find(|c: char| !c.is_ascii_alphanumeric());
    let name = name.get(..end.unwrap_or(name.len())).unwrap_or(name);
    let mut out = Vec::new();
    let mut letters = false;
    let mut before = false;
    for (at, c) in name.char_indices() {
        if c.is_ascii_alphabetic() {
            if before && letters {
                out.extend(name.get(..at));
            }
            letters = true;
        }
        before = c.is_ascii_digit();
    }
    if letters && before {
        out.push(name);
    }
    out.retain(|s| s.len() >= 3);
    out
}

/// The name without the digits of the line in front, for as long as it is long enough.
fn short(stem: &str) -> impl Iterator<Item = &str> {
    let digits = stem.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    let last = stem.len().saturating_sub(LEAST).min(digits);
    (0..=last).filter_map(move |at| stem.get(at..))
}

pub fn quoted(name: &str) -> String {
    format!("\"{name}\"")
}

fn plain(name: &str) -> &str {
    name.trim_matches('"')
}

/// Every tagged input and output of a CPU, in the order of the addresses.
pub fn inventory(mirror: &Mirror, cpu: usize) -> Vec<Signal> {
    let modules = modules(&mirror.devices);
    let language = mirror.languages.first().map_or("", String::as_str);
    let mut rows: Vec<((char, u64, u64), Signal)> = Vec::new();
    let items = mirror.cpus.get(cpu).map(|c| c.items.iter());
    for table in items.into_iter().flatten().filter(|i| i.kind == "tags") {
        for t in table.body.iter().flat_map(|b| &b.tags) {
            if let Some(at) = address(&t.address).filter(|_| !t.constant) {
                rows.push((at, one(t, at, &modules, language)));
            }
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    pairs(rows.into_iter().map(|(_, s)| s).collect())
}

fn one(t: &Tag, at: (char, u64, u64), modules: &[Module], language: &str) -> Signal {
    let (area, bit, bits) = at;
    // A submodule tells it better than the station around it.
    let module = modules
        .iter()
        .filter(|m| m.area == area && m.bits.contains(&bit))
        .min_by_key(|m| m.bits.end - m.bits.start);
    let comment = in_language(&t.comment, language).trim().to_string();
    let said = format!("{} {comment} ", t.name);
    let mut what = word_of(&said);
    let safe = module.is_some_and(|m| m.safe);
    if safe && bits > 1 {
        what = "status";
    }
    if safe && what.is_empty() && module.is_some_and(|m| m.name.ends_with("-F")) && area == 'Q' {
        what = "sto";
    }
    // A gate box says by its module what its contacts are.
    if safe && what.is_empty() {
        what = module.map_or("", |m| word_of(&m.name));
    }
    let unit = stems(&t.name);
    // A whole contact such as SG5 belongs to the device before it.
    let unit = match unit.as_slice() {
        [] => "",
        [only] => only,
        [.., before, _] => before,
    };
    Signal {
        name: quoted(&t.name),
        second: String::new(),
        r#type: t.r#type.clone(),
        address: t.address.clone(),
        shape: match (module.is_some_and(|m| m.net), bits, area) {
            (true, ..) => "net",
            (_, 2.., _) => "value",
            (.., 'I') => "input",
            _ => "output",
        },
        device: module.map(|m| m.device.clone()).unwrap_or_default(),
        module: module.map(|m| m.name.clone()).unwrap_or_default(),
        safety: match (safe, what) {
            (true, _) => "config",
            (false, "") => "",
            _ => "name",
        },
        what,
        unit: unit.into(),
        spare: said.to_uppercase().contains("SPARE") || said.to_uppercase().contains("RESERVE"),
        comment,
    }
}

/// Two channels of one fail-safe device become one signal.
fn pairs(all: Vec<Signal>) -> Vec<Signal> {
    let names: HashSet<String> = all.iter().map(|s| s.name.clone()).collect();
    let safe: HashSet<String> = all
        .iter()
        .filter(|s| s.safety == "config")
        .map(|s| s.name.clone())
        .collect();
    let other = |name: &str, from: &str, to: &str| {
        let stem = plain(name).strip_suffix(from)?;
        Some(quoted(&format!("{stem}{to}"))).filter(|n| safe.contains(n) && names.contains(n))
    };
    let mut out = Vec::with_capacity(all.len());
    for mut s in all {
        if s.safety == "config" {
            if other(&s.name, "_2", "_1").is_some() {
                continue;
            }
            s.second = other(&s.name, "_1", "_2").unwrap_or_default();
        }
        out.push(s);
    }
    out
}

/// Which signals somebody asks for. All that is given has to fit.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    /// Words in the name, comment or address.
    pub query: String,
    pub device: String,
    pub unit: String,
    /// `any`, `config`, `name` or `none`.
    pub safety: String,
    pub shape: String,
    /// Only what is on no screen yet.
    pub unplaced: bool,
    pub spare: bool,
}

pub fn select<'a>(
    all: &'a [Signal],
    filter: &Filter,
    placed: &HashSet<String>,
) -> Result<Vec<&'a Signal>, String> {
    let known = |given: &str, of: &[&str]| given.is_empty() || of.contains(&given);
    if !known(&filter.safety, &["any", "config", "name", "none"])
        || !known(&filter.shape, &["input", "output", "value", "net"])
    {
        return Err(
            "BAD_VALUES: safety is any, config, name or none; shape is input, output, value or net"
                .into(),
        );
    }
    let query = filter.query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let same = |a: &str, b: &str| b.trim().is_empty() || a.eq_ignore_ascii_case(b.trim());
    let fits = |s: &&Signal| {
        let text = format!("{} {} {} {}", s.name, s.second, s.comment, s.address).to_lowercase();
        words.iter().all(|w| text.contains(w))
            && same(&s.device, &filter.device)
            && same(&s.unit, &filter.unit)
            && (filter.shape.is_empty() || filter.shape == s.shape)
            && match filter.safety.as_str() {
                "" => true,
                "any" => !s.safety.is_empty(),
                "none" => s.safety.is_empty(),
                own => own == s.safety,
            }
            && (filter.spare || !s.spare)
            && !(filter.unplaced && placed.contains(&s.name))
    };
    Ok(all.iter().filter(fits).collect())
}

/// An entry of a group on the drawing.
pub fn mark(s: &Signal) -> Value {
    match s.second.is_empty() {
        true => json!({"to": s.name}),
        false => json!({"to": s.name, "second": s.second}),
    }
}

/// Signals for a client, one line for each and without what is empty.
pub fn told(all: &[Signal], some: &[&Signal], placed: &HashSet<String>) -> String {
    let there = |s: &&Signal| placed.contains(&s.name);
    let head = json!({
        "fitting": some.len(), "inProject": all.len(), "onDrawing": all.iter().filter(there).count(),
    });
    let line = |s: &&Signal| {
        let mut v = json!(s);
        if let Some(of) = v.as_object_mut() {
            of.retain(|_, v| v != "" && v != false);
            if there(s) {
                of.insert("onDrawing".into(), json!(true));
            }
        }
        v.to_string()
    };
    let lines = std::iter::once(head.to_string()).chain(some.iter().map(line));
    lines.collect::<Vec<_>>().join("\n")
}

/// The names that are on a screen of a drawing.
pub fn placed(hmi: &Value) -> HashSet<String> {
    list(hmi, "screens")
        .flat_map(|s| list(s, "items"))
        .flat_map(marked)
        .map(str::to_string)
        .collect()
}

fn marked(item: &Value) -> impl Iterator<Item = &str> {
    list(item, "signals").filter_map(|m| m.get("to")?.as_str())
}

/// A group of a client: the signals that fit `from`, side by side.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Fill {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub label: String,
    pub columns: Option<u32>,
    pub from: Filter,
}

/// Turns the groups that a client has only described into entries.
pub fn fill(all: &[Signal], hmi: &Value, changes: &mut [scene::Change]) -> Result<(), String> {
    let mut there = placed(hmi);
    for (at, c) in changes.iter_mut().enumerate() {
        if !c.fill.is_empty() && c.list != "hmi.items" {
            return Err(format!(
                "BAD_SCENE: changes[{at}]: fill belongs to hmi.items"
            ));
        }
        for f in std::mem::take(&mut c.fill) {
            let found = select(all, &f.from, &there)?;
            if found.is_empty() || found.len() > scene::MAX_SIGNALS {
                return Err(format!(
                    "BAD_SCENE: changes[{at}]: {} signals fit the group {}, 1 to {} are possible",
                    found.len(),
                    f.id,
                    scene::MAX_SIGNALS
                ));
            }
            let new = json!({
                "id": f.id, "kind": "signals", "x": f.x, "y": f.y, "label": f.label,
                "columns": f.columns.map_or(columns(found.len()), |c| c.clamp(1, 64) as usize),
                "signals": found.iter().map(|s| mark(s)).collect::<Vec<_>>(),
            });
            there.extend(found.iter().map(|s| s.name.clone()));
            c.put.extend(new.as_object().cloned());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The map
// ---------------------------------------------------------------------------

/// Where the screens of a panel show the devices.
struct Shown<'a> {
    name: &'a str,
    screen: &'a Screen,
    /// Middle of the thing with this name, from its text or its tags, else from its own name.
    at: HashMap<String, (f64, f64, bool)>,
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    let all = text.split(|c: char| !c.is_ascii_alphanumeric());
    all.filter(|w| {
        let digit = |c: char| c.is_ascii_digit();
        w.len() >= LEAST && w.chars().any(digit) && !w.chars().all(digit)
    })
    .map(str::to_uppercase)
}

fn drawn(kind: &str) -> bool {
    matches!(kind, "Line" | "Polyline" | "Polygon" | "Circle" | "Ellipse")
}

fn shown<'a>(name: &'a str, screen: &'a Screen) -> Shown<'a> {
    let mut at: HashMap<String, (f64, f64, bool)> = HashMap::new();
    for t in screen.things.iter().filter(|t| !drawn(&t.kind)) {
        let place = (t.x + t.width / 2.0, t.y + t.height / 2.0);
        let text = in_language(&t.text, "").to_string();
        let sure = words(&text).chain(t.tags.iter().flat_map(|tag| words(tag)));
        // Copied things often keep the name of the first one.
        for (word, sure) in sure
            .map(|w| (w, true))
            .chain(words(&t.name).map(|w| (w, false)))
        {
            let old = at.get(&word);
            if old.is_none_or(|o| sure && !o.2) {
                at.insert(word, (place.0, place.1, sure));
            }
        }
    }
    Shown { name, screen, at }
}

impl Shown<'_> {
    /// The device of a signal on this screen: the longest part of its name that is there.
    fn find(&self, name: &str) -> Option<(String, f64, f64, usize)> {
        for stem in stems(plain(name)).into_iter().rev() {
            for text in short(stem).filter(|t| t.len() >= LEAST) {
                if let Some((x, y, _)) = self.at.get(&text.to_uppercase()) {
                    return Some((stem.to_string(), *x, *y, stem.len()));
                }
            }
        }
        None
    }

    /// A drawing of the line counts more than a table of icons.
    fn worth(&self, found: usize) -> usize {
        let lines = self.screen.things.iter().filter(|t| drawn(&t.kind)).count();
        found * if lines >= 10 { 10 } else { 3 }
    }
}

fn colour(text: &str) -> Option<[i32; 3]> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6)?;
    let part = |at| i32::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

fn escaped(text: &str) -> String {
    let clean = text.chars().filter(|c| !c.is_control());
    let mut out = String::new();
    for c in clean {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// The lines of a screen in quiet colours, as the ground for the marks.
fn ground(screen: &Screen) -> String {
    const PAPER: &str = "#eef1f4";
    let back = colour(&screen.back);
    // Figures in the colour of the screen cover others there.
    let covers = |fill: &str| match (colour(fill), back) {
        (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| (a - b).abs() < 8),
        _ => false,
    };
    let mut out = format!(
        "<svg viewBox=\"0 0 {} {}\"><rect width=\"{0}\" height=\"{1}\" rx=\"8\" fill=\"{PAPER}\" stroke=\"#c3cbd1\"/>",
        screen.width, screen.height
    );
    let mut count = 0;
    for t in &screen.things {
        let Some(one) = figure(t, &covers, PAPER) else {
            continue;
        };
        if out.len() + one.len() + 8 > scene::MAX_SVG / 2 || count > 700 {
            break;
        }
        count += 1;
        out.push_str(&one);
    }
    out.push_str("</svg>");
    out
}

fn figure(t: &Thing, covers: &dyn Fn(&str) -> bool, paper: &str) -> Option<String> {
    let sane = [t.x, t.y, t.width, t.height]
        .iter()
        .all(|n| n.is_finite() && n.abs() < 1e5);
    let points = t
        .points
        .chars()
        .all(|c| c.is_ascii_digit() || " ,.-".contains(c));
    if !sane || !points {
        return None;
    }
    const LINE: &str = "stroke=\"#7d8991\" stroke-width=\"2\"";
    Some(match t.kind.as_str() {
        "Line" | "Polyline" if !t.points.is_empty() => {
            format!("<polyline points=\"{}\" fill=\"none\" {LINE}/>", t.points)
        }
        "Polygon" if !t.points.is_empty() => {
            let look = match t.back.as_str() {
                "" => "fill=\"#7d8991\"".to_string(),
                back if covers(back) => format!("fill=\"{paper}\""),
                _ => "fill=\"#ffffff\" stroke=\"#c3cbd1\"".into(),
            };
            format!("<polygon points=\"{}\" {look}/>", t.points)
        }
        "Circle" | "Ellipse" => {
            let fill = if covers(&t.back) { paper } else { "none" };
            format!(
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{fill}\" {LINE}/>",
                t.x + t.width / 2.0,
                t.y + t.height / 2.0,
                t.width.abs() / 2.0,
                t.height.abs() / 2.0
            )
        }
        "TextField" => {
            let text = in_language(&t.text, "");
            if text.trim().is_empty() {
                return None;
            }
            let short: String = text.chars().take(60).collect();
            format!(
                "<text x=\"{}\" y=\"{}\" font-size=\"12\" text-anchor=\"middle\" fill=\"#5b6770\">{}</text>",
                t.x + t.width / 2.0,
                t.y + t.height / 2.0 + 4.0,
                escaped(&short)
            )
        }
        _ => return None,
    })
}

/// The screens that together show the most devices, each of them where it is seen first.
fn choose<'a>(mirror: &'a Mirror, signals: &[&Signal]) -> Vec<Shown<'a>> {
    let mut best: (usize, Vec<Shown>) = (0, vec![]);
    let mut seen: HashSet<Vec<&str>> = HashSet::new();
    for panel in &mirror.panels {
        let screens = panel.items.iter().filter(|i| i.kind == "screen");
        let screens =
            screens.filter_map(|i| Some((i.name.as_str(), i.body.as_ref()?.screen.as_ref()?)));
        let screens: Vec<_> = screens
            .filter(|(_, s)| {
                (100.0..=4000.0).contains(&s.width) && (100.0..=4000.0).contains(&s.height)
            })
            .collect();
        // A line often has the same screens on every panel.
        let mut names: Vec<&str> = screens.iter().map(|s| s.0).collect();
        names.sort_unstable();
        if !seen.insert(names) || seen.len() > 6 {
            continue;
        }
        let mut open: Vec<(Shown, HashSet<usize>)> = screens
            .into_iter()
            .map(|(name, screen)| {
                let shown = shown(name, screen);
                let all = signals.iter().enumerate();
                let there = all.filter(|(_, s)| shown.find(&s.name).is_some());
                let there = there.map(|(n, _)| n).collect();
                (shown, there)
            })
            .collect();
        let (mut done, mut taken) = (HashSet::new(), Vec::new());
        while taken.len() < MAX_TILES {
            // One device counts once, however many signals it has.
            let fresh = |s: &Shown, there: &HashSet<usize>| {
                let units = there.difference(&done).filter_map(|n| signals.get(*n));
                let units = units.filter_map(|x| Some((s.find(&x.name)?.0, x.safety == "config")));
                // One safety signal is enough, in whatever order the set gives them.
                let units = units.fold(HashMap::new(), |mut all, (unit, safe)| {
                    *all.entry(unit).or_insert(false) |= safe;
                    all
                });
                // Safety comes first where there is no room for every screen.
                units.values().map(|safe| 1 + 3 * usize::from(*safe)).sum()
            };
            let next = open.iter().enumerate();
            let next = next.map(|(at, (s, there))| (at, fresh(s, there), s));
            let next = next.max_by(|a, b| {
                let worth = a.2.worth(a.1).cmp(&b.2.worth(b.1));
                worth.then_with(|| b.2.name.cmp(a.2.name))
            });
            let Some(at) = next.filter(|n| n.1 >= 2).map(|n| n.0) else {
                break;
            };
            let (shown, there) = open.swap_remove(at);
            done.extend(there);
            taken.push(shown);
        }
        if done.len() > best.0 {
            taken.sort_by(|a, b| a.name.cmp(b.name));
            best = (done.len(), taken);
        }
    }
    best.1
}

struct Group {
    label: String,
    signals: Vec<Value>,
}

/// So many columns that a group is rather wide than high.
pub fn columns(count: usize) -> usize {
    match count {
        0..=4 => count.max(1),
        5..=24 => 4 + (count > 12) as usize * 2,
        _ => 10,
    }
}

fn size(count: usize) -> (f64, f64) {
    let wide = columns(count);
    (
        wide as f64 * CELL,
        count.div_ceil(wide) as f64 * CELL + 16.0,
    )
}

fn item(id: String, x: f64, y: f64, g: Group) -> Value {
    json!({
        "id": id, "kind": "signals", "x": x.round(), "y": y.round(), "label": g.label,
        "columns": columns(g.signals.len()), "signals": g.signals, "proposed": true,
    })
}

/// What the map has done.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mapped {
    pub hmi: String,
    /// Tags on the drawing, where a panel shows their device.
    pub shown: usize,
    /// Tags beside it, with the station they belong to.
    pub listed: usize,
    /// Tags without any place.
    pub left: usize,
}

/// Puts every signal that is on no screen yet onto the map: where a screen of a panel shows its
/// device, else beside it with its station. Groups that the user has approved stay as they are.
pub fn map(mirror: &Mirror, all: &[Signal], texts: &Texts) -> Result<Mapped, String> {
    let (_, mut hmi) = texts.values()?;
    let own = hmi.as_object_mut().ok_or("BAD_SCENE: no object")?;
    let mut kept: Vec<Value> = Vec::new();
    let screens = own.entry("screens").or_insert_with(|| json!([]));
    let screens = screens.as_array_mut().ok_or("BAD_SCENE: screens")?;
    let old = screens.iter().position(|s| text(s, "id") == MAP);
    if let Some(items) = old.and_then(|at| screens.get(at)) {
        // What the user has added or approved there is theirs.
        kept.extend(
            list(items, "items")
                .filter(|i| {
                    let made =
                        text(i, "id").starts_with(DRAWN) || i.get("proposed") == Some(&json!(true));
                    !made
                })
                .cloned(),
        );
    }
    let mut there: HashSet<String> = kept.iter().flat_map(marked).map(str::to_string).collect();
    for s in screens.iter().filter(|s| text(s, "id") != MAP) {
        there.extend(list(s, "items").flat_map(marked).map(str::to_string));
    }
    let open: Vec<&Signal> = all
        .iter()
        .filter(|s| !s.spare && !there.contains(&s.name))
        .collect();
    // The ground stays the same whatever is placed already, so that nothing moves.
    let whole: Vec<&Signal> = all.iter().filter(|s| !s.spare).collect();
    let tiles = choose(mirror, &whole);

    let mut out = Mapped::default();
    let mut items: Vec<Value> = Vec::new();
    let mut symbols: Vec<Value> = Vec::new();
    let across = match tiles.len() {
        0..=2 => tiles.len().max(1),
        3..=4 => 2,
        5..=9 => 3,
        _ => 4,
    };
    let wide = tiles.iter().map(|t| t.screen.width).fold(0.0, f64::max);
    let high = tiles.iter().map(|t| t.screen.height).fold(0.0, f64::max);
    let mut corner = Vec::new();
    for (n, t) in tiles.iter().enumerate() {
        let (x, y) = (
            GAP + (n % across) as f64 * (wide + GAP),
            GAP + 40.0 + (n / across) as f64 * (high + GAP + 40.0),
        );
        corner.push((x, y));
        let id = format!("{DRAWN}{}", n + 1);
        symbols.push(json!({
            "id": id, "name": format!("Tło: {}", t.name), "w": t.screen.width, "h": t.screen.height,
            "svg": ground(t.screen),
        }));
        items.push(json!({"id": id, "kind": "symbol", "use": id, "x": x, "y": y}));
        items.push(json!({
            "id": format!("{DRAWN}opis_{}", n + 1), "kind": "text", "text": t.name,
            "x": x, "y": y - 12.0, "size": 24,
        }));
    }
    let mut spots: BTreeMap<(usize, i64, i64), Group> = BTreeMap::new();
    let mut beside: BTreeMap<String, Group> = BTreeMap::new();
    for s in open {
        let place = tiles.iter().enumerate();
        let place = place.filter_map(|(n, t)| Some((n, t.find(&s.name)?)));
        // The most exact name wins; of equal ones the first screen.
        let place = place.min_by_key(|(n, f)| (std::cmp::Reverse(f.3), *n));
        let group = match place {
            Some((n, (label, x, y, _))) => {
                out.shown += s.count();
                let fresh = Group {
                    label,
                    signals: vec![],
                };
                spots.entry((n, x as i64, y as i64)).or_insert(fresh)
            }
            None => {
                let first = stems(plain(&s.name)).first().map(|f| f.to_string());
                let label = match (s.shape, first) {
                    _ if s.what == "status" => "Stan modułów F".into(),
                    ("net", _) | (_, None) => s.device.clone(),
                    (_, Some(first)) => first,
                };
                if label.is_empty() {
                    out.left += s.count();
                    continue;
                }
                out.listed += s.count();
                let fresh = Group {
                    label: label.clone(),
                    signals: vec![],
                };
                beside.entry(label).or_insert(fresh)
            }
        };
        group.signals.push(mark(s));
    }
    let mut number = 0;
    let taken: HashSet<String> = kept.iter().map(|k| text(k, "id").to_string()).collect();
    let mut id = move || loop {
        number += 1;
        let id = format!("grupa_{number}");
        if !taken.contains(&id) {
            return id;
        }
    };
    for ((tile, x, y), group) in spots {
        let (w, h) = size(group.signals.len());
        let (left, top) = corner.get(tile).copied().unwrap_or_default();
        items.push(item(
            id(),
            left + x as f64 - w / 2.0,
            top + y as f64 - h / 2.0,
            group,
        ));
    }
    // Everything else stands below, by the names of its cabinets and stations.
    let width = (GAP + across as f64 * (wide + GAP)).max(1600.0);
    let rows = tiles.len().div_ceil(across) as f64;
    let mut y = GAP + 40.0 + rows * (high + GAP + 40.0);
    if !beside.is_empty() {
        items.push(json!({
            "id": format!("{DRAWN}szafy"), "kind": "text", "x": GAP, "y": y, "size": 24,
            "text": "Szafy, pulpity i stacje (tych miejsc nie ma na ekranach paneli)",
        }));
        y += 40.0;
    }
    let (mut x, mut row) = (GAP, 0.0_f64);
    let mut beside: Vec<Group> = beside.into_values().collect();
    beside.sort_by_key(|g| std::cmp::Reverse(g.signals.len().div_ceil(columns(g.signals.len()))));
    for mut group in beside {
        while !group.signals.is_empty() {
            let rest = group
                .signals
                .split_off(group.signals.len().min(scene::MAX_SIGNALS));
            let one = Group {
                label: group.label.clone(),
                signals: group.signals,
            };
            group.signals = rest;
            let (w, h) = size(one.signals.len());
            let w = w.max(one.label.chars().count() as f64 * 8.0);
            if x + w > width - GAP && x > GAP {
                (x, y, row) = (GAP, y + row + 24.0, 0.0);
            }
            items.push(item(id(), x, y, one));
            (x, row) = (x + w + 24.0, row.max(h));
        }
    }
    let height = y + row + GAP;
    items.extend(kept);
    if items.len() > scene::MAX_ITEMS {
        return Err(format!(
            "BAD_SCENE: the map would need {} items, more than {}",
            items.len(),
            scene::MAX_ITEMS
        ));
    }
    let screen = json!({
        "id": MAP, "name": "Wszystkie sygnały",
        "width": width.clamp(800.0, 10_000.0).round(), "height": height.clamp(600.0, 10_000.0).round(),
        "back": "#f8fafb", "items": items,
    });
    match old.and_then(|at| screens.get_mut(at)) {
        Some(place) => *place = screen,
        None => screens.push(screen),
    }
    let known = own.entry("symbols").or_insert_with(|| json!([]));
    let known = known.as_array_mut().ok_or("BAD_SCENE: symbols")?;
    known.retain(|s| !text(s, "id").starts_with(DRAWN));
    known.extend(symbols);
    out.hmi = hmi.to_string();
    scene::verify(&Texts {
        plant: String::new(),
        hmi: out.hmi.clone(),
    })?;
    Ok(out)
}
