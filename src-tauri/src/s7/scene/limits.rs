//! What a scene may contain.

use super::*;

#[derive(Default, Deserialize)]
struct Allowed {
    elements: Vec<String>,
    attributes: Vec<String>,
    ignored: Vec<String>,
}

static ALLOWED: LazyLock<Allowed> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../src/features/hmi/svgAllowed.json"))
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

    pub(super) fn limits(&self) -> Result<(), String> {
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
    pub(super) out: Vec<Problem>,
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
