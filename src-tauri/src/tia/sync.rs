//! Two versions of one program, the one here and the one in TIA Portal: what is
//! different, and one program out of both.
//!
//! TIA Portal links by names. So the version from there is first put on the addresses
//! that the same names have here; after that equal networks have equal text.

use super::export::{instance_name, Package};
use super::import::{Imported, FIRST_BIT, FIRST_WORD, LAST_BIT, LAST_WORD};
use super::model::{
    keys, metadata_of, vars_of, Project, StartValue, Unit, UnitKind, Var, DATA_BLOCK,
};
use super::service::networks;
use super::xml::{self, Node};
use crate::plc::compiler::{Address, LadderElement, MemArea};
use crate::plc::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use crate::plc::siemens::{format_siemens, instance_of};
use crate::plc::symbols::{PlcSymbol, SiemensTag};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type Place = (MemArea, u16);
/// `true` for a timer, and its number.
type Instance = (bool, u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Same,
    Changed,
    OnlyHere,
    OnlyTia,
}

/// A block or a tag of either side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub key: String,
    pub name: String,
    /// `OB`, `FC` or `tag`.
    pub kind: &'static str,
    pub state: State,
    pub here: String,
    pub tia: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Here,
    Tia,
}

/// Metadata that belongs to the whole project and not to one block.
const SHARED: [&str; 8] = [
    keys::TIMER,
    keys::COUNTER,
    keys::DATA_BLOCK,
    keys::DB_NUMBER,
    keys::DB_GROUP,
    keys::GROUPS,
    keys::ORDER,
    // Merged one by one, below.
    keys::VAR,
];

fn unit_key(unit: &Unit) -> String {
    match unit.kind {
        UnitKind::Main => "unit:".into(),
        UnitKind::Program => format!("unit:{}", unit.name.to_lowercase()),
    }
}

fn tag_key(tag: &PlcSymbol) -> String {
    format!("tag:{}", tag.name.to_lowercase())
}

fn drop_start(seeds: &mut Vec<StartValue>, place: Place) {
    seeds.retain(|s| (s.area, s.index) != place);
}

/// Whether the tag is a member of a data block of its own, which has no fixed address.
fn is_member(tag: &PlcSymbol) -> bool {
    tag.name.contains('.')
}

fn place(tag: &PlcSymbol) -> Place {
    (tag.area, tag.index)
}

// ---------------------------------------------------------------------------
// Moving a program to other addresses
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Moves {
    places: HashMap<Place, Place>,
    instances: HashMap<Instance, u16>,
}

impl Moves {
    fn address(&self, a: &mut Address) {
        if let Some((timer, number, done)) = instance_of(a) {
            if let Some(to) = self.instances.get(&(timer, number)) {
                let base = if timer {
                    TIMER_HR_BASE
                } else {
                    COUNTER_HR_BASE
                };
                a.index = base + 2 * to + u16::from(done);
            }
        } else if let Some((area, index)) = self.places.get(&(a.area, a.index)) {
            (a.area, a.index) = (*area, *index);
        }
    }

    fn element(&self, e: &mut LadderElement) {
        use LadderElement as E;
        let number = |timer: bool, n: &mut u16| {
            *n = self.instances.get(&(timer, *n)).copied().unwrap_or(*n);
        };
        match e {
            E::ContactNo { address, .. }
            | E::ContactNc { address, .. }
            | E::ContactRising { address, .. }
            | E::ContactFalling { address, .. }
            | E::Coil { address, .. }
            | E::CoilNegated { address, .. }
            | E::CoilSet { address, .. }
            | E::CoilReset { address, .. } => self.address(address),
            E::Ton {
                timer_index,
                done_address,
                ..
            }
            | E::Tof {
                timer_index,
                done_address,
                ..
            } => {
                number(true, timer_index);
                done_address.iter_mut().for_each(|a| self.address(a));
            }
            E::Rto {
                timer_index,
                done_address,
                reset_address,
                ..
            } => {
                number(true, timer_index);
                let all = done_address.iter_mut().chain(reset_address);
                all.for_each(|a| self.address(a));
            }
            E::Ctu {
                counter_index,
                done_address,
                reset_address: input,
                ..
            }
            | E::Ctd {
                counter_index,
                done_address,
                load_address: input,
                ..
            } => {
                number(false, counter_index);
                let all = done_address.iter_mut().chain(input);
                all.for_each(|a| self.address(a));
            }
            E::Math { a, b, dest, .. } => [a, b, dest].into_iter().for_each(|a| self.address(a)),
            E::Move { source, dest, .. } => {
                self.address(source);
                self.address(dest);
            }
            E::Compare { a, b, .. } => {
                self.address(a);
                self.address(b);
            }
            E::Wire { .. } => {}
            E::ParallelGroup { branches, .. } => {
                branches.iter_mut().flatten().for_each(|e| self.element(e));
            }
        }
    }

    fn unit(&self, unit: &mut Unit) {
        for rung in &mut unit.program.rungs {
            let all = rung.or_branches.iter_mut().flatten();
            all.chain(&mut rung.elements).for_each(|e| self.element(e));
        }
    }
}

fn used_places(project: &Project) -> HashSet<Place> {
    let mut used: HashSet<Place> = project.tags.iter().map(place).collect();
    // The addresses that no tag names, for example of a marker.
    let mut look = Look(&mut used);
    let rungs = project.programs.iter().flat_map(|u| &u.program.rungs);
    for rung in rungs {
        for e in super::export::elements(rung) {
            look.element(e);
        }
    }
    used
}

struct Look<'a>(&'a mut HashSet<Place>);

impl Look<'_> {
    fn element(&mut self, e: &LadderElement) {
        // The text names every operand; reading it here again would be a second list.
        let text = serde_json::to_value(e).unwrap_or_default();
        self.value(&text);
    }

    fn value(&mut self, value: &serde_json::Value) {
        if let Ok(a) = serde_json::from_value::<Address>(value.clone()) {
            self.0.insert((a.area, a.index));
            return;
        }
        if let Some(fields) = value.as_object() {
            fields.values().for_each(|v| self.value(v));
        }
    }
}

/// The timers and counters of a block, once for each time that they stand there.
fn instances_of(unit: &Unit) -> Vec<Instance> {
    use LadderElement as E;
    let all = unit.program.rungs.iter().flat_map(super::export::elements);
    all.filter_map(|e| match e {
        E::Ton { timer_index, .. } | E::Tof { timer_index, .. } | E::Rto { timer_index, .. } => {
            Some((true, *timer_index))
        }
        E::Ctu { counter_index, .. } | E::Ctd { counter_index, .. } => {
            Some((false, *counter_index))
        }
        _ => None,
    })
    .collect()
}

/// Names of the instance DBs that a project uses.
fn instance_names(project: &Project) -> BTreeMap<Instance, String> {
    let all = project.programs.iter().flat_map(instances_of);
    let mut names: BTreeMap<Instance, String> = all.map(|i| (i, instance_name(i.0, i.1))).collect();
    for (timer, prefix) in [(true, keys::TIMER), (false, keys::COUNTER)] {
        for (number, name) in metadata_of(project, prefix) {
            if let Ok(number) = number.parse() {
                names.insert((timer, number), name);
            }
        }
    }
    names
}

/// `other` with the addresses and instance numbers that its names have in `base`.
fn on_addresses_of(base: &Project, other: &Project) -> Project {
    let mut out = other.clone();
    let mut moves = Moves::default();
    let known: HashMap<String, Place> = base.tags.iter().map(|t| (tag_key(t), place(t))).collect();
    let mut taken = used_places(base);
    for tag in &mut out.tags {
        let from = place(tag);
        let to = match known.get(&tag_key(tag)) {
            Some(to) => *to,
            None if is_member(tag) && taken.contains(&from) => {
                let free = match tag.area {
                    MemArea::MemoryBit => FIRST_BIT..=LAST_BIT,
                    _ => FIRST_WORD..=LAST_WORD,
                };
                let mut free = free.map(|i| (tag.area, i));
                free.find(|p| !taken.contains(p)).unwrap_or(from)
            }
            None => from,
        };
        taken.insert(to);
        if from != to {
            moves.places.insert(from, to);
        }
        // A PLC tag keeps its own address, so that a change of it can be seen.
        if is_member(tag) {
            (tag.area, tag.index) = to;
        }
    }
    let ours = instance_names(base);
    let numbers: HashMap<(bool, String), u16> = ours
        .iter()
        .map(|((timer, n), name)| ((*timer, name.to_lowercase()), *n))
        .collect();
    let mut busy: BTreeSet<Instance> = ours.keys().copied().collect();
    let mut names = BTreeMap::new();
    for ((timer, number), name) in instance_names(other) {
        let to = match numbers.get(&(timer, name.to_lowercase())) {
            Some(to) => *to,
            None if busy.contains(&(timer, number)) => (0..256)
                .find(|n| !busy.contains(&(timer, *n)))
                .unwrap_or(number),
            None => number,
        };
        busy.insert((timer, to));
        moves.instances.insert((timer, number), to);
        if name != instance_name(timer, to) {
            let prefix = if timer { keys::TIMER } else { keys::COUNTER };
            names.insert(format!("{prefix}{to}"), name);
        }
    }
    for unit in &mut out.programs {
        moves.unit(unit);
        let metadata = &mut unit.program.metadata;
        metadata.retain(|k, _| !k.starts_with(keys::TIMER) && !k.starts_with(keys::COUNTER));
        if unit.kind == UnitKind::Main {
            metadata.append(&mut names);
        }
    }
    let member_places: HashMap<Place, Place> = other
        .tags
        .iter()
        .zip(&out.tags)
        .filter(|(before, _)| is_member(before))
        .map(|(before, after)| (place(before), place(after)))
        .collect();
    for seed in &mut out.seeds {
        if let Some(to) = member_places.get(&(seed.area, seed.index)) {
            (seed.area, seed.index) = *to;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// What is different
// ---------------------------------------------------------------------------

/// XML of a network with its numbers in the order in which they come: TIA Portal
/// numbers the parts anew with every import.
fn numbered_anew(text: &str) -> String {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut out = String::with_capacity(text.len());
    let mut parts = text.split("UId=\"");
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let (number, rest) = part.split_once('"').unwrap_or((part, ""));
        let next = seen.len();
        let number = *seen.entry(number).or_insert(next);
        out.push_str(&format!("UId=\"{number}\"{rest}"));
    }
    out
}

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

fn start_of(project: &Project, tag: &PlcSymbol) -> u16 {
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
    key: String,
    name: String,
    text: String,
    comment: String,
}

impl Entry {
    fn same(&self, other: &Entry) -> bool {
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
fn var_key(project: &Project, name: &str) -> String {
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
fn plain_start(text: &str) -> String {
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

fn rows(here: &Project, tia: &Project) -> Vec<Row> {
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

// ---------------------------------------------------------------------------
// One program out of both
// ---------------------------------------------------------------------------

/// Everything of both sides. Where both have something else, `choices` names the side
/// by the key of the row. `stamp` makes the ids of what comes from TIA Portal new.
pub fn merge(
    here: &Project,
    tia: &Project,
    choices: &BTreeMap<String, Side>,
    stamp: &str,
) -> Result<Project, String> {
    let tia = on_addresses_of(here, tia);
    let mut from_tia = HashSet::new();
    for row in rows(here, &tia) {
        let side = match row.state {
            State::Same | State::OnlyHere => Side::Here,
            State::OnlyTia => Side::Tia,
            State::Changed => *choices
                .get(&row.key)
                .ok_or_else(|| format!("choose a version of {}", row.name))?,
        };
        if side == Side::Tia {
            from_tia.insert(row.key);
        }
    }

    // Tags first: a tag that moved in TIA Portal takes its uses along.
    let mut moves = Moves::default();
    let (mut tags, mut seeds) = (Vec::new(), here.seeds.clone());
    let seed = |seeds: &mut Vec<StartValue>, tag: &PlcSymbol, old: Option<Place>| {
        old.into_iter()
            .chain([place(tag)])
            .for_each(|p| drop_start(seeds, p));
        let value = start_of(&tia, tag);
        if value != 0 && (is_member(tag) || tag.area == MemArea::Holding) {
            seeds.push(StartValue {
                area: tag.area,
                index: tag.index,
                value,
            });
        }
    };
    let (ours, theirs) = (vars_of(here), vars_of(&tia));
    let their_vars: HashSet<String> = theirs.keys().map(|n| var_key(&tia, n)).collect();
    let our_vars: HashSet<String> = ours.keys().map(|n| var_key(here, n)).collect();
    for tag in &here.tags {
        let other = tia.tags.iter().find(|t| tag_key(t) == tag_key(tag));
        let key = tag_key(tag);
        if other.is_none() && from_tia.contains(&key) && their_vars.contains(&key) {
            // It has a type now that the simulator does not calculate.
            drop_start(&mut seeds, place(tag));
            continue;
        }
        let mut kept = tag.clone();
        if let Some(other) = other {
            if from_tia.contains(&tag_key(tag)) {
                kept = PlcSymbol {
                    id: tag.id.clone(),
                    ..other.clone()
                };
                seed(&mut seeds, &kept, Some(place(tag)));
                if place(tag) != place(&kept) {
                    moves.places.insert(place(tag), place(&kept));
                }
            }
            let comment = if kept.comment.trim().is_empty() {
                [&tag.comment, &other.comment]
                    .into_iter()
                    .find(|c| !c.trim().is_empty())
            } else {
                None
            };
            if let Some(comment) = comment {
                kept.comment = comment.clone();
            }
        }
        tags.push(kept);
    }
    for (i, tag) in tia.tags.iter().enumerate() {
        if here.tags.iter().any(|t| tag_key(t) == tag_key(tag)) {
            continue;
        }
        let key = tag_key(tag);
        if our_vars.contains(&key) && !from_tia.contains(&key) {
            continue;
        }
        seed(&mut seeds, tag, None);
        tags.push(PlcSymbol {
            id: format!("tia_{stamp}_{i}"),
            ..tag.clone()
        });
    }
    for tag in &mut tags {
        if is_member(tag) {
            tag.address_display = tag.name.clone();
            continue;
        }
        tag.address_display = format_siemens(&Address {
            area: tag.area,
            index: tag.index,
            bit: None,
        });
    }

    let mut vars: BTreeMap<String, Var> = BTreeMap::new();
    let mut listed = HashSet::new();
    for (name, var) in ours {
        let key = var_key(here, &name);
        let other = theirs
            .iter()
            .find(|(n, _)| var_key(&tia, n) == key)
            .map(|(_, v)| v);
        let kept = match (from_tia.contains(&key), other) {
            (true, other) => other.map(|o| (o, &var)),
            (false, other) => Some((&var, other.unwrap_or(&var))),
        };
        if let Some((kept, other)) = kept {
            let mut kept = kept.clone();
            if kept.comment.trim().is_empty() {
                kept.comment = other.comment.clone();
            }
            vars.insert(name, kept);
        }
        listed.insert(key);
    }
    let here_tags: HashSet<String> = here.tags.iter().map(tag_key).collect();
    for (name, var) in theirs {
        let key = var_key(&tia, &name);
        let ours = listed.contains(&key) || here_tags.contains(&key) && !from_tia.contains(&key);
        if !ours {
            vars.insert(name, var);
        }
    }

    // Blocks: the ids of this side stay, so that open editors find their program.
    let mut ids: HashMap<String, String> = here
        .programs
        .iter()
        .map(|u| (unit_key(u), u.id.clone()))
        .collect();
    for (i, unit) in tia.programs.iter().enumerate() {
        let fresh = || format!("tia_{stamp}_fc{i}");
        ids.entry(unit_key(unit)).or_insert_with(fresh);
    }
    let mut programs = Vec::new();
    for unit in &here.programs {
        let key = unit_key(unit);
        let other = tia.programs.iter().find(|u| unit_key(u) == key);
        match other.filter(|_| from_tia.contains(&key)) {
            Some(other) => {
                let mut taken = with_new_ids(other, &tia, &ids, stamp);
                taken.name = unit.name.clone();
                programs.push(taken);
            }
            None => programs.push(unit.clone()),
        }
    }
    for unit in &tia.programs {
        if !here.programs.iter().any(|u| unit_key(u) == unit_key(unit)) {
            programs.push(with_new_ids(unit, &tia, &ids, stamp));
        }
    }

    part_instances(&mut programs, &from_tia);

    // What belongs to the whole project stands in the main program.
    let shared = |project: &Project| -> BTreeMap<String, String> {
        SHARED
            .into_iter()
            .flat_map(|prefix| {
                let all = metadata_of(project, prefix).into_iter();
                all.map(move |(key, value)| (format!("{prefix}{key}"), value))
            })
            .collect()
    };
    let mut common = shared(here);
    let folders = [common.get(keys::GROUPS), shared(&tia).get(keys::GROUPS)]
        .into_iter()
        .flatten()
        .flat_map(|g| g.lines().map(String::from))
        .collect::<BTreeSet<String>>();
    common.extend(shared(&tia));
    common.retain(|key, _| !key.starts_with(keys::VAR));
    for (name, var) in &vars {
        let text = serde_json::to_string(var).map_err(|e| e.to_string())?;
        common.insert(format!("{}{name}", keys::VAR), text);
    }
    if !folders.is_empty() {
        let folders: Vec<String> = folders.into_iter().collect();
        common.insert(keys::GROUPS.into(), folders.join("\n"));
    }
    for unit in &mut programs {
        moves.unit(unit);
        let metadata = &mut unit.program.metadata;
        metadata.retain(|key, _| !SHARED.iter().any(|prefix| key.starts_with(prefix)));
        if unit.kind == UnitKind::Main {
            metadata.append(&mut common);
        }
    }
    Ok(Project {
        id: String::new(),
        name: here.name.clone(),
        programs,
        tags,
        seeds,
    })
}

/// Both sides may have made a new timer, and both took the first free name for it. The
/// one from here gets another number, because TIA Portal has a DB for its own already.
fn part_instances(programs: &mut [Unit], from_tia: &HashSet<String>) {
    let of_tia = |u: &Unit| from_tia.contains(&unit_key(u));
    let theirs: HashSet<Instance> = programs
        .iter()
        .filter(|u| of_tia(u))
        .flat_map(instances_of)
        .collect();
    let mut taken: HashSet<Instance> = programs.iter().flat_map(instances_of).collect();
    let mut moves = Moves::default();
    for unit in programs.iter().filter(|u| !of_tia(u)) {
        for (timer, number) in instances_of(unit) {
            let free = (0..256).find(|n| !taken.contains(&(timer, *n)));
            let known = moves.instances.contains_key(&(timer, number));
            if let Some(free) = free.filter(|_| theirs.contains(&(timer, number)) && !known) {
                taken.insert((timer, free));
                moves.instances.insert((timer, number), free);
            }
        }
    }
    let ours = programs
        .iter_mut()
        .filter(|u| !from_tia.contains(&unit_key(u)));
    ours.for_each(|unit| moves.unit(unit));
}

/// A block of TIA Portal with ids that nothing here has, and calls of the blocks here.
fn with_new_ids(unit: &Unit, tia: &Project, ids: &HashMap<String, String>, stamp: &str) -> Unit {
    let mut unit = unit.clone();
    let own = ids.get(&unit_key(&unit)).cloned().unwrap_or_default();
    let of_callee = |old: &str| {
        let callee = tia.programs.iter().find(|u| u.id == old);
        callee.and_then(|u| ids.get(&unit_key(u))).cloned()
    };
    let mut rungs = HashMap::new();
    let mut count = 0;
    for (i, rung) in unit.program.rungs.iter_mut().enumerate() {
        let id = format!("{own}_{stamp}_{}", i + 1);
        rungs.insert(std::mem::replace(&mut rung.id, id.clone()), id.clone());
        let all = rung.or_branches.iter_mut().flatten();
        all.chain(&mut rung.elements)
            .for_each(|e| new_id(e, &id, &mut count));
    }
    let metadata = std::mem::take(&mut unit.program.metadata);
    for (key, value) in metadata {
        let moved = if let Some(rung) = key.strip_prefix(keys::NETWORK) {
            let rung = rungs.get(rung);
            rung.map(|rung| (format!("{}{rung}", keys::NETWORK), value))
        } else if let Some(callee) = key.strip_prefix(keys::CALL_AT) {
            let callee = of_callee(callee).zip(rungs.get(&value));
            callee.map(|(callee, rung)| (format!("{}{callee}", keys::CALL_AT), rung.clone()))
        } else {
            Some((key, value))
        };
        unit.program.metadata.extend(moved);
    }
    unit.calls = unit.calls.iter().filter_map(|id| of_callee(id)).collect();
    unit.id = own;
    unit
}

fn new_id(e: &mut LadderElement, prefix: &str, count: &mut usize) {
    use LadderElement as E;
    *count += 1;
    let fresh = format!("{prefix}_e{count}");
    match e {
        E::ContactNo { id, .. }
        | E::ContactNc { id, .. }
        | E::ContactRising { id, .. }
        | E::ContactFalling { id, .. }
        | E::Coil { id, .. }
        | E::CoilNegated { id, .. }
        | E::CoilSet { id, .. }
        | E::CoilReset { id, .. }
        | E::Ton { id, .. }
        | E::Tof { id, .. }
        | E::Rto { id, .. }
        | E::Ctu { id, .. }
        | E::Ctd { id, .. }
        | E::Math { id, .. }
        | E::Move { id, .. }
        | E::Compare { id, .. }
        | E::Wire { id } => *id = fresh,
        E::ParallelGroup { id, branches } => {
            *id = fresh;
            let all = branches.iter_mut().flatten();
            all.for_each(|e| new_id(e, prefix, count));
        }
    }
}

// ---------------------------------------------------------------------------
// What a transfer can leave alone
// ---------------------------------------------------------------------------

/// Names of the blocks of a package, in small letters, that TIA Portal already has
/// just so. Replacing them would only make other blocks inconsistent for a moment.
pub fn already_there(project: &Project, package: &Package, tia: &Imported) -> HashSet<String> {
    let mut same: HashSet<String> = differences(project, &tia.project)
        .into_iter()
        .filter(|row| row.kind != "tag" && row.state == State::Same)
        .map(|row| row.name.to_lowercase())
        .collect();
    for block in &package.blocks {
        let name = block.name.to_lowercase();
        let Some(there) = tia.data_blocks.get(&name) else {
            continue;
        };
        let (new, old) = (members(&block.xml), members(there));
        // More members at the end harm nothing: TIA Portal has them from before.
        if old.starts_with(&new) && (!new.is_empty() || old.is_empty()) {
            same.insert(name);
        }
    }
    same
}

/// Whether the parts of a member of this type have start values that only TIA Portal shows.
fn has_parts(kind: &str) -> bool {
    let kind = kind.to_lowercase();
    ["array", "\"", "iec_", "t", "ct"]
        .iter()
        .any(|start| kind.starts_with(start))
        && kind != "time"
        && kind != "time_of_day"
}

/// The start values of array elements are typed in TIA Portal, so a block that replaces
/// the one there takes them over.
pub fn keep_values(package: &mut Package, tia: &Imported) {
    fn values(node: &Node) -> impl Iterator<Item = &Node> {
        let own = ["AttributeList", "Comment", "StartValue"];
        let all = node.children.iter();
        all.filter(move |c| !own.contains(&c.name.as_str()))
    }
    fn take(new: &mut Node, old: &Node) -> bool {
        let mut any = false;
        for member in &mut new.children {
            if member.name != "Member" {
                // Down to the section with the members.
                if let Some(there) = old.child(&member.name) {
                    any |= take(member, there);
                }
                continue;
            }
            let name = member.attr("Name").unwrap_or_default().to_lowercase();
            let kind = member.attr("Datatype").unwrap_or_default().to_lowercase();
            let same = |m: &&Node| {
                m.attr("Name").unwrap_or_default().to_lowercase() == name
                    && m.attr("Datatype").unwrap_or_default().to_lowercase() == kind
            };
            let Some(there) = old.all("Member").find(same) else {
                continue;
            };
            if kind == "struct" {
                any |= take(member, there);
            } else if has_parts(&kind)
                && values(there).next().is_some()
                && !values(member).eq(values(there))
            {
                let theirs: Vec<Node> = values(there).cloned().collect();
                let ours: Vec<Node> = values(member).cloned().collect();
                member.children.retain(|c| !ours.contains(c));
                member.children.extend(theirs);
                any = true;
            }
        }
        any
    }
    for block in &mut package.blocks {
        let there = tia.data_blocks.get(&block.name.to_lowercase());
        let (Some(there), Ok(mut new)) = (there, xml::parse(&block.xml)) else {
            continue;
        };
        let Ok(there) = xml::parse(there) else {
            continue;
        };
        let changed = new
            .children
            .iter_mut()
            .find(|n| n.name == there.name)
            .is_some_and(|node| take(node, &there));
        if changed {
            block.xml = format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{}",
                new.write()
            );
        }
    }
}

/// Path, type, start value and what else is unusual of the members of a data block.
fn members(block: &str) -> Vec<[String; 4]> {
    fn add(node: &Node, path: &str, out: &mut Vec<[String; 4]>) {
        for child in &node.children {
            if child.name != "Member" {
                add(child, path, out);
                continue;
            }
            let path = format!("{path}.{}", child.attr("Name").unwrap_or_default());
            let kind = child.attr("Datatype").unwrap_or_default().to_lowercase();
            let start = child.child("StartValue").map_or("", |v| v.text.trim());
            // TIA Portal writes the default value or leaves it out.
            let start = plain_start(start);
            out.push([
                path.to_lowercase(),
                kind,
                start,
                format!("{:?}", super::import::access_of(child)),
            ]);
            // The parts of a timer or an array come with its type.
            if child.attr("Datatype") == Some("Struct") {
                add(child, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(root) = xml::parse(block) {
        add(&root, "", &mut out);
    }
    out
}
