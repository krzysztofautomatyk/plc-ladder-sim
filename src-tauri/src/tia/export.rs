//! A project of the editor as SimaticML, the XML that TIA Portal imports.
//!
//! What cannot be said in it with the same meaning is an error, never left out in
//! silence. The files are the same for the same project.

mod data;
mod logic;
mod members;
mod net;
mod operands;
mod tags;

use members::*;
use net::*;
pub use operands::automatic_double;

use super::model::{keys, metadata_of, vars_of, Findings, Level, Project, Unit, UnitKind, Var};
use super::model::{DATA_BLOCK, EDGE_BLOCK, SKIPPED};
use super::xml::{self, escape, Node};
use crate::plc::compiler::{Address, CmpOp, LadderElement, MathOp, MemArea, NumType, Rung};
use crate::plc::siemens::{format_double, format_siemens, instance_of};
use crate::plc::symbols::{DataType, PlcSymbol, SiemensTag};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What the XML depends on in the project that receives it.
#[derive(Debug, Clone)]
pub struct Target {
    /// Of TIA Portal, for example 19.
    pub version: u32,
    /// Language of the comments, for example `en-US`.
    pub culture: String,
    /// Blocks that are there already: class (`FC`, `DB`), number and name.
    pub numbers: Vec<(&'static str, u32, String)>,
}
impl Target {
    /// Whether a block can have this number without pushing out another one.
    fn is_free(&self, class: &str, number: u32, name: &str) -> bool {
        let same = |other: &str| other.eq_ignore_ascii_case(name);
        let taken = |n: &(&'static str, u32, String)| n.0 == class && n.1 == number && !same(&n.2);
        !self.numbers.iter().any(taken)
    }
}

impl Default for Target {
    fn default() -> Self {
        Self {
            version: 19,
            culture: "en-US".into(),
            numbers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BlockKind {
    #[serde(rename = "OB")]
    Ob,
    #[serde(rename = "FC")]
    Fc,
    #[serde(rename = "DB")]
    Db,
    /// Memory of one timer or counter.
    #[serde(rename = "IDB")]
    Instance,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub name: String,
    pub kind: BlockKind,
    /// Folder of the program blocks, empty for the first level.
    pub group: String,
    pub xml: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TagOut {
    pub name: String,
    pub r#type: &'static str,
    pub address: String,
    pub comment: String,
    pub accessible: bool,
    pub writable: bool,
    pub visible: bool,
    pub table: String,
}

/// Everything for TIA Portal, in the order in which it can be imported.
#[derive(Debug, Default)]
pub struct Package {
    pub blocks: Vec<Block>,
    pub tags: Vec<TagOut>,
    pub findings: Findings,
}

type Key = (MemArea, u16);

fn type_name(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Bool => "Bool",
        DataType::Word => "Word",
        DataType::Int => "Int",
        DataType::DInt => "DInt",
        DataType::UInt => "UInt",
        DataType::Real => "Real",
    }
}

fn is_bit(area: MemArea) -> bool {
    matches!(area, MemArea::Discrete | MemArea::Coil | MemArea::MemoryBit)
}

/// Tag that TIA Portal needs for an address without one. The import leaves out tags
/// with exactly this name.
pub fn automatic_name(a: &Address) -> String {
    let text = format_siemens(a);
    format!("Tag_{}", text.trim_start_matches('%').replace('.', "_"))
}

/// Name of a register of `DATA_BLOCK` that has no tag.
pub fn register_name(index: u16) -> String {
    format!("W{}", u32::from(index) * 2)
}

/// The same for two registers with one number: its upper word is `index`.
pub fn double_name(index: u16) -> String {
    format!("D{}", u32::from(index) * 2)
}

pub fn instance_name(timer: bool, number: u16) -> String {
    let kind = if timer { "Timer" } else { "Counter" };
    format!("IEC_{kind}_{number}_DB")
}

/// A member of a data block on its way to TIA Portal.
struct Item {
    /// Below the block; more than one part is a structure.
    path: Vec<String>,
    node: Node,
    comment: String,
}

struct Exporter<'a> {
    project: &'a Project,
    target: &'a Target,
    findings: Findings,
    tags: HashMap<Key, &'a PlcSymbol>,
    /// Addresses of the program that need a tag, or a word of a data block.
    used: BTreeMap<Key, ()>,
    /// Numbers of 32 bits that the program uses, by their upper word.
    doubles: BTreeMap<Key, NumType>,
    /// Words without a tag that a box reads as a number without a sign.
    unsigned: BTreeSet<Key>,
    instances: BTreeMap<(bool, u16), &'static str>,
    names: BTreeMap<(bool, u16), String>,
    db_numbers: BTreeMap<String, String>,
    db_groups: BTreeMap<String, String>,
    edges: usize,
    /// Where the element is that is being written.
    at: String,
}

pub fn export(project: &Project, target: &Target) -> Package {
    let mut names = BTreeMap::new();
    for (timer, prefix) in [(true, keys::TIMER), (false, keys::COUNTER)] {
        for (number, name) in metadata_of(project, prefix) {
            if let Ok(number) = number.parse() {
                names.insert((timer, number), name);
            }
        }
    }
    let mut tags = HashMap::new();
    for tag in &project.tags {
        tags.entry((tag.area, tag.index)).or_insert(tag);
    }
    let mut exporter = Exporter {
        project,
        target,
        findings: Findings::default(),
        tags,
        used: BTreeMap::new(),
        doubles: BTreeMap::new(),
        unsigned: BTreeSet::new(),
        instances: BTreeMap::new(),
        names,
        db_numbers: metadata_of(project, keys::DB_NUMBER),
        db_groups: metadata_of(project, keys::DB_GROUP),
        edges: 0,
        at: String::new(),
    };
    exporter.find_instances();
    exporter.find_types();
    // The code first: it tells which tags and data it needs.
    let mut code = Vec::new();
    for unit in callees_first(&project.programs) {
        code.push(exporter.code_block(unit));
    }
    let mut blocks = exporter.data_blocks();
    blocks.extend(code);
    let tags = exporter.tag_list();
    exporter.check_names(&blocks, &tags);
    exporter.check_overlaps();
    Package {
        blocks,
        tags,
        findings: exporter.findings,
    }
}

/// A block can only be imported after the blocks it calls.
fn callees_first(units: &[Unit]) -> Vec<&Unit> {
    fn visit<'a>(
        unit: &'a Unit,
        units: &'a [Unit],
        seen: &mut BTreeSet<&'a str>,
        out: &mut Vec<&'a Unit>,
    ) {
        if !seen.insert(&unit.id) {
            return;
        }
        for id in &unit.calls {
            if let Some(callee) = units.iter().find(|u| u.id == *id) {
                visit(callee, units, seen, out);
            }
        }
        out.push(unit);
    }
    let (mut seen, mut out) = (BTreeSet::new(), Vec::new());
    for unit in units.iter().filter(|u| u.kind == UnitKind::Program) {
        visit(unit, units, &mut seen, &mut out);
    }
    for unit in units {
        visit(unit, units, &mut seen, &mut out);
    }
    out
}

/// Every element of a network, also inside parallel groups.
pub fn elements(rung: &Rung) -> Vec<&LadderElement> {
    fn add<'a>(list: &'a [LadderElement], out: &mut Vec<&'a LadderElement>) {
        for e in list {
            match e {
                LadderElement::ParallelGroup { branches, .. } => {
                    branches.iter().for_each(|b| add(b, out));
                }
                e => out.push(e),
            }
        }
    }
    let mut out = Vec::new();
    rung.or_branches.iter().for_each(|b| add(b, &mut out));
    add(&rung.elements, &mut out);
    out
}

const SECTIONS: &str =
    "<Sections xmlns=\"http://www.siemens.com/automation/Openness/SW/Interface/v5\">";
impl Exporter<'_> {
    fn error(&mut self, message: impl Into<String>) {
        let at = self.at.clone();
        self.findings.add(Level::Error, at, message);
    }

    fn warn(&mut self, message: impl Into<String>) {
        let at = self.at.clone();
        self.findings.add(Level::Warning, at, message);
    }

    /// V19 has namespaces and wants to see one, also when it is empty.
    fn name(&self, name: &str) -> String {
        let space = if self.target.version >= 19 {
            "<Namespace />"
        } else {
            ""
        };
        format!("<Name>{}</Name>{space}", escape(name))
    }

    fn document(&self, block: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Document><Engineering version=\"V{}\" />{block}</Document>\n",
            self.target.version
        )
    }
}
