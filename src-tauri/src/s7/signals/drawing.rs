//! Signals as a drawing.

use super::*;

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
    pub(super) name: &'a str,
    screen: &'a Screen,
    /// Middle of the thing with this name, from its text or its tags, else from its own name.
    pub(super) at: HashMap<String, (f64, f64, bool)>,
}

pub(super) fn words(text: &str) -> impl Iterator<Item = String> + '_ {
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
    pub(super) fn find(&self, name: &str) -> Option<(String, f64, f64, usize)> {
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

pub(super) struct Group {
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

pub(super) fn item(id: String, x: f64, y: f64, g: Group) -> Value {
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
