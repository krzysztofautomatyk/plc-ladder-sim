//! Which signals a project has.

use super::*;

/// A module and the addresses it has.
pub(super) struct Module {
    pub(super) device: String,
    pub(super) name: String,
    net: bool,
    pub(super) safe: bool,
    area: char,
    bits: std::ops::Range<u64>,
}

pub(super) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub(super) fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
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
pub(super) fn address(text: &str) -> Option<(char, u64, u64)> {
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
pub(super) fn stems(name: &str) -> Vec<&str> {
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
pub(super) fn short(stem: &str) -> impl Iterator<Item = &str> {
    let digits = stem.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    let last = stem.len().saturating_sub(LEAST).min(digits);
    (0..=last).filter_map(move |at| stem.get(at..))
}

pub fn quoted(name: &str) -> String {
    format!("\"{name}\"")
}

pub(super) fn plain(name: &str) -> &str {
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

pub(super) fn one(t: &Tag, at: (char, u64, u64), modules: &[Module], language: &str) -> Signal {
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
