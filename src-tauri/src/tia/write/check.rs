//! Reads what was written, and says where it is not what the editor shows.

use super::sequence::ways;
use super::*;
use std::collections::BTreeSet;

type End = (u32, String);

/// A network without what says nothing: open pins and the order of wires.
fn same_graph(a: &Graph, b: &Graph) -> bool {
    let wires = |g: &Graph| -> BTreeSet<(End, End)> {
        let all = g.wires.iter().cloned();
        all.map(|(a, out, b, into)| ((a, out), (b, into))).collect()
    };
    let parts = |g: &Graph| -> Vec<Part> {
        let all = g.parts.iter().cloned().map(|mut p| {
            p.open.clear();
            p.negated.sort();
            p.choices.sort();
            p.writes.values_mut().for_each(|w| w.sort());
            p.reads.values_mut().for_each(|r| *r = r.trim().to_string());
            p
        });
        let mut all: Vec<Part> = all.collect();
        all.sort_by_key(|p| p.id);
        all
    };
    wires(a) == wires(b) && parts(a) == parts(b) && a.labels == b.labels
}

/// Words with one blank between them; what is in quotes counts as it is.
fn words(text: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    for c in text.chars() {
        match (quote, c) {
            (Some(q), c) if q == c => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if c.is_whitespace() => {
                if !out.ends_with([' ', '\n']) {
                    out.push(if c == '\n' { '\n' } else { ' ' });
                }
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out.trim().to_string()
}

/// STL has fixed columns, big letters for its instructions and no quotes at a called block.
fn columns(text: &str) -> String {
    words(text)
        .replace([' ', '\n', ',', '"'], "")
        .to_uppercase()
}

fn same_net(a: &Net, b: &Net) -> bool {
    let empty = Graph::default();
    let graphs = same_graph(
        a.graph.as_ref().unwrap_or(&empty),
        b.graph.as_ref().unwrap_or(&empty),
    );
    let (one, two) = (
        a.text.as_deref().unwrap_or_default(),
        b.text.as_deref().unwrap_or_default(),
    );
    let texts = match a.language.as_str() {
        l if l.contains("STL") => columns(one) == columns(two),
        _ => words(&one.replace('\t', "    ")) == words(two),
    };
    graphs && texts && a.language == b.language
}

/// The languages can stand in another order, and be one text when all say the same.
fn same_text(a: &str, b: &str) -> bool {
    fn languages(text: &str) -> Vec<(&str, &str)> {
        let all = text.split('\u{1}').filter_map(|p| p.split_once('\u{2}'));
        let mut all: Vec<_> = all.map(|(c, t)| (c, t.trim())).collect();
        all.retain(|(_, t)| !t.is_empty());
        all.sort_unstable();
        match all.first() {
            Some((_, first)) if all.iter().all(|(_, t)| t == first) => vec![("", first)],
            Some(_) => all,
            None => vec![(
                "",
                text.trim_matches(['\u{1}', '\u{2}', ' ', '\n', '\t', '\r']),
            )],
        }
    }
    languages(a) == languages(b)
}

impl Pen<'_> {
    fn same_members(&self, new: &[Member], read: &[Member]) -> Option<String> {
        if new.len() != read.len() {
            return Some("the number of members".into());
        }
        for (a, b) in new.iter().zip(read) {
            let sorted = |m: &Member| m.no.chars().collect::<BTreeSet<_>>();
            let own = a.name == b.name
                && a.r#type == b.r#type
                && a.start.trim() == b.start
                && same_text(&a.comment, &b.comment)
                && a.retain == b.retain
                && a.setpoint == b.setpoint
                && sorted(a) == sorted(b)
                && a.elements == b.elements;
            if !own {
                return Some(a.name.clone());
            }
            // A new member of a data type has its parts from there.
            if b.members.is_empty() && self.is_plain(a) {
                continue;
            }
            if let Some(inner) = self.same_members(&a.members, &b.members) {
                return Some(format!("{}.{inner}", a.name));
            }
        }
        None
    }

    fn same_sequence(new: &Sequence, read: &Sequence, wrong: &mut Vec<String>) {
        let nets = |a: &[Net], b: &[Net]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_net(a, b))
        };
        if !nets(&new.before, &read.before) || !nets(&new.after, &read.after) {
            wrong.push("the permanent instructions".into());
        }
        // Without anything the coil stands there alone.
        let bare = |g: &Graph| {
            g.parts.len() <= 1 && g.wires.is_empty() && {
                g.parts
                    .iter()
                    .all(|p| p.reads.is_empty() && p.name.ends_with("Coil"))
            }
        };
        let same = |a: &Graph, b: &Graph| (bare(a) && bare(b)) || same_graph(a, b);
        for (a, b) in new.steps.iter().zip(&read.steps) {
            let actions = |s: &Step| -> Vec<(String, String)> {
                let all = s.actions.iter();
                all.map(|(h, t)| {
                    let words: Vec<&str> = h.split_whitespace().collect();
                    let text = t.trim().trim_end_matches(';');
                    (
                        words.join(" ").to_uppercase(),
                        self::words(text).replace([' ', '#'], ""),
                    )
                })
                .collect()
            };
            let head = |(h, t): (String, String)| {
                let event = h.replace("-(C)-", "").trim().len() == 2 && h.ends_with(['0', '1']);
                (
                    if event || h.is_empty() {
                        format!("{h} N").trim().into()
                    } else {
                        h
                    },
                    t,
                )
            };
            let empty = Graph::default();
            let condition = |s: &Step, kind: &str| {
                let found = s.conditions.iter().find(|(k, _)| k == kind);
                found.map_or(empty.clone(), |(_, g)| g.clone())
            };
            let conditions = ["Supervision", "Interlock"]
                .iter()
                .all(|k| same(&condition(a, k), &condition(b, k)));
            let told = |s: &Step| actions(s).into_iter().map(head).collect::<Vec<_>>();
            if (a.number, &a.name, a.init) != (b.number, &b.name, b.init)
                || told(a) != told(b)
                || !conditions
            {
                wrong.push(format!("step {}", a.name));
            }
        }
        for (a, b) in new.transitions.iter().zip(&read.transitions) {
            let empty = Graph::default();
            let of = |t: &Transition| t.graph.clone().unwrap_or_else(|| empty.clone());
            let head = (a.number, &a.name, &a.language) == (b.number, &b.name, &b.language);
            if !head || !same(&of(a), &of(b)) {
                wrong.push(format!("transition {}", a.name));
            }
        }
        let sizes = |s: &Sequence| (s.steps.len(), s.transitions.len());
        if sizes(new) != sizes(read) || ways(new) != ways(read) {
            wrong.push("the connections of the sequence".into());
        }
    }

    /// Where the file says something else than the editor.
    pub(super) fn differences(&self, read: &Body) -> Vec<String> {
        let new = self.body;
        let mut wrong = Vec::new();
        if !same_text(&new.title, &read.title) || !same_text(&new.comment, &read.comment) {
            wrong.push("the title or comment of the block".to_string());
        }
        for (key, value) in &new.facts {
            if read.facts.get(key).is_none_or(|v| v != value) && !value.is_empty() {
                wrong.push(format!("{key} of the block"));
            }
        }
        for section in &new.sections {
            let there = read.sections.iter().find(|s| s.name == section.name);
            let there = there.map_or(&[][..], |s| &s.members);
            if let Some(name) = self.same_members(&section.members, there) {
                wrong.push(format!("the interface, {}: {name}", section.name));
            }
        }
        if new.networks.len() != read.networks.len() {
            wrong.push("the number of networks".into());
        }
        for (i, (a, b)) in new.networks.iter().zip(&read.networks).enumerate() {
            let heads = same_text(&a.title, &b.title) && same_text(&a.comment, &b.comment);
            if !heads || !same_net(a, b) {
                wrong.push(format!("network {}", i + 1));
            }
        }
        if let Some(sequence) = &new.sequence {
            let empty = Sequence::default();
            let there = read.sequence.as_ref().unwrap_or(&empty);
            Self::same_sequence(sequence, there, &mut wrong);
        }
        wrong
    }
}

/// Whether two states of a block say the same.
pub fn same(a: &Body, b: &Body, around: &Around) -> bool {
    Pen::new(around, a, None).differences(b).is_empty()
}
