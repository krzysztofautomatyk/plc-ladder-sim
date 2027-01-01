//! A read project as it is kept and handed out.

use super::*;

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
    /// Made in the application; only in the list, which has no `original`.
    #[serde(skip_serializing_if = "is_false")]
    pub made: bool,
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
impl Table {
    /// Without the rows, of which there can be a hundred thousand.
    pub(super) fn info(&self) -> Self {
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
