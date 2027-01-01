//! The blocks of an import from TIA Portal in two versions of a project. The import stands in the file as one
//! packed text, so what differs in it is only seen after it was unpacked.

use super::project::{Kind, NetworkChange};
use crate::files;
use crate::tia::mirror::{short, Item, Mirror, Net};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

/// Lines around a change, so that one sees where it is.
const AROUND: usize = 2;

/// A block, data type or table that is not the same on both sides. A side without it is empty.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockPair {
    pub kind: Kind,
    pub name: String,
    pub before: Option<Item>,
    pub after: Option<Item>,
}

pub struct Imports {
    pub blocks: Vec<BlockPair>,
    /// Something else is different too: hardware, tables of the tools, messages.
    pub rest: bool,
}

/// Without what says how the block came here; that is no difference for the one who reads it.
pub(super) fn plain(item: &Item) -> Item {
    Item {
        id: 0,
        edited: false,
        stamp: String::new(),
        original: None,
        ..item.clone()
    }
}

fn label(item: &Item) -> String {
    match item.number {
        0 => item.name.clone(),
        n => format!("{} [{}{n}]", item.name, short(&item.class)),
    }
}

type Key = (String, String, String);

fn all(mirror: &Mirror) -> Vec<(Key, Item)> {
    let of = |owner: &str, items: &[Item]| -> Vec<(Key, Item)> {
        let mine = items.iter().filter(|i| i.kind != "system");
        mine.map(|i| {
            let key = (owner.to_string(), i.kind.clone(), i.name.to_lowercase());
            (key, plain(i))
        })
        .collect()
    };
    let cpus = mirror.cpus.iter().flat_map(|c| of(&c.name, &c.items));
    let panels = mirror.panels.iter().flat_map(|p| of(&p.name, &p.items));
    cpus.chain(panels).collect()
}

/// Everything but the blocks, and without the time of reading.
fn frame(mirror: &Mirror) -> Mirror {
    let mut out = mirror.clone();
    out.read_at.clear();
    out.path.clear();
    out.cpus.iter_mut().for_each(|c| c.items.clear());
    out.panels.iter_mut().for_each(|p| p.items.clear());
    out
}

/// What differs between the imports of two projects. `None` when they are the same, or when one of them is missing
/// or cannot be read: then only the import as a whole can be named.
pub fn between(old: &Value, new: &Value) -> Option<Imports> {
    let id = |project: &Value| {
        let id = project.get(files::IMPORT)?.get("id")?.as_str()?;
        Some(id.to_string())
    };
    if id(old)? == id(new)? {
        return None;
    }
    let (old, new) = (files::import_read(old)?, files::import_read(new)?);
    let rest = frame(&old) != frame(&new);
    let (before, after) = (all(&old), all(&new));
    let was: BTreeMap<&Key, &Item> = before.iter().map(|(k, i)| (k, i)).collect();
    let stays: HashSet<&Key> = after.iter().map(|(k, _)| k).collect();
    let mut blocks = Vec::new();
    for (key, item) in &after {
        let old = was.get(key).copied();
        if old != Some(item) {
            blocks.push(BlockPair {
                kind: if old.is_some() {
                    Kind::Changed
                } else {
                    Kind::Added
                },
                name: label(item),
                before: old.cloned(),
                after: Some(item.clone()),
            });
        }
    }
    for (_, item) in before.iter().filter(|(k, _)| !stays.contains(k)) {
        blocks.push(BlockPair {
            kind: Kind::Removed,
            name: label(item),
            before: Some(item.clone()),
            after: None,
        });
    }
    // Only where the import comes from is another one: that is worth a line too.
    let rest = rest || blocks.is_empty();
    Some(Imports { blocks, rest })
}

/// The part of two texts that differs, with a few lines around it.
fn cut(before: &str, after: &str) -> (String, String) {
    let (a, b): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let most = a.len().min(b.len());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a.iter().rev().zip(b.iter().rev());
    let tail = tail.take(most - head).take_while(|(x, y)| x == y).count();
    let part = |all: &[&str]| -> String {
        let from = head.saturating_sub(AROUND);
        let to = (all.len() - tail + AROUND).min(all.len());
        all.get(from..to).unwrap_or_default().join("\n")
    };
    (part(&a), part(&b))
}

/// The networks of a block that differ. One that is drawn has no text here.
pub fn networks(pair: &BlockPair) -> Vec<NetworkChange> {
    let nets = |side: &Option<Item>| -> Vec<Net> {
        let body = side.as_ref().and_then(|i| i.body.as_ref());
        body.map(|b| b.networks.clone()).unwrap_or_default()
    };
    let (old, new) = (nets(&pair.before), nets(&pair.after));
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let most = old.len().min(new.len()) - head;
    let tail = old.iter().rev().zip(new.iter().rev());
    let tail = tail.take(most).take_while(|(a, b)| a == b).count();
    let count = old.len().max(new.len()) - tail;
    let end = |all: &[Net]| all.len() - tail;
    let text = |net: Option<&Net>| net.and_then(|n| n.text.clone()).unwrap_or_default();
    (head..count)
        .filter_map(|i| {
            let before = old.get(i).filter(|_| i < end(&old));
            let after = new.get(i).filter(|_| i < end(&new));
            let kind = match (before, after) {
                (Some(a), Some(b)) if a == b => return None,
                (Some(_), Some(_)) => Kind::Changed,
                (None, _) => Kind::Added,
                _ => Kind::Removed,
            };
            let (before, after) = cut(&text(before), &text(after));
            Some(NetworkChange {
                number: i + 1,
                kind,
                before,
                after,
            })
        })
        .collect()
}
