//! A whole project of TIA Portal, to look at: devices, networks, every block in its own
//! language, data types, tags and watch tables. The worker writes the files of TIA
//! Portal; here they become a compact form that the window can draw. Nothing of it is
//! simulated or sent back.

use super::import::access_of;
use super::pictures::Gsd;
use super::xml::{self, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// Raised when the form of the file changes.
pub const FORMAT: u32 = 1;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mirror {
    pub format: u32,
    pub name: String,
    pub path: String,
    pub read_at: String,
    /// Subnets and devices as the worker lists them.
    pub subnets: Value,
    pub devices: Value,
    pub cpus: Vec<MirrorCpu>,
    /// Panels with their screens and tags.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    /// The languages of the texts, that of the project first.
    pub languages: Vec<String>,
    /// What the tools of TIA Portal have found: cross-references, checksums and so on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<Table>,
    /// The GSD files that the devices use, with their bitmaps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gsd: Vec<Gsd>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorCpu {
    pub name: String,
    pub r#type: String,
    pub order: String,
    pub items: Vec<Item>,
    /// What the compiler of TIA Portal said.
    pub messages: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Table {
    /// `references`, `unused`, `sums`, `safety`, `technology`, `alarms`, `textlists` or
    /// `online`.
    pub key: String,
    pub made_at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Told in the list, which has no rows.
    #[serde(skip_serializing_if = "is_zero")]
    pub count: usize,
    /// The state that later ones are compared with, for example that of the acceptance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<Base>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Base {
    pub made_at: String,
    pub rows: Vec<Vec<String>>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub name: String,
    pub device: String,
    /// `screen`, `template`, `popup`, `hmitags`, `connection`, `textlist` or `alarms`.
    pub items: Vec<Item>,
}

/// A block, data type, tag table or watch table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: usize,
    /// `block`, `system`, `type`, `tags` or `watch`.
    pub kind: String,
    pub name: String,
    pub group: String,
    /// `OB`, `FB`, `FC`, `GlobalDB`, `InstanceDB` or `ArrayDB`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    pub number: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(skip_serializing_if = "is_false")]
    pub protected: bool,
    /// Why TIA Portal does not hand it out.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
    /// Changed or made in the application, and not yet in TIA Portal.
    #[serde(skip_serializing_if = "is_false")]
    pub edited: bool,
    /// When it was changed last, as TIA Portal tells it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stamp: String,
    /// Left out in the list; asked for one by one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// What it was before the first change; a block that was made here has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<Box<Body>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    pub title: String,
    pub comment: String,
    /// Author, family, version, layout and the block of an instance.
    pub facts: BTreeMap<String, String>,
    pub sections: Vec<Section>,
    pub networks: Vec<Net>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<Sequence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<Screen>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub name: String,
    pub members: Vec<Member>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub name: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub start: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub comment: String,
    #[serde(skip_serializing_if = "is_false")]
    pub retain: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub setpoint: bool,
    /// Not reachable, not writable or not visible for HMI: `a`, `w`, `v`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub no: String,
    /// Start values of single elements: path and value.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Member>,
}

/// A line of a tag table, its constants or a watch table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tag {
    pub name: String,
    pub r#type: String,
    pub address: String,
    pub comment: String,
    #[serde(skip_serializing_if = "is_false")]
    pub constant: bool,
    /// What a tag of a panel is connected to in the PLC, or the tag of an alarm.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// The connection of a panel, or the kind of an alarm.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub more: String,
}

/// A screen of a panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub width: f64,
    pub height: f64,
    pub back: String,
    pub template: String,
    pub things: Vec<Thing>,
}

/// A button, field, lamp or drawing on a screen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thing {
    /// The type of WinCC, for example `Button` or `IOField`.
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub back: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fore: String,
    pub size: f64,
    /// Corners of a line or polygon: `x,y x,y`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub points: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Screens that it opens.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Net {
    pub title: String,
    pub comment: String,
    pub language: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graph: Option<Graph>,
    /// The lines of STL and SCL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// A network of LAD or FBD. Part 0 is the power rail.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graph {
    pub parts: Vec<Part>,
    /// From part and pin to part and pin.
    pub wires: Vec<(u32, String, u32, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    pub id: u32,
    pub name: String,
    /// `FC` or `FB` of a call.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub call: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub instance: String,
    /// Number of inputs of a box that can have more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<u32>,
    /// Data types and other choices in the box.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub negated: Vec<String>,
    /// Pins of a call in their order: name, section and type.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<(String, String, String)>,
    /// Operands that a pin reads, and those that it writes.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub reads: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub writes: BTreeMap<String, Vec<String>>,
    /// Pins that are there with nothing connected.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<String>,
}

/// A sequence of GRAPH.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sequence {
    /// What runs before and after the steps, in every scan.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<Net>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<Net>,
    pub steps: Vec<Step>,
    pub transitions: Vec<Transition>,
    /// From and to, as `S1`, `T1` or a branch such as `B1`.
    pub links: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub number: u32,
    pub name: String,
    pub init: bool,
    /// Qualifier and text of each action.
    pub actions: Vec<(String, String)>,
    pub conditions: Vec<(String, Graph)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transition {
    pub number: u32,
    pub name: String,
    pub language: String,
    pub graph: Option<Graph>,
}

// ---------------------------------------------------------------------------
// The answer of the worker
// ---------------------------------------------------------------------------

fn text_at(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn list_at(v: &Value, key: &str) -> Vec<Value> {
    let list = v.get(key).and_then(Value::as_array);
    list.cloned().unwrap_or_default()
}

/// The data of the drives is read only on demand, so a reading without it keeps the old one.
fn keep_drives(old: &Value, new: &mut Value) {
    let (Some(old), Some(new)) = (old.as_array(), new.as_array_mut()) else {
        return;
    };
    for item in new.iter_mut() {
        let same = |o: &&Value| {
            let keys = ["name", "position", "type"];
            keys.iter().all(|key| o.get(key) == item.get(key))
        };
        let Some(was) = old.iter().find(same) else {
            continue;
        };
        if let Some(inner) = was.get("items") {
            if let Some(items) = item.get_mut("items") {
                keep_drives(inner, items);
            }
        }
        if let (Some(drive), Some(item)) = (was.get("drive"), item.as_object_mut()) {
            item.entry("drive").or_insert_with(|| drive.clone());
        }
    }
}

/// The name under which the stamp of an object is told to the worker.
pub fn stamp_key(owner: &str, item: &Item) -> String {
    format!("{owner}|{}|{}", item.kind, item.name)
}

/// Builds the mirror from the answer of the worker. `read` gives the text of a file, and
/// what the worker has found unchanged comes from the import `before`.
pub fn build(
    answer: &Value,
    before: Option<&Mirror>,
    read: &dyn Fn(&str) -> Result<String, String>,
    stage: &dyn Fn(&str),
) -> Mirror {
    let culture = text_at(answer, "culture");
    let mut old: HashMap<String, &Item> = HashMap::new();
    for cpu in before.iter().flat_map(|m| &m.cpus) {
        old.extend(cpu.items.iter().map(|i| (stamp_key(&cpu.name, i), i)));
    }
    let mut id = 0;
    let mut items_of = |owner: &str, entries: Vec<Value>| -> Vec<Item> {
        let mut items = Vec::new();
        for entry in entries {
            id += 1;
            let mut item = Item {
                id,
                kind: text_at(&entry, "kind"),
                name: text_at(&entry, "name"),
                group: text_at(&entry, "group"),
                class: text_at(&entry, "class"),
                number: entry
                    .get("number")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or_default(),
                language: text_at(&entry, "language"),
                protected: entry.get("protected") == Some(&Value::Bool(true)),
                error: text_at(&entry, "error"),
                stamp: text_at(&entry, "stamp"),
                ..Item::default()
            };
            let file = text_at(&entry, "file");
            if entry.get("same") == Some(&Value::Bool(true)) {
                if let Some(known) = old.get(&stamp_key(owner, &item)) {
                    // What was changed here stays until TIA Portal has something newer.
                    item.body = known.body.clone();
                    item.original = known.original.clone();
                    item.edited = known.edited;
                    item.error = known.error.clone();
                }
            } else if !file.is_empty() {
                let found = read(&file).and_then(|xml| match item.kind.as_str() {
                    "screen" | "template" | "popup" | "hmitags" | "connection" | "textlist" => {
                        super::panel::body(&xml, &culture)
                    }
                    _ => body(&xml, &culture),
                });
                match found {
                    Ok(body) => item.body = Some(body),
                    Err(e) => item.error = e,
                }
            }
            items.push(item);
        }
        items
    };
    stage("read");
    let mut cpus = Vec::new();
    for cpu in list_at(answer, "cpus") {
        let name = text_at(&cpu, "name");
        cpus.push(MirrorCpu {
            items: items_of(&name, list_at(&cpu, "entries")),
            name,
            r#type: text_at(&cpu, "type"),
            order: text_at(&cpu, "order"),
            messages: cpu.get("messages").cloned().unwrap_or_default(),
        });
    }
    let mut panels = Vec::new();
    for panel in list_at(answer, "panels") {
        let name = text_at(&panel, "name");
        panels.push(Panel {
            items: items_of(&name, list_at(&panel, "entries")),
            name,
            device: text_at(&panel, "device"),
        });
    }
    // Blocks that were made here are known to nobody else.
    for cpu in &mut cpus {
        let old = before.and_then(|m| m.cpus.iter().find(|c| c.name == cpu.name));
        let made = old.into_iter().flat_map(|c| &c.items);
        for item in made.filter(|i| i.edited && i.original.is_none()) {
            if !cpu
                .items
                .iter()
                .any(|i| i.name.eq_ignore_ascii_case(&item.name))
            {
                id += 1;
                cpu.items.push(Item { id, ..item.clone() });
            }
        }
    }
    let mut languages = vec![culture];
    for language in list_at(answer, "languages") {
        let language = language.as_str().unwrap_or_default().to_string();
        if !language.is_empty() && !languages.contains(&language) {
            languages.push(language);
        }
    }
    // Without a new reading of the devices those from before stay.
    let hardware = answer.get("hardware") != Some(&Value::Bool(false));
    let devices = match before {
        Some(old) if !hardware => old.devices.clone(),
        old => {
            let mut devices = answer.get("devices").cloned().unwrap_or_default();
            if let Some(old) = old {
                keep_drives(&old.devices, &mut devices);
            }
            devices
        }
    };
    if let Some(old) = before.filter(|_| panels.is_empty()) {
        panels = old.panels.clone();
        for item in panels.iter_mut().flat_map(|p| &mut p.items) {
            id += 1;
            item.id = id;
        }
    }
    Mirror {
        format: FORMAT,
        name: text_at(answer, "project"),
        path: text_at(answer, "path"),
        read_at: String::new(),
        subnets: answer.get("subnets").cloned().unwrap_or_default(),
        devices,
        cpus,
        panels,
        languages,
        // They tell the state of their own time, which stands beside them.
        tables: before.map(|m| m.tables.clone()).unwrap_or_default(),
        gsd: Vec::new(),
    }
}

/// What a new import has changed, by the names of the objects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Changes {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
}

pub fn changes(before: &Mirror, after: &Mirror) -> Changes {
    let all = |m: &Mirror| -> BTreeMap<String, (String, Option<Body>)> {
        let mut out = BTreeMap::new();
        for cpu in &m.cpus {
            for item in cpu.items.iter().filter(|i| i.kind != "system") {
                let label = match item.number {
                    0 => item.name.clone(),
                    n => format!("{} [{}{n}]", item.name, short(&item.class)),
                };
                out.insert(stamp_key(&cpu.name, item), (label, item.body.clone()));
            }
        }
        out
    };
    let (old, new) = (all(before), all(after));
    let mut out = Changes::default();
    for (key, (label, body)) in &new {
        match old.get(key) {
            None => out.added.push(label.clone()),
            Some((_, was)) if was != body => out.changed.push(label.clone()),
            Some(_) => {}
        }
    }
    let gone = old.iter().filter(|(key, _)| !new.contains_key(*key));
    out.removed = gone.map(|(_, (label, _))| label.clone()).collect();
    out
}

/// `DB` for every kind of data block.
pub fn short(class: &str) -> &str {
    if class.ends_with("DB") {
        "DB"
    } else {
        class
    }
}

impl Table {
    /// Without the rows, of which there can be a hundred thousand.
    fn info(&self) -> Self {
        Self {
            key: self.key.clone(),
            made_at: self.made_at.clone(),
            note: self.note.clone(),
            head: self.head.clone(),
            rows: Vec::new(),
            count: self.rows.len(),
            base: self.base.as_ref().map(|b| Base {
                made_at: b.made_at.clone(),
                rows: Vec::new(),
            }),
        }
    }
}

/// A block as the editor hands it over; without an id it is a new one.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub id: Option<usize>,
    pub cpu: usize,
    pub kind: String,
    pub name: String,
    pub group: String,
    pub class: String,
    pub number: u32,
    pub language: String,
    pub body: Body,
}

impl Mirror {
    /// Puts an edited or a new block into the project, and says which one it is.
    pub fn edit(&mut self, draft: Draft) -> Result<usize, String> {
        let name = draft.name.trim().to_string();
        if name.is_empty() || name.chars().count() > 125 || name.contains('"') {
            return Err(format!("BAD_NAME: {name}"));
        }
        let next = self.items().map(|i| i.id).max().unwrap_or_default() + 1;
        let cpu = match draft.id {
            Some(id) => self
                .cpus
                .iter_mut()
                .find(|c| c.items.iter().any(|i| i.id == id)),
            None => self.cpus.get_mut(draft.cpu),
        };
        let cpu = cpu.ok_or("NO_BLOCK: there is no such block")?;
        let twin = |i: &&Item| {
            let named = matches!(i.kind.as_str(), "block" | "system" | "type");
            Some(i.id) != draft.id && named && i.name.eq_ignore_ascii_case(&name)
        };
        if cpu.items.iter().any(|i| twin(&i)) {
            return Err(format!("NAME_TAKEN: {name}"));
        }
        if let Some(id) = draft.id {
            let item = cpu.items.iter_mut().find(|i| i.id == id);
            let item = item.ok_or("NO_BLOCK: there is no such block")?;
            let old = item.body.take();
            if item.protected || !matches!(item.kind.as_str(), "block" | "type") {
                item.body = old;
                return Err(format!("READ_ONLY: {}", item.name));
            }
            if !item.edited {
                // Also a block whose code did not come along belongs to TIA Portal.
                item.original = Some(Box::new(old.unwrap_or_default()));
            }
            // The name of a block of TIA Portal stays: everything that calls it knows it.
            if item.original.is_none() {
                (item.name, item.number) = (name, draft.number);
            }
            item.edited = true;
            item.error.clear();
            item.body = Some(draft.body);
            return Ok(id);
        }
        let number = match draft.number {
            0 => {
                let same = |i: &&Item| short(&i.class) == short(&draft.class);
                cpu.items
                    .iter()
                    .filter(same)
                    .map(|i| i.number)
                    .max()
                    .unwrap_or(0)
                    + 1
            }
            n => n,
        };
        cpu.items.push(Item {
            id: next,
            kind: if draft.kind.is_empty() {
                "block".into()
            } else {
                draft.kind
            },
            name,
            group: draft.group,
            class: draft.class,
            number,
            language: draft.language,
            edited: true,
            body: Some(draft.body),
            ..Item::default()
        });
        Ok(next)
    }

    /// Takes the changes of a block back; one that was made here goes away.
    pub fn revert(&mut self, id: usize) -> Result<(), String> {
        for cpu in &mut self.cpus {
            let Some(at) = cpu.items.iter().position(|i| i.id == id && i.edited) else {
                continue;
            };
            match cpu
                .items
                .get_mut(at)
                .and_then(|i| Some((i.original.take()?, i)))
            {
                Some((original, item)) => {
                    item.body = Some(*original);
                    item.edited = false;
                }
                None => {
                    cpu.items.remove(at);
                }
            }
            return Ok(());
        }
        Err("NO_BLOCK: there is no such block".into())
    }

    /// Puts a new table in the place of the old one; the state to compare with stays.
    pub fn put(&mut self, table: Table) {
        match self.tables.iter_mut().find(|t| t.key == table.key) {
            Some(old) => {
                let base = old.base.take();
                *old = Table { base, ..table };
            }
            None => self.tables.push(table),
        }
    }

    /// Everything but the bodies.
    pub fn index(&self) -> Mirror {
        let light = |items: &[Item]| -> Vec<Item> {
            let all = items.iter().map(|i| Item {
                id: i.id,
                kind: i.kind.clone(),
                name: i.name.clone(),
                group: i.group.clone(),
                class: i.class.clone(),
                number: i.number,
                language: i.language.clone(),
                protected: i.protected,
                error: i.error.clone(),
                edited: i.edited,
                ..Item::default()
            });
            all.collect()
        };
        let cpu = |cpu: &MirrorCpu| MirrorCpu {
            items: light(&cpu.items),
            name: cpu.name.clone(),
            r#type: cpu.r#type.clone(),
            order: cpu.order.clone(),
            messages: cpu.messages.clone(),
        };
        let panel = |panel: &Panel| Panel {
            items: light(&panel.items),
            name: panel.name.clone(),
            device: panel.device.clone(),
        };
        Mirror {
            format: self.format,
            name: self.name.clone(),
            path: self.path.clone(),
            read_at: self.read_at.clone(),
            subnets: self.subnets.clone(),
            devices: self.devices.clone(),
            cpus: self.cpus.iter().map(cpu).collect(),
            panels: self.panels.iter().map(panel).collect(),
            languages: self.languages.clone(),
            tables: self.tables.iter().map(Table::info).collect(),
            gsd: Vec::new(),
        }
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        let panels = self.panels.iter().flat_map(|p| &p.items);
        self.cpus.iter().flat_map(|c| &c.items).chain(panels)
    }

    pub fn item(&self, id: usize) -> Option<&Item> {
        self.items().find(|i| i.id == id)
    }
}

// ---------------------------------------------------------------------------
// One file
// ---------------------------------------------------------------------------

pub fn body(text: &str, culture: &str) -> Result<Body, String> {
    let root = xml::parse(text)?;
    let object = root
        .children
        .iter()
        .find(|n| n.name.starts_with("SW."))
        .ok_or("the file has no object of a program")?;
    let mut out = Body {
        title: comment_in(object, "Title", culture),
        comment: comment_in(object, "Comment", culture),
        ..Body::default()
    };
    for key in [
        "HeaderAuthor",
        "HeaderFamily",
        "HeaderName",
        "HeaderVersion",
        "MemoryLayout",
        "InstanceOfName",
        "ArrayDataType",
        "ArrayLimitUpperBound",
        "SecondaryType",
        "CyclicTime",
    ] {
        let value = object.property(key);
        if !value.is_empty() {
            out.facts.insert(key.into(), value.into());
        }
    }
    let interface = object
        .child("AttributeList")
        .and_then(|a| a.child("Interface")?.child("Sections"));
    out.sections = sections(interface, culture);
    for node in object.all("ObjectList").flat_map(|l| &l.children) {
        match node.name.as_str() {
            "SW.Blocks.CompileUnit" => {
                let unit = net(node, culture);
                if let Some(graph) = source(node).filter(|s| s.name == "Graph") {
                    out.sequence = Some(sequence(graph));
                }
                out.networks.push(unit);
            }
            "SW.Tags.PlcTag" | "SW.Tags.PlcUserConstant" => {
                let constant = node.name == "SW.Tags.PlcUserConstant";
                out.tags.push(Tag {
                    name: node.property("Name").into(),
                    r#type: node.property("DataTypeName").into(),
                    address: node
                        .property(if constant { "Value" } else { "LogicalAddress" })
                        .into(),
                    comment: comment_in(node, "Comment", culture),
                    constant,
                    ..Tag::default()
                });
            }
            name if name.ends_with("TableEntry") => out.tags.push(Tag {
                name: node.property("Name").into(),
                r#type: node.property("DisplayFormat").into(),
                address: node.property("Address").into(),
                comment: comment_in(node, "Comment", culture),
                ..Tag::default()
            }),
            _ => {}
        }
    }
    Ok(out)
}

/// Between the texts of several languages: `\u{1}en-GB\u{2}text\u{1}sv-SE\u{2}text`.
const LANGUAGE: char = '\u{1}';
const TEXT: char = '\u{2}';

/// One text when all languages say the same, else all of them, that of the project first.
pub fn chosen<'a>(texts: impl Iterator<Item = (&'a str, &'a str)>, culture: &str) -> String {
    let mut texts: Vec<(&str, &str)> = texts
        .map(|(c, t)| (c, t.trim()))
        .filter(|(_, t)| !t.is_empty())
        .collect();
    texts.sort_by_key(|(c, _)| *c != culture);
    let Some((_, first)) = texts.first() else {
        return String::new();
    };
    if texts.iter().all(|(_, t)| t == first) {
        return first.to_string();
    }
    let all = texts.iter();
    all.map(|(c, t)| format!("{LANGUAGE}{c}{TEXT}{t}"))
        .collect()
}

/// One of the languages of a text, the first one when it has not the wanted one.
pub fn in_language<'a>(text: &'a str, language: &str) -> &'a str {
    if !text.starts_with(LANGUAGE) {
        return text;
    }
    let mut all = text
        .split(LANGUAGE)
        .filter_map(|part| part.split_once(TEXT));
    let first = all.clone().next();
    let own = all.find(|(c, _)| *c == language);
    own.or(first).map_or("", |(_, t)| t)
}

pub fn comment_in(object: &Node, composition: &str, culture: &str) -> String {
    let lists = object.all("ObjectList").flat_map(|l| &l.children);
    let texts = lists.filter(|n| n.attr("CompositionName") == Some(composition));
    let items = texts
        .flat_map(|t| t.all("ObjectList"))
        .flat_map(|l| &l.children);
    chosen(
        items.map(|i| (i.property("Culture"), i.property("Text"))),
        culture,
    )
}

fn member_comment(member: &Node, culture: &str) -> String {
    let texts = member.all("Comment").flat_map(|c| &c.children);
    chosen(
        texts.map(|t| (t.attr("Lang").unwrap_or_default(), t.text.as_str())),
        culture,
    )
}

fn sections(interface: Option<&Node>, culture: &str) -> Vec<Section> {
    let all = interface.into_iter().flat_map(|s| s.all("Section"));
    all.map(|s| Section {
        name: s.attr("Name").unwrap_or_default().into(),
        members: s.all("Member").map(|m| member(m, culture)).collect(),
    })
    .collect()
}

fn member(node: &Node, culture: &str) -> Member {
    let access = access_of(node);
    let no = [
        (access.accessible, 'a'),
        (access.writable, 'w'),
        (access.visible, 'v'),
    ];
    // The parts of a data type stand in sections of their own.
    let inner = node
        .all("Sections")
        .flat_map(|s| s.all("Section"))
        .flat_map(|s| s.all("Member"));
    Member {
        name: node.attr("Name").unwrap_or_default().into(),
        r#type: node.attr("Datatype").unwrap_or_default().into(),
        start: node
            .child("StartValue")
            .map_or(String::new(), |v| v.text.trim().into()),
        comment: member_comment(node, culture),
        retain: access.retain,
        setpoint: access.setpoint,
        no: no.iter().filter(|(yes, _)| !yes).map(|(_, c)| c).collect(),
        elements: node
            .all("Subelement")
            .filter_map(|e| {
                let value = e.child("StartValue")?.text.trim().to_string();
                Some((e.attr("Path")?.to_string(), value))
            })
            .collect(),
        members: node
            .all("Member")
            .chain(inner)
            .map(|m| member(m, culture))
            .collect(),
    }
}

fn source(unit: &Node) -> Option<&Node> {
    let list = unit.child("AttributeList")?;
    list.child("NetworkSource")?.children.first()
}

fn net(unit: &Node, culture: &str) -> Net {
    let mut out = Net {
        title: comment_in(unit, "Title", culture),
        comment: comment_in(unit, "Comment", culture),
        language: unit.property("ProgrammingLanguage").into(),
        ..Net::default()
    };
    match source(unit) {
        Some(s) if s.name == "FlgNet" => out.graph = Some(graph(s)),
        Some(s) if s.name == "StatementList" => out.text = Some(statements(s, culture)),
        Some(s) if s.name == "StructuredText" => {
            let mut text = String::new();
            s.children.iter().for_each(|n| scl(n, &mut text));
            out.text = Some(text);
        }
        _ => {}
    }
    out
}

// ---------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------

/// Whether TIA Portal writes the name without quotes behind a dot.
fn plain(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn slice(modifier: &str) -> String {
    format!(".%{}", modifier.to_uppercase())
}

fn component(node: &Node, first: bool, local: bool, out: &mut String) {
    let name = node.attr("Name").unwrap_or_default();
    match (first, local, plain(name)) {
        (true, true, true) => out.push_str(&format!("#{name}")),
        (true, true, false) => out.push_str(&format!("#\"{name}\"")),
        // TIA Portal keeps the two as tags.
        (true, false, _) if ["TRUE", "FALSE"].contains(&name) => out.push_str(name),
        (true, false, _) => out.push_str(&format!("\"{name}\"")),
        (false, _, true) => out.push_str(name),
        (false, _, false) => out.push_str(&format!("\"{name}\"")),
    }
    if node.attr("AccessModifier") == Some("Array") {
        let index: Vec<String> = node.all("Access").map(operand).collect();
        out.push_str(&format!("[{}]", index.join(", ")));
    }
    if let Some(modifier) = node.attr("SliceAccessModifier") {
        out.push_str(&slice(modifier));
    }
}

fn symbol(node: &Node, scope: &str) -> String {
    let mut out = String::new();
    let local = matches!(scope, "LocalVariable" | "LocalConstant");
    for (i, part) in node.all("Component").enumerate() {
        if i > 0 {
            out.push('.');
        }
        component(part, i == 0, local, &mut out);
    }
    out
}

fn width(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "bool" | "bit" => "",
        "byte" | "sint" | "usint" | "char" => "B",
        "word" | "int" | "uint" => "W",
        "dword" | "dint" | "udint" | "real" | "time" | "double" => "D",
        _ => "?",
    }
}

/// An absolute address such as `%DB5.DBW2` or `%MD20`.
fn absolute(node: &Node) -> String {
    let bits: u32 = node
        .attr("BitOffset")
        .and_then(|b| b.parse().ok())
        .unwrap_or_default();
    let kind = node.attr("Type").unwrap_or_default();
    let at = match width(kind) {
        "" => format!("X{}.{}", bits / 8, bits % 8),
        w => format!("{w}{}", bits / 8),
    };
    let short = at.trim_start_matches('X');
    let area = node.attr("Area").unwrap_or_default();
    match (area, node.attr("BlockNumber")) {
        ("DB", Some(n)) => format!("%DB{n}.DB{at}"),
        ("DB", None) => format!("%DB{at}"),
        ("Memory", _) => format!("%M{short}"),
        ("Input", _) => format!("%I{short}"),
        ("Output", _) => format!("%Q{short}"),
        ("PeripheryInput", _) => format!("%I{short}:P"),
        ("PeripheryOutput", _) => format!("%Q{short}:P"),
        ("Local", _) => format!("%L{short}"),
        ("Timer", _) => format!("%T{bits}"),
        ("Counter", _) => format!("%C{bits}"),
        (area, _) => format!("{area} {at}"),
    }
}

fn indirect(node: &Node) -> String {
    let area = match node.attr("Area").unwrap_or_default() {
        "Local" => "L",
        "Memory" => "M",
        "Input" => "I",
        "Output" => "Q",
        "DB" => "DB",
        "DI" => "DI",
        _ => "",
    };
    let w = width(node.attr("Width").unwrap_or_default());
    if let Some(register) = node.attr("Register") {
        let bits: u32 = node
            .attr("BitOffset")
            .and_then(|b| b.parse().ok())
            .unwrap_or_default();
        return format!("{area}{w}[{register}, P#{}.{}]", bits / 8, bits % 8);
    }
    let inner: Vec<String> = node.all("Access").map(operand).collect();
    format!("{area}{w}[{}]", inner.join(", "))
}

fn constant(node: &Node, scope: &str) -> String {
    if let Some(name) = node.attr("Name") {
        return match scope {
            "LocalConstant" => format!("#{name}"),
            _ => format!("\"{name}\""),
        };
    }
    let value = node.child("ConstantValue").map_or("", |v| v.text.as_str());
    value.to_string()
}

/// The text of an operand as the editors of TIA Portal show it.
pub fn operand(access: &Node) -> String {
    let scope = access.attr("Scope").unwrap_or_default();
    let Some(node) = access.children.iter().find(|n| n.name != "LineComment") else {
        return String::new();
    };
    match node.name.as_str() {
        "Symbol" => symbol(node, scope),
        "Constant" => constant(node, scope),
        "Address" => absolute(node),
        "Indirect" => indirect(node),
        "Label" => node.attr("Name").unwrap_or_default().into(),
        "CallInfo" | "Instruction" => node.attr("Name").unwrap_or_default().into(),
        other => format!("<{other}>"),
    }
}

fn instance(node: &Node) -> String {
    let Some(instance) = node.child("Instance") else {
        return String::new();
    };
    symbol(instance, instance.attr("Scope").unwrap_or_default())
}

// ---------------------------------------------------------------------------
// LAD and FBD
// ---------------------------------------------------------------------------

fn uid(node: &Node) -> u32 {
    let id = node.attr("UId").and_then(|id| id.parse().ok());
    id.unwrap_or_default()
}

pub fn graph(source: &Node) -> Graph {
    let mut out = Graph::default();
    let mut operands: HashMap<u32, String> = HashMap::new();
    let mut at: HashMap<u32, usize> = HashMap::new();
    for node in source.all("Parts").flat_map(|p| &p.children) {
        let id = uid(node);
        if node.name == "Access" {
            operands.insert(id, operand(node));
            continue;
        }
        let info = node.child("CallInfo");
        let named = info.unwrap_or(node);
        let mut part = Part {
            id,
            name: named.attr("Name").unwrap_or_default().into(),
            call: info
                .and_then(|i| i.attr("BlockType"))
                .unwrap_or_default()
                .into(),
            instance: instance(named),
            ..Part::default()
        };
        for choice in named.all("TemplateValue") {
            let name = choice.attr("Name").unwrap_or_default();
            let value = choice.text.trim();
            match choice.attr("Type") {
                Some("Cardinality") => part.card = value.parse().ok(),
                _ => part.choices.push((name.into(), value.into())),
            }
        }
        let own = |n: &Node, key: &str| n.attr(key).unwrap_or_default().to_string();
        part.pins = named
            .all("Parameter")
            .map(|p| (own(p, "Name"), own(p, "Section"), own(p, "Type")))
            .collect();
        part.negated = node.all("Negated").map(|n| own(n, "Name")).collect();
        at.insert(id, out.parts.len());
        out.parts.push(part);
    }
    let pin = |n: &Node| (uid(n), n.attr("Name").unwrap_or_default().to_string());
    for wire in source.all("Wires").flat_map(|w| &w.children) {
        let mut ends = wire.children.iter();
        let Some(first) = ends.next() else { continue };
        let ends: Vec<&Node> = ends.collect();
        match first.name.as_str() {
            "IdentCon" => {
                let text = operands.get(&uid(first)).cloned().unwrap_or_default();
                for end in ends.iter().filter(|e| e.name == "NameCon") {
                    let (id, name) = pin(end);
                    let part = at.get(&id).and_then(|i| out.parts.get_mut(*i));
                    if let Some(part) = part {
                        part.reads.insert(name, text.clone());
                    }
                }
            }
            "NameCon" | "Powerrail" => {
                let (from, name) = match first.name.as_str() {
                    "NameCon" => pin(first),
                    _ => (0, String::new()),
                };
                for end in ends {
                    match end.name.as_str() {
                        "NameCon" => {
                            let (to, into) = pin(end);
                            out.wires.push((from, name.clone(), to, into));
                        }
                        "IdentCon" => {
                            let text = operands.get(&uid(end)).cloned().unwrap_or_default();
                            let part = at.get(&from).and_then(|i| out.parts.get_mut(*i));
                            if let Some(part) = part {
                                part.writes.entry(name.clone()).or_default().push(text);
                            }
                        }
                        _ => {
                            let part = at.get(&from).and_then(|i| out.parts.get_mut(*i));
                            if let Some(part) = part {
                                part.open.push(name.clone());
                            }
                        }
                    }
                }
            }
            // An input without anything.
            _ => {
                for end in ends.iter().filter(|e| e.name == "NameCon") {
                    let (id, name) = pin(end);
                    if let Some(part) = at.get(&id).and_then(|i| out.parts.get_mut(*i)) {
                        part.open.push(name);
                    }
                }
            }
        }
    }
    let labels = source.all("Labels").flat_map(|l| &l.children);
    out.labels = labels
        .filter_map(|l| Some(l.child("Label")?.attr("Name")?.to_string()))
        .collect();
    out
}

// ---------------------------------------------------------------------------
// STL
// ---------------------------------------------------------------------------

fn words(node: &Node, culture: &str) -> String {
    let mut texts = node.all("Text").map(|t| t.text.as_str());
    if let Some(text) = texts.next() {
        return text.trim_end().to_string();
    }
    member_comment(node, culture)
}

/// The mnemonics that TIA Portal shows for the tokens of its files.
fn mnemonic(token: &str) -> String {
    let compare = |op: &str| match op {
        "EQ" => Some("=="),
        "NE" => Some("<>"),
        "GT" => Some(">"),
        "LT" => Some("<"),
        "GE" => Some(">="),
        "LE" => Some("<="),
        "ADD" => Some("+"),
        "SUB" => Some("-"),
        "MUL" => Some("*"),
        "DIV" => Some("/"),
        _ => None,
    };
    if let Some((op, kind)) = token.split_once('_') {
        if let (Some(sign), "I" | "D" | "R") = (compare(op), kind) {
            return format!("{sign}{kind}");
        }
    }
    let shown = match token {
        "Assign" => "=",
        "Rise" => "FP",
        "Fall" => "FN",
        "Extend" => "SE",
        "Free" => "FR",
        "OffDelay" => "SF",
        "Retentive" => "SS",
        "OnDelay" => "SD",
        "Pulse" => "SP",
        "OPEN_DB" => "OPN",
        "OPEN_DI" => "OPNDI",
        "ADD" => "+",
        "ADDAR1" => "+AR1",
        "ADDAR2" => "+AR2",
        "RND_M" => "RND-",
        "RND_P" => "RND+",
        "BRACKET" => ")",
        "MCR_BRACK" => "MCR(",
        "BRACK_MCR" => ")MCR",
        "ABS_R" => "ABS",
        "MOD_D" => "MOD",
        "LAR1_ACCU1" => "LAR1",
        "LAR2_ACCU1" => "LAR2",
        "TAR1_ACCU1" => "TAR1",
        "TAR2_ACCU1" => "TAR2",
        other => other,
    };
    match shown.split_once('_') {
        Some((op, "BRACK")) => format!("{op}("),
        Some((op @ ("INV" | "NEG"), kind)) => format!("{op}{kind}"),
        // `L_DBLG`, `NOP_0`, `LAR1_AR2`
        Some((op, rest)) => format!("{op} {rest}"),
        None => shown.into(),
    }
}

fn statements(source: &Node, culture: &str) -> String {
    let mut lines = Vec::new();
    for line in source.all("StlStatement") {
        let token = line
            .child("StlToken")
            .and_then(|t| t.attr("Text"))
            .unwrap_or_default();
        let access = line.child("Access");
        let label = line
            .child("LabelDeclaration")
            .and_then(|l| l.child("Label")?.attr("Name"));
        let comment = line
            .all("LineComment")
            .chain(access.into_iter().flat_map(|a| a.all("LineComment")))
            .map(|c| words(c, culture))
            .find(|t| !t.is_empty());
        let mut text = label.map_or(String::new(), |l| format!("{l}:"));
        match token {
            "COMMENT" => {
                lines.push(format!("//{}", comment.unwrap_or_default()));
                continue;
            }
            "EMPTY_LINE" => {
                lines.push(text);
                continue;
            }
            _ => {}
        }
        while text.chars().count() < 7 {
            text.push(' ');
        }
        text.push_str(&mnemonic(token));
        if let Some(access) = access {
            while text.chars().count() < 13 {
                text.push(' ');
            }
            text.push(' ');
            text.push_str(&operand(access));
            let call = access
                .children
                .iter()
                .find(|c| ["Instruction", "CallInfo"].contains(&c.name.as_str()));
            if let Some(call) = call {
                let of = instance(call);
                if !of.is_empty() {
                    text.push_str(&format!(", {of}"));
                }
            }
            if let Some(comment) = &comment {
                text.push_str(&format!("  //{comment}"));
            }
            lines.push(text);
            for p in call.into_iter().flat_map(|c| c.all("Parameter")) {
                let value = p.child("Access").map(operand).unwrap_or_default();
                let name = p.attr("Name").unwrap_or_default();
                lines.push(format!("              {name:<12} := {value}"));
            }
            continue;
        }
        if let Some(comment) = &comment {
            text.push_str(&format!("  //{comment}"));
        }
        lines.push(text);
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// SCL
// ---------------------------------------------------------------------------

fn times(node: &Node) -> usize {
    let n = node.attr("Num").and_then(|n| n.parse().ok()).unwrap_or(1);
    std::cmp::min(n, 1000)
}

/// The file has every token of the text in its order, also the blanks.
fn scl(node: &Node, out: &mut String) {
    let all = |out: &mut String| node.children.iter().for_each(|n| scl(n, out));
    match node.name.as_str() {
        "Token" => out.push_str(node.attr("Text").unwrap_or_default()),
        "Blank" => out.push_str(&" ".repeat(times(node))),
        "NewLine" => out.push_str(&"\n".repeat(times(node))),
        "LineComment" => {
            let words: String = node.all("Text").map(|t| t.text.as_str()).collect();
            if node.attr("Inserted") == Some("true") {
                out.push_str(&format!("(*{words}*)"));
            } else {
                out.push_str(&format!("//{words}"));
            }
        }
        "Comment" => {
            let words: String = node.all("Text").map(|t| t.text.as_str()).collect();
            out.push_str(&format!("(*{words}*)"));
        }
        "Text" => out.push_str(&node.text),
        "Access" => {
            let scope = node.attr("Scope").unwrap_or_default();
            for child in &node.children {
                match child.name.as_str() {
                    "Symbol" => scl_symbol(child, scope, out),
                    "Constant" => match child.attr("Name") {
                        Some(_) => out.push_str(&constant(child, scope)),
                        None => child.children.iter().for_each(|n| scl(n, out)),
                    },
                    "Address" => out.push_str(&absolute(child)),
                    "CallInfo" | "Instruction" => scl_call(child, out),
                    _ => scl(child, out),
                }
            }
        }
        "ConstantValue" => out.push_str(&node.text),
        "ConstantType" | "IntegerAttribute" | "StringAttribute" | "BooleanAttribute"
        | "TemplateValue" => {}
        "Parameter" => {
            out.push_str(node.attr("Name").unwrap_or_default());
            all(out);
        }
        _ => all(out),
    }
}

fn scl_symbol(node: &Node, scope: &str, out: &mut String) {
    let local = matches!(scope, "LocalVariable" | "LocalConstant");
    let mut first = true;
    for child in &node.children {
        if child.name != "Component" {
            scl(child, out);
            continue;
        }
        let name = child.attr("Name").unwrap_or_default();
        let quoted = !plain(name) || (first && !local);
        if first && local {
            out.push('#');
        }
        match quoted && !(first && ["TRUE", "FALSE"].contains(&name)) {
            true => out.push_str(&format!("\"{name}\"")),
            false => out.push_str(name),
        }
        // The brackets of an array, with everything between them.
        child.children.iter().for_each(|n| scl(n, out));
        if let Some(modifier) = child.attr("SliceAccessModifier") {
            out.push_str(&slice(modifier));
        }
        first = false;
    }
}

fn scl_call(node: &Node, out: &mut String) {
    let of = instance(node);
    match node.attr("Name") {
        _ if !of.is_empty() => out.push_str(&of),
        Some(name) if node.name == "CallInfo" => out.push_str(&format!("\"{name}\"")),
        Some(name) => out.push_str(name),
        None => {}
    }
    let rest = node.children.iter().filter(|c| c.name != "Instance");
    rest.for_each(|n| scl(n, out));
}

// ---------------------------------------------------------------------------
// GRAPH
// ---------------------------------------------------------------------------

fn sequence(source: &Node) -> Sequence {
    let mut out = Sequence::default();
    let number = |n: &Node, key: &str| -> u32 {
        let value = n.attr(key).and_then(|v| v.parse().ok());
        value.unwrap_or_default()
    };
    let name = |n: &Node| n.attr("Name").unwrap_or_default().to_string();
    let net = |n: &Node| n.child("FlgNet").map(graph);
    let permanent = |kind: &str| -> Vec<Net> {
        let all = source.all(kind).flat_map(|p| p.all("PermanentOperation"));
        all.map(|p| Net {
            language: p.attr("ProgrammingLanguage").unwrap_or_default().into(),
            graph: net(p),
            ..Net::default()
        })
        .collect()
    };
    out.before = permanent("PreOperations");
    out.after = permanent("PostOperations");
    for sequence in source.all("Sequence") {
        for step in sequence.all("Steps").flat_map(|s| s.all("Step")) {
            let actions = step.all("Actions").flat_map(|a| a.all("Action"));
            let actions = actions.map(|a| {
                let mut text = String::new();
                a.children.iter().for_each(|n| scl(n, &mut text));
                let mark = |key: &str| a.attr(key).unwrap_or_default();
                let lock = if mark("Interlock") == "true" {
                    "-(C)-"
                } else {
                    ""
                };
                let head = format!("{lock} {} {}", mark("Event"), mark("Qualifier"));
                (head.trim().to_string(), text.trim().to_string())
            });
            let mut conditions = Vec::new();
            for kind in ["Supervisions", "Interlocks"] {
                let all = step.all(kind).flat_map(|k| &k.children);
                conditions.extend(all.filter_map(|c| Some((c.name.clone(), net(c)?))));
            }
            out.steps.push(Step {
                number: number(step, "Number"),
                name: name(step),
                init: step.attr("Init") == Some("true"),
                actions: actions.collect(),
                conditions,
            });
        }
        let transitions = sequence
            .all("Transitions")
            .flat_map(|t| t.all("Transition"));
        for t in transitions {
            out.transitions.push(Transition {
                number: number(t, "Number"),
                name: name(t),
                language: t.attr("ProgrammingLanguage").unwrap_or_default().into(),
                graph: net(t),
            });
        }
        let end = |n: &Node| {
            let node = n.children.first()?;
            let number = node.attr("Number").unwrap_or_default();
            Some(match node.name.as_str() {
                "StepRef" => format!("S{number}"),
                "TransitionRef" => format!("T{number}"),
                "BranchRef" => format!("B{number}"),
                _ => return None,
            })
        };
        for link in sequence.all("Connections").flat_map(|c| &c.children) {
            let from = link.child("NodeFrom").and_then(end);
            let to = link.child("NodeTo").and_then(end);
            if let (Some(from), Some(to)) = (from, to) {
                out.links.push((from, to));
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::json;

    fn block(language: &str, source: &str) -> String {
        format!(
            r#"<Document><SW.Blocks.FB ID="0"><AttributeList><HeaderAuthor>AB</HeaderAuthor><Interface><Sections xmlns="i"><Section Name="Input"><Member Name="Start" Datatype="Bool" Remanence="Retain"><Comment><MultiLanguageText Lang="sv-SE">Starta</MultiLanguageText><MultiLanguageText Lang="en-GB">Start it</MultiLanguageText></Comment></Member><Member Name="Dane" Datatype="&quot;Typ&quot;"><Sections><Section Name="None"><Member Name="A" Datatype="Array[0..1] of Int"><Subelement Path="1"><StartValue>7</StartValue></Subelement></Member></Section></Sections></Member></Section></Sections></Interface><Name>Napęd</Name></AttributeList><ObjectList><SW.Blocks.CompileUnit ID="1"><AttributeList><NetworkSource>{source}</NetworkSource><ProgrammingLanguage>{language}</ProgrammingLanguage></AttributeList><ObjectList><MultilingualText ID="2" CompositionName="Title"><ObjectList><MultilingualTextItem ID="3"><AttributeList><Culture>en-GB</Culture><Text>Drive</Text></AttributeList></MultilingualTextItem></ObjectList></MultilingualText></ObjectList></SW.Blocks.CompileUnit></ObjectList></SW.Blocks.FB></Document>"#
        )
    }

    #[test]
    fn a_block_is_edited_taken_back_and_kept_over_a_refresh() {
        let answer = |same: bool| {
            json!({"project": "P", "cpus": [{"name": "PLC", "entries": [
                {"kind": "block", "name": "Main", "class": "OB", "number": 1, "stamp": "1", "same": same},
                {"kind": "block", "name": "Locked", "class": "FC", "number": 1, "protected": true}]}]})
        };
        let mut mirror = build(&answer(false), None, &|_| Err(String::new()), &|_| {});
        let titled = |t: &str| Body {
            title: t.into(),
            ..Body::default()
        };
        mirror.cpus[0].items[0].body = Some(titled("TIA"));
        let draft = |id, name: &str, title: &str| Draft {
            id,
            name: name.into(),
            class: "FC".into(),
            body: titled(title),
            ..Draft::default()
        };
        assert_eq!(mirror.edit(draft(Some(1), "Else", "one")), Ok(1));
        assert_eq!(mirror.edit(draft(Some(1), "Else", "two")), Ok(1));
        assert_eq!(mirror.edit(draft(None, "New", "mine")), Ok(3));
        assert!(mirror
            .edit(draft(None, "main", ""))
            .unwrap_err()
            .starts_with("NAME_TAKEN"));
        assert!(mirror
            .edit(draft(Some(2), "Locked", ""))
            .unwrap_err()
            .starts_with("READ_ONLY"));
        let main = mirror.item(1).unwrap();
        assert_eq!(
            (main.name.as_str(), main.edited),
            ("Main", true),
            "TIA Portal knows it by its name"
        );
        assert_eq!(mirror.item(3).unwrap().number, 2, "the next free number");

        let mut fresh = build(
            &answer(true),
            Some(&mirror),
            &|_| Err(String::new()),
            &|_| {},
        );
        let names: Vec<_> = fresh.cpus[0]
            .items
            .iter()
            .map(|i| (i.name.as_str(), i.edited))
            .collect();
        assert_eq!(names, [("Main", true), ("Locked", false), ("New", true)]);
        let title = |m: &Mirror| m.cpus[0].items[0].body.as_ref().unwrap().title.clone();
        assert_eq!(title(&fresh), "two");
        fresh.revert(1).unwrap();
        assert_eq!(
            (title(&fresh).as_str(), fresh.cpus[0].items[0].edited),
            ("TIA", false)
        );
        fresh.revert(3).unwrap();
        assert_eq!(fresh.cpus[0].items.len(), 2);
        assert!(fresh.revert(1).is_err(), "nothing is left to take back");
    }

    #[test]
    fn an_interface_keeps_types_comments_and_elements() {
        let body = body(&block("FBD", ""), "en-GB").unwrap();
        assert_eq!(body.facts["HeaderAuthor"], "AB");
        let members = &body.sections[0].members;
        let comment = &members[0].comment;
        assert_eq!(in_language(comment, "en-GB"), "Start it");
        assert_eq!(in_language(comment, "sv-SE"), "Starta");
        let same = [("a", "x"), ("b", "x "), ("c", "")].into_iter();
        assert_eq!(chosen(same, "b"), "x");
        assert!(members[0].retain);
        assert_eq!(members[1].members[0].elements[0], ("1".into(), "7".into()));
        assert_eq!(body.networks[0].title, "Drive");
        // One that the text does not have takes the first.
        assert_eq!(in_language(&members[0].comment, "pl-PL"), "Start it");
    }

    #[test]
    fn a_network_becomes_parts_wires_and_operands() {
        let source = r#"<FlgNet xmlns="f"><Parts><Access Scope="GlobalVariable" UId="21"><Symbol><Component Name="DB 1" /><Component Name="Tab" AccessModifier="Array"><Access Scope="LocalVariable"><Symbol><Component Name="i" /></Symbol></Access></Component><Component Name="9x" SliceAccessModifier="x3" /></Symbol></Access><Access Scope="LocalVariable" UId="22"><Symbol><Component Name="Q" /></Symbol></Access><Part Name="A" UId="30"><TemplateValue Name="Card" Type="Cardinality">2</TemplateValue><Negated Name="in2" /></Part><Call UId="31"><CallInfo Name="Silnik" BlockType="FB"><Instance Scope="GlobalVariable" UId="32"><Component Name="Silnik_DB" /></Instance><Parameter Name="On" Section="Input" Type="Bool" /><Parameter Name="Run" Section="Output" Type="Bool" /></CallInfo></Call></Parts><Wires><Wire UId="40"><IdentCon UId="21" /><NameCon UId="30" Name="in1" /></Wire><Wire UId="41"><Powerrail /><NameCon UId="31" Name="en" /></Wire><Wire UId="42"><NameCon UId="30" Name="out" /><NameCon UId="31" Name="On" /></Wire><Wire UId="43"><NameCon UId="31" Name="Run" /><IdentCon UId="22" /></Wire><Wire UId="44"><OpenCon UId="50" /><NameCon UId="30" Name="in2" /></Wire></Wires></FlgNet>"#;
        let body = body(&block("FBD", source), "en-GB").unwrap();
        let graph = body.networks[0].graph.as_ref().unwrap();
        let (gate, call) = (&graph.parts[0], &graph.parts[1]);
        assert_eq!((gate.card, gate.negated[0].as_str()), (Some(2), "in2"));
        assert_eq!(gate.reads["in1"], r#""DB 1".Tab[#i]."9x".%X3"#);
        assert_eq!(gate.open, ["in2"]);
        assert_eq!(call.instance, r#""Silnik_DB""#);
        assert_eq!(call.writes["Run"], ["#Q"]);
        assert_eq!(graph.wires[0], (0, "".into(), 31, "en".into()));
        assert_eq!(graph.wires[1], (30, "out".into(), 31, "On".into()));
    }

    #[test]
    fn stl_has_the_mnemonics_of_the_editor() {
        let line = |token: &str, more: &str| {
            format!(r#"<StlStatement UId="1">{more}<StlToken Text="{token}" /></StlStatement>"#)
        };
        let local =
            r##"<Access Scope="LocalVariable"><Symbol><Component Name="x" /></Symbol></Access>"##;
        let source = format!(
            "<StatementList>{}{}{}{}{}{}{}</StatementList>",
            line("COMMENT", "<LineComment><Text> Uwaga</Text></LineComment>"),
            line(
                "L_DBNO",
                r#"<LabelDeclaration><Label Name="M1" /></LabelDeclaration>"#
            ),
            line("EQ_I", ""),
            line("A_BRACK", ""),
            line("Assign", local),
            line(
                "T",
                r#"<Access Scope="Address"><Indirect Width="Word" Area="Local" Register="AR1" BitOffset="20" /></Access>"#
            ),
            line(
                "L",
                r#"<Access Scope="Address"><Address Area="DB" Type="Word" BitOffset="16" BlockNumber="5" /></Access>"#
            ),
        );
        let body = body(&block("STL", &source), "en-GB").unwrap();
        let text = body.networks[0].text.clone().unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines,
            [
                "// Uwaga",
                "M1:    L DBNO",
                "       ==I",
                "       A(",
                "       =      #x",
                "       T      LW[AR1, P#2.4]",
                "       L      %DB5.DBW2",
            ]
        );
    }

    #[test]
    fn scl_is_written_token_by_token() {
        let source = r#"<StructuredText><Token Text="IF" UId="1" /><Blank UId="2" /><Access Scope="LocalVariable" UId="3"><Symbol UId="4"><Component Name="a" UId="5"><Token Text="[" UId="6" /><Access Scope="LiteralConstant" UId="7"><Constant UId="8"><ConstantValue UId="9">1</ConstantValue></Constant></Access><Token Text="]" UId="10" /></Component><Token Text="." UId="11" /><Component Name="b c" UId="12" /></Symbol></Access><NewLine Num="2" UId="13" /><LineComment UId="14"><Text UId="15"> ok</Text></LineComment><NewLine UId="16" /><LineComment Inserted="true" UId="17"><Text UId="18">x</Text></LineComment><Access Scope="Call" UId="19"><CallInfo Name="Fn" BlockType="FC" UId="20"><Token Text="(" UId="21" /><Parameter Name="p" UId="22"><Blank UId="23" /><Token Text=":=" UId="24" /><Blank UId="25" /><Access Scope="GlobalVariable" UId="26"><Symbol UId="27"><Component Name="T" UId="28" /></Symbol></Access></Parameter><Token Text=")" UId="29" /></CallInfo></Access><Token Text=";" UId="30" /></StructuredText>"#;
        let body = body(&block("SCL", source), "en-GB").unwrap();
        assert_eq!(
            body.networks[0].text.as_deref(),
            Some("IF #a[1].\"b c\"\n\n// ok\n(*x*)\"Fn\"(p := \"T\");")
        );
    }

    #[test]
    fn a_sequence_has_steps_transitions_and_links() {
        let source = r#"<Graph xmlns="g"><PreOperations /><Sequence><Steps><Step Number="1" Name="Czekaj" Init="true"><Actions><Action Event="S1" Qualifier="N"><Access Scope="LocalVariable"><Symbol><Component Name="M" /></Symbol></Access></Action></Actions><Supervisions /><Interlocks /></Step></Steps><Transitions><Transition Number="1" Name="Dalej" ProgrammingLanguage="LAD"><FlgNet><Parts><Part Name="TrCoil" UId="1" /></Parts><Wires /></FlgNet></Transition></Transitions><Branches /><Connections><Connection><NodeFrom><StepRef Number="1" /></NodeFrom><NodeTo><TransitionRef Number="1" /></NodeTo><LinkType>Direct</LinkType></Connection></Connections></Sequence><PostOperations /></Graph>"#;
        let body = body(&block("GRAPH", source), "en-GB").unwrap();
        let sequence = body.sequence.unwrap();
        assert!(sequence.steps[0].init);
        assert_eq!(sequence.steps[0].actions[0], ("S1 N".into(), "#M".into()));
        assert_eq!(sequence.transitions[0].language, "LAD");
        assert_eq!(sequence.links, [("S1".to_string(), "T1".to_string())]);
    }

    #[test]
    fn a_refused_block_stays_in_the_list_with_its_reason() {
        let answer = json!({"project": "P", "culture": "en-GB", "devices": [], "cpus": [{"name": "PLC", "entries": [
            {"kind": "block", "name": "A", "class": "FB", "number": 3, "file": "00001.xml"},
            {"kind": "block", "name": "F", "class": "FB", "number": 4, "error": "not permitted"},
            {"kind": "block", "name": "B", "class": "FC", "number": 5, "file": "00002.xml"},
        ]}]});
        let read = |file: &str| match file {
            "00001.xml" => Ok(block("FBD", "")),
            _ => Ok("<broken".to_string()),
        };
        let mirror = build(&answer, None, &read, &|_| {});
        let items = &mirror.cpus[0].items;
        assert!(items[0].body.is_some() && items[0].error.is_empty());
        assert_eq!(items[1].error, "not permitted");
        assert!(items[2].body.is_none() && !items[2].error.is_empty());
        assert!(mirror.index().cpus[0]
            .items
            .iter()
            .all(|i| i.body.is_none()));
        assert_eq!(mirror.item(3).unwrap().name, "B");
        let text = serde_json::to_string(&mirror).unwrap();
        assert_eq!(serde_json::from_str::<Mirror>(&text).unwrap(), mirror);
    }

    #[test]
    fn the_data_of_a_drive_stays_until_it_is_read_again() {
        let station = |drive: serde_json::Value| json!([{"name": "S", "items": [{"name": "CU", "position": 1, "type": "x", "drive": drive}]}]);
        let old = station(json!([1]));
        let mut new = json!([{"name": "S", "items": [{"name": "CU", "position": 1, "type": "x"}]}]);
        keep_drives(&old, &mut new);
        assert_eq!(new, old);
        let mut fresh = station(json!([2]));
        keep_drives(&old, &mut fresh);
        assert_eq!(fresh, station(json!([2])));
        // Another module in the slot has nothing from the old one.
        let mut other =
            json!([{"name": "S", "items": [{"name": "CU", "position": 1, "type": "y"}]}]);
        keep_drives(&old, &mut other);
        assert!(!other.to_string().contains("drive"));
    }

    #[test]
    fn what_is_unchanged_comes_from_the_import_before() {
        let entry = |name: &str, more: serde_json::Value| {
            let mut entry =
                json!({"kind": "block", "name": name, "class": "FB", "number": 1, "stamp": "1"});
            entry
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            entry
        };
        let answer = |entries: Vec<serde_json::Value>, hardware: bool| {
            json!({"project": "P", "culture": "en-GB", "hardware": hardware, "devices": [hardware],
                "cpus": [{"name": "PLC", "entries": entries}]})
        };
        let read = |file: &str| Ok(block(file.trim_end_matches(".xml"), ""));
        let file = |language: &str| json!({ "file": format!("{language}.xml") });
        let first = build(
            &answer(
                vec![
                    entry("A", file("FBD")),
                    entry("B", file("FBD")),
                    entry("C", file("FBD")),
                ],
                true,
            ),
            None,
            &read,
            &|_| {},
        );
        let second = build(
            &answer(
                vec![
                    entry("A", json!({"same": true})),
                    entry("B", file("LAD")),
                    entry("D", file("FBD")),
                ],
                false,
            ),
            Some(&first),
            &read,
            &|_| {},
        );
        let items = &second.cpus[0].items;
        assert_eq!(items[0].body, first.cpus[0].items[0].body);
        assert_eq!(second.devices, json!([true]));
        let found = changes(&first, &second);
        assert_eq!(found.added, ["D [FB1]"]);
        assert_eq!(found.changed, ["B [FB1]"]);
        assert_eq!(found.removed, ["C [FB1]"]);
    }
}
