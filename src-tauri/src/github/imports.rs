//! Joining the imports from TIA Portal of two versions, block by block. Without it one side would have to give up
//! all its blocks when both have changed some, also different ones.

use super::blocks::plain;
use super::project::{Area, Join};
use crate::files::{IMPORT, MIRROR};
use crate::tia::mirror::{short, Item, Mirror, MirrorCpu, Panel};
use crate::tia::service;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// What a block is compared by. A block and a data type cannot have the same name, so they are one group.
fn key(item: &Item) -> (String, String) {
    let group = match item.kind.as_str() {
        "block" | "type" => "code",
        other => other,
    };
    (group.to_string(), item.name.to_lowercase())
}

type Named<'a> = HashMap<(String, String), &'a Item>;

fn named(items: &[Item]) -> Named<'_> {
    items.iter().map(|i| (key(i), i)).collect()
}

fn as_json(item: Option<&&Item>) -> Option<Value> {
    // Something that cannot be written is told apart from everything else, so it becomes a question.
    item.map(|i| serde_json::to_value(plain(i)).unwrap_or_else(|e| json!(e.to_string())))
}

struct Numbers {
    next_id: usize,
}

impl Numbers {
    /// The items of one CPU or panel. Ours keep their places; what is new on the other side comes last.
    fn items(
        &mut self,
        owner: &str,
        [base, ours, theirs]: [&[Item]; 3],
        join: &mut Join,
        renamed: &mut Vec<String>,
    ) -> Vec<Item> {
        let [was, mine, other] = [named(base), named(ours), named(theirs)];
        let mut out = Vec::new();
        for item in ours {
            let place = key(item);
            let there = other.get(&place);
            let three = [
                as_json(was.get(&place)),
                as_json(Some(&item)),
                as_json(there),
            ];
            let Some(chosen) = choose(owner, item, three, join) else {
                continue;
            };
            match (chosen, there) {
                (Side::Theirs, Some(there)) => out.push(Item {
                    id: item.id,
                    ..(*there).clone()
                }),
                _ => out.push(item.clone()),
            }
        }
        for item in theirs.iter().filter(|i| !mine.contains_key(&key(i))) {
            let three = [as_json(was.get(&key(item))), None, as_json(Some(&item))];
            if choose(owner, item, three, join).is_none() {
                continue;
            }
            let mut item = Item {
                id: self.next_id,
                ..item.clone()
            };
            self.next_id += 1;
            free_number(&mut item, &out, renamed);
            out.push(item);
        }
        out
    }
}

enum Side {
    Ours,
    Theirs,
}

/// Which side counts. `None` when the block is gone.
fn choose(owner: &str, item: &Item, three: [Option<Value>; 3], join: &mut Join) -> Option<Side> {
    let (group, name) = key(item);
    let [base, ours, theirs] = &three;
    let value = join.one(
        format!("{IMPORT}/{owner}/{group}/{name}"),
        Area::Block,
        &item.name,
        [base.as_ref(), ours.as_ref(), theirs.as_ref()],
    )?;
    Some(match ours.as_ref() == Some(&value) {
        true => Side::Ours,
        false => Side::Theirs,
    })
}

/// Both sides have given the same number to a block that they made here. TIA Portal would refuse the second one.
fn free_number(item: &mut Item, taken: &[Item], renamed: &mut Vec<String>) {
    let made_here = item.edited && item.original.is_none() && item.kind == "block";
    let class = short(&item.class).to_string();
    let numbers: HashSet<u32> = taken
        .iter()
        .filter(|i| i.kind == "block" && short(&i.class) == class)
        .map(|i| i.number)
        .collect();
    if !made_here || !numbers.contains(&item.number) {
        return;
    }
    let free = numbers.iter().max().copied().unwrap_or_default() + 1;
    renamed.push(format!(
        "{} {class}{} → {class}{free}",
        item.name, item.number
    ));
    item.number = free;
}

/// Everything of the import but its blocks, field by field.
fn facts(mirror: &Mirror) -> Value {
    let mut light = Mirror {
        cpus: Vec::new(),
        panels: Vec::new(),
        ..mirror.clone()
    };
    // Where and when it was read is no question for anybody.
    light.read_at.clear();
    light.path.clear();
    serde_json::to_value(&light).unwrap_or_default()
}

type Three<'a, T> = [Option<&'a T>; 3];

fn units<'a, T>(sides: [&'a [T]; 3], name: impl Fn(&T) -> &str) -> Vec<Three<'a, T>> {
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    for unit in sides[1].iter().chain(sides[2]) {
        if seen.insert(name(unit).to_string()) {
            all.push(sides.map(|side| side.iter().find(|u| name(u) == name(unit))));
        }
    }
    all
}

/// Whether a CPU or panel that one side does not have was removed there: the other side had it from the start.
fn removed<T>([base, ours, theirs]: &[Option<&T>; 3]) -> bool {
    base.is_some() && (ours.is_none() || theirs.is_none())
}

pub(super) fn join(
    base: &Mirror,
    ours: &Mirror,
    theirs: &Mirror,
    join: &mut Join,
    renamed: &mut Vec<String>,
) -> Option<Mirror> {
    let three = [base, ours, theirs].map(facts);
    let mut fields = serde_json::Map::new();
    let names: std::collections::BTreeSet<&String> = three
        .iter()
        .filter_map(Value::as_object)
        .flat_map(|o| o.keys())
        .collect();
    for name in names {
        let sides = three.each_ref().map(|side| side.get(name));
        if let Some(value) = join.one(format!("{IMPORT}/{name}"), Area::Import, name, sides) {
            fields.insert(name.clone(), value);
        }
    }
    let mut out: Mirror = serde_json::from_value(Value::Object(fields)).ok()?;
    // The newer reading names the place of the project in TIA Portal.
    let newer = match theirs.read_at > ours.read_at {
        true => theirs,
        false => ours,
    };
    out.read_at.clone_from(&newer.read_at);
    out.path.clone_from(&newer.path);

    let last = [ours, theirs].into_iter().flat_map(|m| {
        m.items()
            .map(|i| i.id)
            .chain(m.panels.iter().flat_map(|p| p.items.iter().map(|i| i.id)))
    });
    let mut numbers = Numbers {
        next_id: last.max().unwrap_or_default() + 1,
    };
    for sides in units([&base.cpus, &ours.cpus, &theirs.cpus], |c: &MirrorCpu| {
        &c.name
    }) {
        let shown = sides[1].or(sides[2])?;
        let items = sides.map(|c| c.map(|c| c.items.as_slice()).unwrap_or_default());
        let joined = numbers.items(&shown.name, items, join, renamed);
        if joined.is_empty() && removed(&sides) {
            continue;
        }
        // The facts of a CPU come with an import; the side that has changed them has the newer one.
        let same = |a: &MirrorCpu, b: &MirrorCpu| {
            (&a.r#type, &a.order, &a.messages) == (&b.r#type, &b.order, &b.messages)
        };
        let from = match (sides[0], sides[1], sides[2]) {
            (Some(base), Some(ours), Some(theirs)) if same(base, ours) => theirs,
            _ => shown,
        };
        out.cpus.push(MirrorCpu {
            items: joined,
            name: from.name.clone(),
            r#type: from.r#type.clone(),
            order: from.order.clone(),
            messages: from.messages.clone(),
        });
    }
    for sides in units([&base.panels, &ours.panels, &theirs.panels], |p: &Panel| {
        &p.name
    }) {
        let shown = sides[1].or(sides[2])?;
        let items = sides.map(|p| p.map(|p| p.items.as_slice()).unwrap_or_default());
        let joined = numbers.items(&shown.name, items, join, renamed);
        if joined.is_empty() && removed(&sides) {
            continue;
        }
        out.panels.push(Panel {
            items: joined,
            name: shown.name.clone(),
            device: shown.device.clone(),
        });
    }
    Some(out)
}

/// The import as it stands in a project file, and its name.
pub(super) fn pack(mirror: &Mirror) -> Option<(String, Value)> {
    let (id, packed) = service::pack_archive(mirror).ok()?;
    let value = json!({"id": id, "data": BASE64_STANDARD.encode(packed)});
    Some((id, value))
}

/// Lets the main program name another import, when it names one.
pub(super) fn point_to(project: &mut Value, id: &str) {
    let programs = project.get_mut("programs").and_then(Value::as_array_mut);
    for program in programs.into_iter().flatten() {
        let named = program.pointer_mut(&format!("/program/metadata/{MIRROR}"));
        if let Some(named) = named {
            *named = id.into();
        }
    }
}
