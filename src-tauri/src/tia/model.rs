//! A Siemens project as the window keeps it, and what the transfer says about it.

use crate::plc::compiler::{LadderProgram, MemArea};
use crate::plc::symbols::{PlcSymbol, SiemensTag};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One program of the project: `main` is OB1, the others are functions (FC).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub id: String,
    pub name: String,
    pub kind: UnitKind,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub calls: Vec<String>,
    pub program: LadderProgram,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitKind {
    Main,
    Program,
}

/// The value of an address when the PLC starts for the first time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartValue {
    pub area: MemArea,
    pub index: u16,
    pub value: u16,
}

/// A member of a data block whose type the simulator does not calculate, such as Real or
/// String. It is declared here and lives in the PLC only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Var {
    pub r#type: String,
    /// As TIA Portal writes it, for example `T#5s`; empty for the usual one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub siemens: Option<SiemensTag>,
}

/// The parts of a project file that concern TIA Portal; the others are ignored.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Project {
    /// Of the project in the window; copies of a project share their import, but not this.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    pub programs: Vec<Unit>,
    #[serde(default)]
    pub tags: Vec<PlcSymbol>,
    #[serde(default)]
    pub seeds: Vec<StartValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Error,
    Warning,
    Info,
}

/// Something that the user should know, and the block and network it is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub level: Level,
    pub at: String,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct Findings(pub Vec<Finding>);

impl Findings {
    pub fn add(&mut self, level: Level, at: impl Into<String>, message: impl Into<String>) {
        let finding = Finding {
            level,
            at: at.into(),
            message: message.into(),
        };
        if !self.0.contains(&finding) {
            self.0.push(finding);
        }
    }

    pub fn failed(&self) -> bool {
        self.0.iter().any(|f| f.level == Level::Error)
    }
}

/// Metadata of a program that only the transfer reads. What TIA Portal has and the
/// editor does not know is kept here as it came, so that it goes back unchanged.
pub mod keys {
    /// `tia:net:<network id>`: language, line break, XML of a network.
    pub const NETWORK: &str = "tia:net:";
    /// `tia:db:<name>`: the XML of a data block, in the main program.
    pub const DATA_BLOCK: &str = "tia:db:";
    /// `tia:timer:<number>` and `tia:counter:<number>`: name of the instance DB.
    pub const TIMER: &str = "tia:timer:";
    pub const COUNTER: &str = "tia:counter:";
    /// The parameters of a block.
    pub const INTERFACE: &str = "tia:interface";
    /// The number and the folder of a block, for example `Pompy/Alarmy`.
    pub const NUMBER: &str = "tia:number";
    pub const GROUP: &str = "tia:group";
    /// The same of a data block, by its name, in the main program.
    pub const DB_NUMBER: &str = "tia:dbnumber:";
    pub const DB_GROUP: &str = "tia:dbgroup:";
    /// All folders of the program blocks, one in a line, also the empty ones.
    pub const GROUPS: &str = "tia:groups";
    /// `tia:var:<block>.<member>`: a `Var` as JSON, in the main program.
    pub const VAR: &str = "tia:var:";
    /// `tia:order:<block>`: the members in their order, one in a line.
    pub const ORDER: &str = "tia:order:";
    /// `callat:<program id>`: the call stands before this network and not at the end.
    pub const CALL_AT: &str = "callat:";
}

/// The data block of the registers `%DB1.DBW` that have no block of their own.
pub const DATA_BLOCK: &str = "Data_block_1";
/// Marks a member of a kept data block that the editor does not list. On the block
/// itself it says that all such members are marked.
pub const SKIPPED: &str = "plc-sim-skipped";
/// The data block with the memory of the edge contacts.
pub const EDGE_BLOCK: &str = "PLC_Sim_Edges";

pub fn metadata_of(project: &Project, prefix: &str) -> BTreeMap<String, String> {
    let all = project.programs.iter().flat_map(|u| &u.program.metadata);
    all.filter_map(|(key, value)| Some((key.strip_prefix(prefix)?.to_string(), value.clone())))
        .collect()
}

/// The declared members by their full name. What cannot be read is left out.
pub fn vars_of(project: &Project) -> BTreeMap<String, Var> {
    let all = metadata_of(project, keys::VAR).into_iter();
    all.filter_map(|(name, text)| Some((name, serde_json::from_str(&text).ok()?)))
        .collect()
}
