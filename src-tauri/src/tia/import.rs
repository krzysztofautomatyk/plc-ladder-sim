//! SimaticML from TIA Portal as a project of the editor.
//!
//! A network that the editor cannot show with the same meaning is kept as XML and
//! reported. It stays switched off here and goes back to TIA Portal unchanged.

mod code;
mod data;
mod network;
mod parts;
mod types;

pub use code::*;
use network::*;
use parts::*;
pub use types::*;

use super::export::{automatic_double, automatic_name, double_name, instance_name, register_name};
use super::model::{keys, Findings, Level, Project, StartValue, Unit, UnitKind, Var};
use super::model::{DATA_BLOCK, EDGE_BLOCK, SKIPPED};
use super::xml::{self, Node};
use crate::plc::compiler::{
    Address, CmpOp, LadderElement, LadderProgram, MathOp, MemArea, NumType, Rung,
};
use crate::plc::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use crate::plc::siemens::{format_double, format_siemens, parse_double, parse_siemens};
use crate::plc::symbols::{DataType, PlcSymbol, SiemensTag};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Members of data blocks get addresses from here on: bits in M, words in the
/// data registers. What the user writes by hand starts at 0.
pub const FIRST_BIT: u16 = 2048;

pub const LAST_BIT: u16 = 4095;

pub const FIRST_WORD: u16 = 1024;

pub const LAST_WORD: u16 = 2047;

/// The project, and what did not come along.
#[derive(Debug, Default)]
pub struct Imported {
    pub project: Project,
    pub findings: Findings,
    /// Networks that the editor shows, and those that it only keeps.
    pub networks: usize,
    pub kept: usize,
    /// TIA Portal has blocks that it hands out only after a compilation.
    pub uncompiled: bool,
    /// XML of the global data blocks, by their names in small letters.
    pub data_blocks: HashMap<String, String>,
}

struct Importer {
    out: Imported,
    /// Address of a name in small letters: a tag, or `block.member`.
    names: HashMap<String, Address>,
    /// Those of them that name a number of 32 bits.
    doubles: HashMap<String, NumType>,
    /// Name of an instance DB in small letters, `true` for a timer, its number.
    instances: HashMap<String, (bool, u16)>,
    next_bit: u16,
    next_word: u16,
    main: BTreeMap<String, String>,
}

/// What the documents do not tell: where things are in the project tree.
#[derive(Debug, Default)]
pub struct Tree {
    /// All folders of the program blocks.
    pub groups: Vec<String>,
    /// Folder of each block, by its name.
    pub blocks: BTreeMap<String, String>,
    /// Name of the default tag table, which depends on the language.
    pub default_table: String,
}

/// `name` is the CPU; `files` are the documents that TIA Portal has exported.
pub fn import(name: &str, files: &[(String, String)], tree: &Tree) -> Imported {
    let mut importer = Importer {
        out: Imported::default(),
        names: HashMap::new(),
        doubles: HashMap::new(),
        instances: HashMap::new(),
        next_bit: FIRST_BIT,
        next_word: FIRST_WORD,
        main: BTreeMap::new(),
    };
    let mut objects = Vec::new();
    for (file, text) in files {
        match xml::parse(text) {
            Ok(document) => {
                let object = document
                    .children
                    .into_iter()
                    .find(|n| n.name.starts_with("SW."));
                objects.extend(object);
            }
            Err(e) => importer.report(Level::Warning, file, format!("cannot be read: {e}")),
        }
    }
    for table in objects.iter().filter(|o| o.name == "SW.Tags.PlcTagTable") {
        importer.tag_table(table, tree);
    }
    // The standard names first, so that they keep their numbers.
    let mut instances: Vec<&Node> = objects
        .iter()
        .filter(|o| o.name == "SW.Blocks.InstanceDB")
        .collect();
    instances.sort_by_key(|o| standard_number(o.property("Name")).is_none());
    for block in instances {
        importer.instance_block(block);
    }
    for block in objects.iter().filter(|o| o.name == "SW.Blocks.GlobalDB") {
        importer.data_block(block);
    }
    for (name, group) in &tree.blocks {
        let is_db =
            |o: &&Node| o.property("Name") == name && o.name.ends_with("DB") && !group.is_empty();
        if objects.iter().any(|o| is_db(&o)) {
            let key = format!("{}{name}", keys::DB_GROUP);
            importer.main.insert(key, group.clone());
        }
    }
    if !tree.groups.is_empty() {
        let groups = tree.groups.join("\n");
        importer.main.insert(keys::GROUPS.into(), groups);
    }
    importer.code(&objects, tree);
    for object in &objects {
        let known = [
            "SW.Tags.PlcTagTable",
            "SW.Blocks.InstanceDB",
            "SW.Blocks.GlobalDB",
            "SW.Blocks.OB",
            "SW.Blocks.FC",
        ];
        if !known.contains(&object.name.as_str()) {
            let kind = object
                .name
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_string();
            importer.stays(object.property("Name"), &kind);
        }
    }
    importer.out.project.name = name.to_string();
    importer.out
}
impl Importer {
    fn report(&mut self, level: Level, at: &str, message: impl Into<String>) {
        self.out.findings.add(level, at, message);
    }
}
