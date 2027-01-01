//! What a project looks like in a repository: one file whose text changes only when the project does,
//! the list of differences between two versions, and joining two of them.

use super::{blocks, imports};
use crate::files::{IMPORT, MIRROR};
use crate::plc::compiler::{Address, Rung};
use crate::plc::notation::format_rung;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Belongs to the window of one person, or changes with every save. `program` is only a copy of the open program.
const LEFT_OUT: [&str; 4] = ["savedAt", "layout", "activeWatchTableId", "program"];
/// Parts that are lists of things with an id. Everything else is compared as a whole.
const LISTS: [(&str, Area); 3] = [
    ("programs", Area::Program),
    ("tags", Area::Tag),
    ("watchTables", Area::Watch),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    Program,
    /// A block, data type or table of an S7 program.
    Block,
    Tag,
    Watch,
    Modbus,
    Memory,
    Import,
    /// Name, kind of PLC and the like.
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub area: Area,
    pub kind: Kind,
    pub name: String,
    pub networks: Vec<NetworkChange>,
}

/// One network as text, before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetworkChange {
    /// From 1, in the newer version, or in the older one for a removed network.
    pub number: usize,
    pub kind: Kind,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Ours,
    Theirs,
}

/// Something that both sides changed in different ways.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    pub key: String,
    pub area: Area,
    pub name: String,
    pub ours: Kind,
    pub theirs: Kind,
}

#[derive(Debug)]
pub struct Merged {
    pub project: Value,
    pub conflicts: Vec<Conflict>,
    /// New names of things that both sides added under the same one.
    pub renamed: Vec<String>,
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The project without what is left out.
pub fn stable(mut project: Value) -> Value {
    if let Some(fields) = project.as_object_mut() {
        let has_programs = fields
            .get("programs")
            .and_then(Value::as_array)
            .is_some_and(|all| !all.is_empty());
        for key in LEFT_OUT {
            // A file of the first version has nothing but `program`.
            if key != "program" || has_programs {
                fields.remove(key);
            }
        }
    }
    project
}

/// The text of the file. Keys are sorted, so the same project always gives the same text.
pub fn write(project: &Value) -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
    text.push('\n');
    Ok(text)
}

// ---------------------------------------------------------------------------
// Differences
// ---------------------------------------------------------------------------

fn area_of(key: &str) -> Area {
    match key {
        "modbusMap" => Area::Modbus,
        "memoryConfig" | "seeds" => Area::Memory,
        IMPORT => Area::Import,
        _ => Area::Project,
    }
}

fn list<'a>(project: &'a Value, key: &str) -> &'a [Value] {
    let list = project.get(key).and_then(Value::as_array);
    list.map(Vec::as_slice).unwrap_or_default()
}

fn kind(before: Option<&Value>, after: Option<&Value>) -> Kind {
    match (before, after) {
        (None, _) => Kind::Added,
        (_, None) => Kind::Removed,
        _ => Kind::Changed,
    }
}

/// Everything by its id, in the order of the newer version; what is gone comes last.
fn pairs<'a>(old: &'a [Value], new: &'a [Value]) -> Vec<(Option<&'a Value>, Option<&'a Value>)> {
    let before: HashMap<&str, &Value> = old.iter().map(|v| (text(v, "id"), v)).collect();
    let after: HashSet<&str> = new.iter().map(|v| text(v, "id")).collect();
    let kept = new
        .iter()
        .map(|v| (before.get(text(v, "id")).copied(), Some(v)));
    let gone = old.iter().filter(|v| !after.contains(text(v, "id")));
    kept.chain(gone.map(|v| (Some(v), None))).collect()
}

fn tag_names(project: &Value) -> HashMap<String, String> {
    let tags = list(project, "tags").iter();
    tags.map(|t| {
        let index = t.get("index").and_then(Value::as_u64).unwrap_or_default();
        let place = format!("{}:{index}", text(t, "area"));
        (place, text(t, "name").to_string())
    })
    .collect()
}

/// The network as it is written for AI clients, with its comment on top.
fn network(rung: Option<&Value>, names: &HashMap<String, String>) -> String {
    let Some(value) = rung else {
        return String::new();
    };
    let Ok(rung) = serde_json::from_value::<Rung>(value.clone()) else {
        return String::new();
    };
    let name = |a: &Address| {
        if a.bit.is_some() || a.high.is_some() {
            return None;
        }
        let area = serde_json::to_value(a.area).ok()?;
        names
            .get(&format!("{}:{}", area.as_str()?, a.index))
            .cloned()
    };
    let mut lines = Vec::new();
    if !rung.comment.trim().is_empty() {
        lines.push(format!("// {}", rung.comment.trim()));
    }
    if !rung.enabled {
        lines.push("// OFF".to_string());
    }
    lines.push(format_rung(&rung, &name));
    lines.join("\n")
}

fn networks(
    old: Option<&Value>,
    new: Option<&Value>,
    names: [&HashMap<String, String>; 2],
) -> Vec<NetworkChange> {
    let rungs = |unit: Option<&Value>| -> Vec<Value> {
        let program = unit.and_then(|u| u.get("program"));
        program
            .map(|p| list(p, "rungs").to_vec())
            .unwrap_or_default()
    };
    let (old, new) = (rungs(old), rungs(new));
    let place =
        |all: &[Value], one: &Value| all.iter().position(|v| v == one).unwrap_or_default() + 1;
    let changed = pairs(&old, &new).into_iter().filter(|(b, a)| b != a);
    changed
        .map(|(before, after)| NetworkChange {
            number: match (before, after) {
                (_, Some(after)) => place(&new, after),
                (Some(before), None) => place(&old, before),
                (None, None) => 0,
            },
            kind: kind(before, after),
            before: network(before, names[0]),
            after: network(after, names[1]),
        })
        .collect()
}

fn without_import(unit: &Value) -> Value {
    let mut unit = unit.clone();
    let metadata = unit.pointer_mut("/program/metadata");
    if let Some(fields) = metadata.and_then(Value::as_object_mut) {
        fields.remove(MIRROR);
    }
    unit
}

/// What has to be done to `old` to get `new`. Both are `stable`.
pub fn changes(old: &Value, new: &Value) -> Vec<Change> {
    let names = [tag_names(old), tag_names(new)];
    let imports = blocks::between(old, new);
    let mut found = Vec::new();
    for (key, area) in LISTS {
        for (before, after) in pairs(list(old, key), list(new, key)) {
            // The main program names its import: that is told with the blocks.
            let only_import = imports.is_some()
                && area == Area::Program
                && before.map(without_import) == after.map(without_import);
            if before == after || only_import {
                continue;
            }
            found.push(Change {
                area,
                kind: kind(before, after),
                name: after
                    .or(before)
                    .map(|v| text(v, "name"))
                    .unwrap_or_default()
                    .to_string(),
                networks: match area {
                    Area::Program => networks(before, after, [&names[0], &names[1]]),
                    _ => Vec::new(),
                },
            });
        }
    }
    let empty = Map::new();
    let (a, b) = (
        old.as_object().unwrap_or(&empty),
        new.as_object().unwrap_or(&empty),
    );
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for key in keys {
        let (before, after) = (a.get(key), b.get(key));
        if before == after || LISTS.iter().any(|(list, _)| list == key) {
            continue;
        }
        if let (IMPORT, Some(imports)) = (key.as_str(), &imports) {
            found.extend(imports.blocks.iter().map(|pair| Change {
                area: Area::Block,
                kind: pair.kind,
                name: pair.name.clone(),
                networks: blocks::networks(pair),
            }));
            if !imports.rest {
                continue;
            }
        }
        found.push(Change {
            area: area_of(key),
            kind: kind(before, after),
            name: key.clone(),
            networks: Vec::new(),
        });
    }
    // Only the order of the programs or tags is another one.
    if found.is_empty() && old != new {
        found.push(Change {
            area: Area::Project,
            kind: Kind::Changed,
            name: "order".into(),
            networks: Vec::new(),
        });
    }
    found
}

// ---------------------------------------------------------------------------
// Joining
// ---------------------------------------------------------------------------

pub(super) struct Join<'a> {
    choices: &'a BTreeMap<String, Side>,
    conflicts: Vec<Conflict>,
}

impl Join<'_> {
    /// The value that counts. A thing that both sides changed is a question for the user.
    pub(super) fn one(
        &mut self,
        key: String,
        area: Area,
        name: &str,
        [base, ours, theirs]: [Option<&Value>; 3],
    ) -> Option<Value> {
        if ours == theirs || theirs == base {
            return ours.cloned();
        }
        if ours == base {
            return theirs.cloned();
        }
        match self.choices.get(&key) {
            Some(Side::Ours) => ours.cloned(),
            Some(Side::Theirs) => theirs.cloned(),
            None => {
                self.conflicts.push(Conflict {
                    key,
                    area,
                    name: name.to_string(),
                    ours: kind(base, ours),
                    theirs: kind(base, theirs),
                });
                ours.cloned()
            }
        }
    }
}

/// The main program holds the plant, the visualization and the import in its metadata. Each of them is a thing of its
/// own, so that a change of one does not stand against a change of another.
fn main_program(
    join: &mut Join,
    id: &str,
    name: &str,
    three: [Option<&Value>; 3],
) -> Option<Value> {
    const META: &str = "/program/metadata";
    let fields = |v: Option<&Value>| -> Option<Map<String, Value>> {
        v?.pointer(META)?.as_object().cloned()
    };
    let (Some(ours), Some(theirs)) = (fields(three[1]), fields(three[2])) else {
        return join.one(format!("programs/{id}"), Area::Program, name, three);
    };
    let base = fields(three[0]).unwrap_or_default();
    let bare = three.map(|v| {
        v.map(|v| {
            let mut v = v.clone();
            if let Some(meta) = v.pointer_mut(META) {
                *meta = Value::Object(Map::new());
            }
            v
        })
    });
    let [a, b, c] = &bare;
    let mut out = join.one(
        format!("programs/{id}"),
        Area::Program,
        name,
        [a.as_ref(), b.as_ref(), c.as_ref()],
    )?;
    let keys: std::collections::BTreeSet<&String> = [&base, &ours, &theirs]
        .into_iter()
        .flat_map(Map::keys)
        .collect();
    let mut joined = Map::new();
    for key in keys {
        let area = if key == MIRROR {
            Area::Import
        } else {
            Area::Project
        };
        let sides = [base.get(key), ours.get(key), theirs.get(key)];
        if let Some(value) = join.one(format!("programs/{id}/{key}"), area, key, sides) {
            joined.insert(key.clone(), value);
        }
    }
    if let Some(meta) = out.pointer_mut(META) {
        *meta = Value::Object(joined);
    }
    Some(out)
}

fn ids(list: &[Value]) -> Vec<&str> {
    list.iter().map(|v| text(v, "id")).collect()
}

/// Two things with one name would be refused later, so the one of the other side gets a new name.
fn separate(list: &mut [Value], ours: &[Value], renamed: &mut Vec<String>) {
    let mut taken: HashSet<String> = HashSet::new();
    let own: HashSet<&str> = ids(ours).into_iter().collect();
    let lower = |v: &Value| text(v, "name").to_lowercase();
    taken.extend(
        list.iter()
            .filter(|v| own.contains(text(v, "id")))
            .map(lower),
    );
    let foreign = list.iter_mut().filter(|v| !own.contains(text(v, "id")));
    for item in foreign {
        if taken.insert(lower(item)) {
            continue;
        }
        let name = text(item, "name").to_string();
        let free = (2..)
            .map(|n| format!("{name}_{n}"))
            .find(|n| !taken.contains(&n.to_lowercase()));
        if let (Some(free), Some(fields)) = (free, item.as_object_mut()) {
            taken.insert(free.to_lowercase());
            fields.insert("name".into(), Value::String(free.clone()));
            renamed.push(format!("{name} → {free}"));
        }
    }
}

/// Joins what both sides did since `base`. All are `stable`. While there are conflicts, `project` is not to be used.
pub fn merge(
    base: &Value,
    ours: &Value,
    theirs: &Value,
    choices: &BTreeMap<String, Side>,
) -> Merged {
    let mut join = Join {
        choices,
        conflicts: Vec::new(),
    };
    let mut project = Map::new();
    let mut renamed = Vec::new();

    // Both sides have another import than before: its blocks are joined one by one, and all name the new one.
    let mut sides = [base.clone(), ours.clone(), theirs.clone()];
    let mut import = None;
    let id = |v: &Value| v.get(IMPORT).map(|i| text(i, "id").to_string());
    let (was, mine, other) = (id(base), id(ours), id(theirs));
    if mine.is_some() && other.is_some() && mine != other && was != mine && was != other {
        let read = |v: &Value| crate::files::import_read(v);
        if let (Some(ours), Some(theirs)) = (read(ours), read(theirs)) {
            // Without a common version everything that differs is a question.
            let base = read(base).unwrap_or_default();
            let joined = imports::join(&base, &ours, &theirs, &mut join, &mut renamed);
            import = joined.and_then(|m| imports::pack(&m));
        }
    }
    if let Some((id, _)) = &import {
        sides.iter_mut().for_each(|v| imports::point_to(v, id));
    }
    let [base, ours, theirs] = &sides;

    for (key, area) in LISTS {
        let sides = [list(base, key), list(ours, key), list(theirs, key)];
        let by_id = sides.map(|all| {
            all.iter()
                .map(|v| (text(v, "id"), v))
                .collect::<HashMap<_, _>>()
        });
        // The order of the side that changed it; ours when both did.
        let theirs_leads = ids(sides[1]) == ids(sides[0]);
        let (first, second) = if theirs_leads {
            (sides[2], sides[1])
        } else {
            (sides[1], sides[2])
        };
        let mut seen = HashSet::new();
        let mut joined = Vec::new();
        for id in ids(first).into_iter().chain(ids(second)) {
            if !seen.insert(id) {
                continue;
            }
            let three = [0, 1, 2].map(|i| by_id[i].get(id).copied());
            let name = three[1]
                .or(three[2])
                .map(|v| text(v, "name"))
                .unwrap_or_default();
            let main =
                area == Area::Program && three.iter().flatten().any(|v| text(v, "kind") == "main");
            joined.extend(match main {
                true => main_program(&mut join, id, name, three),
                false => join.one(format!("{key}/{id}"), area, name, three),
            });
        }
        separate(&mut joined, sides[1], &mut renamed);
        project.insert(key.into(), Value::Array(joined));
    }

    let sides = [base, ours, theirs];
    let keys: std::collections::BTreeSet<&String> = sides
        .iter()
        .filter_map(|v| v.as_object())
        .flat_map(Map::keys)
        .collect();
    for key in keys {
        if key == IMPORT || LISTS.iter().any(|(list, _)| list == key) {
            continue;
        }
        let three = sides.map(|v| v.get(key));
        if let Some(value) = join.one(key.clone(), area_of(key), key, three) {
            project.insert(key.clone(), value);
        }
    }

    let mut project = Value::Object(project);
    // The import has the sum of its content as its name. The main program says which one it needs.
    if let Some(wanted) = crate::files::mirror_of(&project) {
        let import = import.map(|(_, value)| value).or_else(|| {
            [ours, theirs, base]
                .into_iter()
                .find_map(|v| v.get(IMPORT).filter(|import| text(import, "id") == wanted))
                .cloned()
        });
        if let (Some(import), Some(fields)) = (import, project.as_object_mut()) {
            fields.insert(IMPORT.into(), import);
        }
    }
    Merged {
        project,
        conflicts: join.conflicts,
        renamed,
    }
}
