//! Two versions of one program, the one here and the one in TIA Portal: what is
//! different, and one program out of both.
//!
//! TIA Portal links by names. So the version from there is first put on the addresses
//! that the same names have here; after that equal networks have equal text.

mod merge;
mod moves;
mod rows;

pub use merge::*;
use moves::*;
pub use rows::*;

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
