//! Searching an imported project, and what looks wrong in its program.

use super::logic::logic;
use super::mirror::{in_language, short, Body, Item, Member, Mirror};
use super::refs::{calls, touches};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Of each kind; nobody reads more, they type another letter.
const MOST: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    /// `block`, `network`, `member`, `tag`, `screen` or `text`.
    pub kind: &'static str,
    pub item: usize,
    /// Counted from 1; 0 without one.
    pub network: usize,
    /// What was found, for example `"DB".Motor.Speed`.
    pub text: String,
    pub more: String,
}

/// `"DB".Member` of a data block, as the operands of a program are written.
pub fn quoted(name: &str) -> String {
    let mut chars = name.chars();
    let plain = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_');
    match plain {
        true => name.to_string(),
        false => format!("\"{name}\""),
    }
}

struct Search<'a> {
    words: Vec<String>,
    language: &'a str,
    hits: BTreeMap<&'static str, Vec<Hit>>,
}

impl Search<'_> {
    /// Every word has to be there, in any order and in any language of the project.
    fn fits(&self, texts: &[&str]) -> bool {
        let all = texts.join("\n").to_lowercase();
        self.words.iter().all(|w| all.contains(w))
    }

    fn add(&mut self, kind: &'static str, item: &Item, network: usize, text: String, more: &str) {
        let list = self.hits.entry(kind).or_default();
        if list.len() < MOST {
            list.push(Hit {
                kind,
                item: item.id,
                network,
                text,
                more: in_language(more, self.language).to_string(),
            });
        }
    }

    fn members(&mut self, item: &Item, members: &[Member], path: &str) {
        for m in members {
            let own = format!("{path}{}", quoted(&m.name));
            if self.fits(&[&own, &m.comment]) {
                self.add("member", item, 0, own.clone(), &m.comment);
            }
            self.members(item, &m.members, &format!("{own}."));
        }
    }

    fn body(&mut self, item: &Item, body: &Body) {
        if item.class.ends_with("DB") {
            for section in &body.sections {
                self.members(item, &section.members, &format!("\"{}\".", item.name));
            }
        }
        for tag in &body.tags {
            if self.fits(&[&tag.name, &tag.address, &tag.comment, &tag.link]) {
                let more = format!(
                    "{} {}",
                    tag.address,
                    in_language(&tag.comment, self.language)
                );
                self.add("tag", item, 0, tag.name.clone(), more.trim());
            }
        }
        for (n, net) in body.networks.iter().enumerate() {
            if self.fits(&[&net.title, &net.comment]) {
                let title = in_language(&net.title, self.language).to_string();
                self.add("network", item, n + 1, title, &net.comment);
            }
        }
        for part in logic(body) {
            let mut lines = part.text.iter().flat_map(|t| t.lines());
            let named = !part.place.is_empty() && self.fits(&[&part.place]);
            match lines.find(|l| self.fits(&[l])) {
                Some(line) => {
                    let line = line.trim().to_string();
                    self.add("text", item, part.network, line, &part.place);
                }
                None if named => self.add("text", item, 0, part.place.clone(), ""),
                None => {}
            }
        }
        for thing in body.screen.iter().flat_map(|s| &s.things) {
            if self.fits(&[&thing.name, &thing.text, &thing.tags.join(" ")]) {
                let text = in_language(&thing.text, self.language);
                let text = if text.is_empty() { &thing.name } else { text };
                self.add("screen", item, 0, text.to_string(), &thing.tags.join(", "));
            }
        }
    }
}

pub fn search(mirror: &Mirror, wanted: &str, language: &str) -> Vec<Hit> {
    let words: Vec<String> = wanted.split_whitespace().map(str::to_lowercase).collect();
    let mut search = Search {
        words,
        language,
        hits: BTreeMap::new(),
    };
    if search
        .words
        .iter()
        .map(|w| w.chars().count())
        .sum::<usize>()
        < 2
    {
        return Vec::new();
    }
    for item in mirror.items() {
        let label = format!("{} {}{}", item.name, short(&item.class), item.number);
        let title = item.body.as_ref().map_or("", |b| b.title.as_str());
        if self::is_block(item) && search.fits(&[&label, title]) {
            search.add("block", item, 0, item.name.clone(), title);
        }
        if let Some(body) = &item.body {
            search.body(item, body);
        }
    }
    search.hits.into_values().flatten().collect()
}

fn is_block(item: &Item) -> bool {
    !matches!(item.kind.as_str(), "alarms")
}

// ---------------------------------------------------------------------------
// The report
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Place {
    pub item: usize,
    pub network: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// `written_twice`, `unused_block`, `unused_db` or `unused_tag`.
    pub kind: &'static str,
    pub text: String,
    pub more: String,
    pub places: Vec<Place>,
}

/// The first part of an operand: `DB` of `"DB".Member`, or the tag itself.
fn first(operand: &str) -> Option<&str> {
    operand.strip_prefix('"')?.split('"').next()
}

/// Names in quotes in a line of SCL or STL.
fn names_in(text: &str) -> impl Iterator<Item = &str> {
    let lines = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or_default());
    lines.flat_map(|l| l.split('"').skip(1).step_by(2))
}

pub fn problems(mirror: &Mirror) -> Vec<Problem> {
    let mut used: HashSet<String> = HashSet::new();
    let mut writers: BTreeMap<&str, Vec<Place>> = BTreeMap::new();
    let mut types: HashSet<String> = HashSet::new();
    for item in mirror.items() {
        let Some(body) = &item.body else { continue };
        for net in logic(body) {
            for part in net.graph.iter().flat_map(|g| &g.parts) {
                let reads = part.reads.values();
                let all = reads.chain(part.writes.values().flatten());
                for operand in all.chain([&part.instance]) {
                    // Also the names in the brackets of an array.
                    used.extend(names_in(operand).map(str::to_lowercase));
                }
                // Only an assignment sets a bit in every scan; S and R share one by intent.
                let bit = part.reads.get("operand").filter(|_| part.name == "Coil");
                if let Some(bit) = bit.filter(|b| b.starts_with('"')) {
                    let place = Place {
                        item: item.id,
                        network: net.network,
                    };
                    writers.entry(bit).or_default().push(place);
                }
            }
            if let Some(text) = net.text {
                used.extend(names_in(text).map(str::to_lowercase));
            }
        }
        for tag in &body.tags {
            // What a panel shows is used, although no block of the program reads it.
            used.extend(first_of_link(&tag.link).map(str::to_lowercase));
            if item.kind == "watch" {
                continue;
            }
        }
        let mut stack: Vec<&Member> = body.sections.iter().flat_map(|s| &s.members).collect();
        while let Some(m) = stack.pop() {
            types.extend(names_in(&m.r#type).map(str::to_lowercase));
            stack.extend(&m.members);
        }
    }
    let called: HashSet<usize> = calls(mirror).iter().map(|c| c.to).collect();
    let mut out = Vec::new();
    for (operand, places) in writers {
        if places.len() > 1 {
            out.push(Problem {
                kind: "written_twice",
                text: operand.to_string(),
                more: String::new(),
                places,
            });
        }
    }
    let instances: HashMap<String, &Item> = mirror
        .items()
        .filter(|i| i.class == "InstanceDB")
        .map(|i| (i.name.to_lowercase(), i))
        .collect();
    let mut add = |kind, item: &Item, text: String, more: &str| {
        out.push(Problem {
            kind,
            text,
            more: more.to_string(),
            places: vec![Place {
                item: item.id,
                network: 0,
            }],
        });
    };
    for item in mirror.items() {
        let name = item.name.to_lowercase();
        let label = format!("{} [{}{}]", item.name, short(&item.class), item.number);
        match (item.kind.as_str(), item.class.as_str()) {
            // An FB inside another one is called by its instance there.
            ("block", "FB" | "FC") if !called.contains(&item.id) && !types.contains(&name) => {
                add("unused_block", item, label, "");
            }
            ("block", "GlobalDB" | "ArrayDB") if !used.contains(&name) => {
                add("unused_db", item, label, "");
            }
            ("block", "InstanceDB") if !used.contains(&name) => {
                let of = instances.get(&name).and_then(|i| i.body.as_ref());
                let of = of.and_then(|b| b.facts.get("InstanceOfName"));
                add("unused_db", item, label, of.map_or("", String::as_str));
            }
            ("tags", _) => {
                for tag in item.body.iter().flat_map(|b| &b.tags) {
                    if !tag.constant && !used.contains(&tag.name.to_lowercase()) {
                        add("unused_tag", item, tag.name.clone(), &tag.address);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The block or tag that a tag of a panel is connected to: `DB.Member` or `"DB".Member`.
fn first_of_link(link: &str) -> Option<&str> {
    match link {
        "" => None,
        link if link.starts_with('"') => first(link),
        link => link.split('.').next(),
    }
}

/// Tags of the panels that show or change an operand of the program.
pub fn on_panels(mirror: &Mirror, wanted: &str) -> Vec<Hit> {
    let plain = |t: &str| t.replace('"', "");
    let wanted = plain(wanted);
    let mut out = Vec::new();
    for panel in &mirror.panels {
        let mut names: HashSet<&str> = HashSet::new();
        for item in &panel.items {
            for tag in item.body.iter().flat_map(|b| &b.tags) {
                if !tag.link.is_empty() && touches(&plain(&tag.link), &wanted) {
                    names.insert(&tag.name);
                    out.push(Hit {
                        kind: "tag",
                        item: item.id,
                        network: 0,
                        text: tag.name.clone(),
                        more: panel.device.clone(),
                    });
                }
            }
        }
        for item in &panel.items {
            for thing in item
                .body
                .iter()
                .flat_map(|b| &b.screen)
                .flat_map(|s| &s.things)
            {
                if thing.tags.iter().any(|t| names.contains(t.as_str())) {
                    out.push(Hit {
                        kind: "screen",
                        item: item.id,
                        network: 0,
                        text: thing.name.clone(),
                        more: panel.device.clone(),
                    });
                }
            }
        }
    }
    out.truncate(1000);
    out
}

/// The network in a place such as `@Main ▶ NW3 (Title)`.
fn network_of(place: &str) -> usize {
    let after = place.split("NW").nth(1).unwrap_or_default();
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or_default()
}

/// Places that only TIA Portal knows, from its cross-references. What was found here
/// anyway is left out.
pub fn references(mirror: &Mirror, wanted: &str) -> Vec<Hit> {
    let plain = |t: &str| t.replace('"', "");
    let Some(table) = mirror.tables.iter().find(|t| t.key == "references") else {
        return Vec::new();
    };
    let own: HashSet<(usize, usize)> = super::refs::uses(mirror, wanted, None)
        .iter()
        .map(|u| (u.item, u.network))
        .collect();
    let wanted = plain(wanted);
    let blocks: HashMap<String, usize> = mirror
        .items()
        .filter(|i| i.kind == "block")
        .map(|i| (i.name.to_lowercase(), i.id))
        .collect();
    let mut out: Vec<Hit> = Vec::new();
    for row in &table.rows {
        let [name, _, inside, place, access, ..] = row.as_slice() else {
            continue;
        };
        if !touches(&plain(name), &wanted) {
            continue;
        }
        let item = blocks.get(&inside.to_lowercase()).copied();
        let item = item.unwrap_or_default();
        let hit = Hit {
            kind: "reference",
            item,
            network: network_of(place),
            text: inside.clone(),
            more: format!("{access} {place}"),
        };
        if !own.contains(&(item, hit.network)) && !out.contains(&hit) {
            out.push(hit);
        }
    }
    out.truncate(1000);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::super::mirror::{Graph, MirrorCpu, Net, Panel, Part, Screen, Section, Tag, Thing};
    use super::*;

    fn item(id: usize, kind: &str, name: &str, class: &str, body: Body) -> Item {
        Item {
            id,
            kind: kind.into(),
            name: name.into(),
            class: class.into(),
            number: u32::try_from(id).unwrap(),
            body: Some(body),
            ..Item::default()
        }
    }

    fn coil(operand: &str) -> Net {
        Net {
            title: "\u{1}en-GB\u{2}Pump\u{1}pl-PL\u{2}Pompa".into(),
            graph: Some(Graph {
                parts: vec![Part {
                    id: 1,
                    name: "Coil".into(),
                    reads: [("operand".to_string(), operand.to_string())].into(),
                    ..Part::default()
                }],
                ..Graph::default()
            }),
            ..Net::default()
        }
    }

    fn tag(name: &str, address: &str, link: &str) -> Tag {
        Tag {
            name: name.into(),
            address: address.into(),
            link: link.into(),
            ..Tag::default()
        }
    }

    fn mirror() -> Mirror {
        let member = |name: &str, comment: &str| Member {
            name: name.into(),
            r#type: "Bool".into(),
            comment: comment.into(),
            ..Member::default()
        };
        let db = Body {
            sections: vec![Section {
                name: "Static".into(),
                members: vec![member("Alarm 1", "Brak oleju"), member("Start", "")],
            }],
            ..Body::default()
        };
        let nets = |networks| Body {
            networks,
            ..Body::default()
        };
        let tags = |tags| Body {
            tags,
            ..Body::default()
        };
        let screen = Body {
            screen: Some(Screen {
                things: vec![Thing {
                    name: "Lampa".into(),
                    tags: vec!["HMI_Alarm".into()],
                    ..Thing::default()
                }],
                ..Screen::default()
            }),
            ..Body::default()
        };
        let main = nets(vec![
            coil("\"M1\""),
            coil("\"M1\""),
            coil("#lokalna"),
            coil("#lokalna"),
        ]);
        Mirror {
            cpus: vec![MirrorCpu {
                items: vec![
                    item(1, "block", "Main", "OB", main),
                    item(2, "block", "Nikt", "FC", nets(vec![])),
                    item(3, "block", "Dane", "GlobalDB", db),
                    item(
                        4,
                        "tags",
                        "Tagi",
                        "",
                        tags(vec![tag("M1", "%M0.1", ""), tag("X9", "%I9.0", "")]),
                    ),
                    item(5, "block", "Puste", "GlobalDB", Body::default()),
                ],
                ..MirrorCpu::default()
            }],
            panels: vec![Panel {
                name: "HMI".into(),
                device: "AS1".into(),
                items: vec![
                    item(
                        6,
                        "hmitags",
                        "Zmienne",
                        "",
                        tags(vec![tag("HMI_Alarm", "", "Dane.Alarm 1")]),
                    ),
                    item(7, "screen", "Start", "", screen),
                ],
            }],
            ..Mirror::default()
        }
    }

    #[test]
    fn everything_is_found_by_its_words() {
        let mirror = mirror();
        let find = |wanted: &str| -> Vec<(&str, usize, String)> {
            let all = search(&mirror, wanted, "pl-PL").into_iter();
            all.map(|h| (h.kind, h.item, h.text)).collect()
        };
        assert_eq!(
            find("olej"),
            [("member", 3, "\"Dane\".\"Alarm 1\"".to_string())]
        );
        // In any language, but shown in the chosen one.
        assert_eq!(find("pump")[0], ("network", 1, "Pompa".to_string()));
        assert_eq!(find("%i9.0"), [("tag", 4, "X9".to_string())]);
        assert_eq!(find("fc2"), [("block", 2, "Nikt".to_string())]);
        assert!(find("lampa").contains(&("screen", 7, "Lampa".to_string())));
        assert!(find("x").is_empty() && find("nie ma tego").is_empty());
    }

    #[test]
    fn the_report_names_what_looks_wrong() {
        let found: Vec<_> = problems(&mirror())
            .into_iter()
            .map(|p| (p.kind, p.text, p.places.len()))
            .collect();
        assert_eq!(
            found,
            [
                // A local bit belongs to each call by itself, so it is no conflict.
                ("written_twice", "\"M1\"".to_string(), 2),
                ("unused_block", "Nikt [FC2]".into(), 1),
                ("unused_tag", "X9".into(), 1),
                // `Dane` is used by the panel only.
                ("unused_db", "Puste [DB5]".into(), 1),
            ]
        );
    }

    #[test]
    fn tia_portal_knows_more_places() {
        let mut mirror = mirror();
        let row = |cells: [&str; 6]| cells.map(String::from).to_vec();
        mirror.tables.push(super::super::mirror::Table {
            key: "references".into(),
            rows: vec![
                row(["M1", "%M0.1", "Main", "@Main ▶ NW1 (Pump)", "Write", ""]),
                row(["M1", "%M0.1", "Main", "@Main ▶ NW7", "Read", ""]),
                row(["M1", "%M0.1", "HMI_1", "Screen", "Read", ""]),
                row(["M10", "%M1.0", "Main", "@Main ▶ NW8", "Read", ""]),
            ],
            ..Default::default()
        });
        let found = references(&mirror, "\"M1\"");
        let short: Vec<_> = found
            .iter()
            .map(|h| (h.item, h.network, h.text.as_str()))
            .collect();
        // The first one is told already, and `M10` is another tag.
        assert_eq!(short, [(1, 7, "Main"), (0, 0, "HMI_1")]);
    }

    #[test]
    fn a_member_leads_to_its_panels() {
        let mirror = mirror();
        let found = on_panels(&mirror, "\"Dane\".\"Alarm 1\"");
        let short: Vec<_> = found.iter().map(|h| (h.kind, h.text.as_str())).collect();
        assert_eq!(short, [("tag", "HMI_Alarm"), ("screen", "Lampa")]);
        assert!(on_panels(&mirror, "\"Dane\".Start").is_empty());
    }
}
