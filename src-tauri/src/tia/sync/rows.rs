//! Both sides in one table of differences.

use super::*;

/// Everything of a block that both sides have.
fn content(project: &Project, unit: &Unit) -> Vec<String> {
    let metadata = &unit.program.metadata;
    let name = |id: &String| {
        let callee = project.programs.iter().find(|u| u.id == *id);
        callee.map_or(String::new(), |u| u.name.to_lowercase())
    };
    let kept = |id: &str| metadata.get(&format!("{}{id}", keys::NETWORK));
    let rungs: Vec<_> = unit
        .program
        .rungs
        .iter()
        .filter(|r| r.enabled || kept(&r.id).is_some())
        .collect();
    let mut lines = Vec::new();
    for (rung, text) in rungs.iter().zip(networks(unit)) {
        for callee in &unit.calls {
            if metadata.get(&format!("{}{callee}", keys::CALL_AT)) == Some(&rung.id) {
                lines.push(format!("call {}", name(callee)));
            }
        }
        lines.push(rung.comment.trim().to_string());
        lines.push(match kept(&rung.id).filter(|_| !rung.enabled) {
            Some(xml) => numbered_anew(xml),
            None => text,
        });
    }
    let placed = |callee: &&String| {
        let at = metadata.get(&format!("{}{callee}", keys::CALL_AT));
        at.is_some_and(|at| rungs.iter().any(|r| r.id == *at))
    };
    let last = unit.calls.iter().filter(|c| !placed(c));
    lines.extend(last.map(|c| format!("call {}", name(c))));
    lines.extend(metadata.get(keys::INTERFACE).cloned());
    lines
}

fn describe(unit: &Unit) -> String {
    let shown = networks(unit).len();
    format!("networks: {shown}, calls: {}", unit.calls.len())
}

pub(super) fn start_of(project: &Project, tag: &PlcSymbol) -> u16 {
    let mut seeds = project.seeds.iter();
    let found = seeds.find(|s| (s.area, s.index) == place(tag));
    found.map_or(0, |s| s.value)
}

/// What TIA Portal keeps of a tag, as text.
fn tag_text(project: &Project, tag: &PlcSymbol) -> String {
    let kind = serde_json::to_value(tag.data_type).unwrap_or_default();
    let kind = kind.as_str().unwrap_or_default().replace('_', "");
    let a = Address {
        area: tag.area,
        index: tag.index,
        bit: None,
        high: None,
    };
    let mut text = match is_member(tag) {
        true => kind,
        false => format!("{} {kind}", format_siemens(&a)),
    };
    let more = tag.siemens.clone().unwrap_or_default();
    // Only data blocks have start values.
    if is_member(tag) || tag.area == MemArea::Holding {
        text.push_str(&format!(" = {}", start_of(project, tag)));
        if more.retain {
            text.push_str(" · Retain");
        }
        if more.setpoint {
            text.push_str(" · Setpoint");
        }
    }
    text + &access_text(&more)
}

fn access_text(more: &SiemensTag) -> String {
    let access = [
        (more.accessible, "accessible"),
        (more.writable, "writable"),
        (more.visible, "visible"),
    ];
    let not = access.iter().filter(|(yes, _)| !yes);
    not.map(|(_, name)| format!(" · not {name}")).collect()
}

/// A tag or a declared member, as the two sides are compared.
struct Entry {
    pub(super) key: String,
    pub(super) name: String,
    pub(super) text: String,
    pub(super) comment: String,
}
impl Entry {
    pub(super) fn same(&self, other: &Entry) -> bool {
        // A comment that only one side has is no conflict.
        let comments = [self.comment.trim(), other.comment.trim()];
        self.text == other.text && (comments.contains(&"") || comments[0] == comments[1])
    }

    fn shown(&self) -> String {
        match self.comment.trim() {
            "" => self.text.clone(),
            comment => format!("{} · {comment}", self.text),
        }
    }
}

/// The key of a declared member: the one that it would have as a tag, because a change
/// of the type in TIA Portal can make one out of the other.
pub(super) fn var_key(project: &Project, name: &str) -> String {
    let full = format!("tag:{}", name.to_lowercase());
    let Some(own) = name.strip_prefix(&format!("{DATA_BLOCK}.")) else {
        return full;
    };
    let key = format!("tag:{}", own.to_lowercase());
    let other = |t: &PlcSymbol| tag_key(t) == key && t.area != MemArea::Holding;
    match project.tags.iter().any(other) {
        true => full,
        false => key,
    }
}

fn entries(project: &Project) -> Vec<Entry> {
    let tags = project.tags.iter().map(|tag| Entry {
        key: tag_key(tag),
        name: tag.name.clone(),
        text: tag_text(project, tag),
        comment: tag.comment.clone(),
    });
    let vars = vars_of(project).into_iter().map(|(name, var)| Entry {
        key: var_key(project, &name),
        text: var_text(&var),
        name,
        comment: var.comment,
    });
    tags.chain(vars).collect()
}

/// Without the values that TIA Portal writes or leaves out as it likes.
pub(super) fn plain_start(text: &str) -> String {
    let text = text.trim().to_lowercase();
    let value = text.rsplit('#').next().unwrap_or_default();
    let zero = value.chars().all(|c| "0._:".contains(c))
        || ["false", "0ms", "0s", "0ns", "''"].contains(&value);
    if zero {
        String::new()
    } else {
        text
    }
}

fn var_text(var: &Var) -> String {
    let mut text = var.r#type.clone();
    let start = plain_start(&var.start);
    if !start.is_empty() {
        text.push_str(&format!(" = {}", var.start.trim()));
    }
    let more = var.siemens.clone().unwrap_or_default();
    if more.retain {
        text.push_str(" · Retain");
    }
    if more.setpoint {
        text.push_str(" · Setpoint");
    }
    text + &access_text(&more)
}

pub fn differences(here: &Project, tia: &Project) -> Vec<Row> {
    let tia = on_addresses_of(here, tia);
    rows(here, &tia)
}

pub(super) fn rows(here: &Project, tia: &Project) -> Vec<Row> {
    let mut rows = Vec::new();
    let state = |same: Option<bool>, only: State| match same {
        None => only,
        Some(true) => State::Same,
        Some(false) => State::Changed,
    };
    let kind = |u: &Unit| if u.kind == UnitKind::Main { "OB" } else { "FC" };
    for unit in &here.programs {
        let other = tia.programs.iter().find(|u| unit_key(u) == unit_key(unit));
        let same = other.map(|o| content(here, unit) == content(tia, o));
        rows.push(Row {
            key: unit_key(unit),
            name: unit.name.clone(),
            kind: kind(unit),
            state: state(same, State::OnlyHere),
            here: describe(unit),
            tia: other.map(describe).unwrap_or_default(),
        });
    }
    let (ours, theirs) = (entries(here), entries(tia));
    for entry in &ours {
        let other = theirs.iter().find(|e| e.key == entry.key);
        let same = other.map(|o| entry.same(o));
        rows.push(Row {
            key: entry.key.clone(),
            name: entry.name.clone(),
            kind: "tag",
            state: state(same, State::OnlyHere),
            here: entry.shown(),
            tia: other.map(Entry::shown).unwrap_or_default(),
        });
    }
    let known: HashSet<String> = rows.iter().map(|r| r.key.clone()).collect();
    for unit in tia
        .programs
        .iter()
        .filter(|u| !known.contains(&unit_key(u)))
    {
        rows.push(Row {
            key: unit_key(unit),
            name: unit.name.clone(),
            kind: kind(unit),
            state: State::OnlyTia,
            here: String::new(),
            tia: describe(unit),
        });
    }
    for entry in theirs.iter().filter(|e| !known.contains(&e.key)) {
        rows.push(Row {
            key: entry.key.clone(),
            name: entry.name.clone(),
            kind: "tag",
            state: State::OnlyTia,
            here: String::new(),
            tia: entry.shown(),
        });
    }
    rows
}

/// Stands for exactly this program in TIA Portal.
pub fn fingerprint(tia: &Project) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for unit in &tia.programs {
        hash.update(format!("{}{:?}", unit_key(unit), content(tia, unit)));
    }
    for tag in &tia.tags {
        hash.update(format!("{}{}{}", tag.name, tag_text(tia, tag), tag.comment));
    }
    hex::encode(hash.finalize())
}
