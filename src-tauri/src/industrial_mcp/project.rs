//! A project as an AI client writes it: checked, rendered and tried out, but never
//! loaded. Everything here works on copies; the one thing that lasts is a proposal
//! that waits for the user.

use super::contract::clean_text;
use super::desk::Desk;
use crate::plc::compiler::{
    compile, Address, CompiledProgram, LadderElement, LadderProgram, MemArea, Rung,
};
use crate::plc::engine::{OfflineRun, PlcEngine, ScanError};
use crate::plc::memconfig::{MemoryConfig, MemoryConfigStore};
use crate::plc::memory::{PlcMemory, COUNTER_HR_BASE, TIMER_HR_BASE};
use crate::plc::modbus_map::{
    validate_snapshot, MappingType, ModbusMap, ModbusMapEntry, ModbusMapSnapshot, ModbusTable,
    WriteProtectMode,
};
use crate::plc::notation::{
    format_address, format_rung, is_bit_area, is_tag_name, parse, parse_address,
};
use crate::plc::siemens::format_siemens;
use crate::plc::symbols::{address_text, DataType, PlcSymbol, SymbolTable};
use crate::s7::sim::Simulator;
use crate::tia::service::TiaService;
use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub const MAX_NETWORKS: usize = 200;
pub const MAX_LOGIC: usize = 1_000;
pub const MAX_TEXT: usize = 200;
pub const MAX_TAGS: usize = 500;
pub const MAX_VALUES: usize = 300;
pub const MAX_MAP_ENTRIES: usize = 300;
pub const MAX_MAP_COUNT: u16 = 1_000;
const MAX_MAP_ADDRESSES: u32 = 20_000;
pub const MAX_STEPS: usize = 100;
pub const MAX_WATCH: usize = 50;
pub const MAX_RUN_MS: u32 = 600_000;
pub const MAX_TITLE: usize = 100;
pub const MAX_SUMMARY: usize = 3_000;
const MAX_NAME: usize = 40;
const MAX_SCANS: u32 = 30_000;
const TEST_TIME: Duration = Duration::from_secs(5);
/// Findings, table rows and changes in one answer.
const MAX_FINDINGS: usize = 50;
/// Warnings that a proposal keeps for the user.
const MAX_WARNINGS: usize = 300;
const MAX_ROWS: usize = 300;
const MAX_CHANGES: usize = 200;
const KEPT_PROPOSALS: usize = 20;
/// The timers and counters use the holding registers from here to the end of both
/// banks.
const BLOCK_BANK: std::ops::Range<u16> = TIMER_HR_BASE..COUNTER_HR_BASE + 512;

// ---------------------------------------------------------------------------
// What a client sends
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectSpec {
    pub program: Option<ProgramSpec>,
    pub tags: Option<Vec<TagSpec>>,
    #[serde(default)]
    pub initial_values: BTreeMap<String, Value>,
    pub modbus_map: Option<MapSpec>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgramSpec {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub networks: Vec<NetworkSpec>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkSpec {
    #[serde(default)]
    pub comment: String,
    pub logic: String,
    /// A network that is switched off is kept, but does not run.
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TagSpec {
    pub name: String,
    pub address: String,
    pub r#type: Option<TagType>,
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagType {
    Bool,
    Word,
    Int,
    #[serde(rename = "u_int")]
    UInt,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapSpec {
    pub entries: Vec<MapEntrySpec>,
    #[serde(default)]
    pub pass_unmapped: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapEntrySpec {
    pub plc: String,
    pub table: Option<ModbusTable>,
    pub address: u16,
    pub count: Option<u16>,
    #[serde(default)]
    pub writable: bool,
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenario {
    pub cycle_ms: Option<u32>,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub watch: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Step {
    #[serde(default)]
    pub set: BTreeMap<String, Value>,
    pub run_ms: u32,
    #[serde(default)]
    pub expect: BTreeMap<String, Value>,
}

// ---------------------------------------------------------------------------
// The check
// ---------------------------------------------------------------------------

/// Something the client should know, and where: `networks[2]`, `tags[0]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub at: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Seed {
    pub area: MemArea,
    pub index: u16,
    pub value: u16,
}

/// What is left of a project after the check, in the form of the application.
#[derive(Debug, Clone, Default)]
pub struct Checked {
    pub errors: Vec<Finding>,
    pub warnings: Vec<Finding>,
    pub program: Option<LadderProgram>,
    pub tags: Option<Vec<PlcSymbol>>,
    pub seeds: Vec<Seed>,
    pub map: Option<ModbusMapSnapshot>,
    compiled: Option<CompiledProgram>,
    /// Names that the networks, values and entries may use.
    names: HashMap<String, Address>,
}

impl Checked {
    fn error(&mut self, at: impl Into<String>, message: impl Into<String>) {
        self.errors.push(Finding {
            at: at.into(),
            message: message.into(),
        });
    }

    fn warn(&mut self, at: impl Into<String>, message: impl Into<String>) {
        self.warnings.push(Finding {
            at: at.into(),
            message: message.into(),
        });
    }

    fn resolve(&self, text: &str) -> Option<Address> {
        parse_address(text).or_else(|| self.names.get(text).cloned())
    }

    fn name_of(&self) -> impl Fn(&Address) -> Option<String> {
        let by_address: BTreeMap<String, String> = self
            .names
            .iter()
            .map(|(name, a)| (format_address(a), name.clone()))
            .collect();
        move |a| by_address.get(&format_address(a)).cloned()
    }

    pub fn report(&self) -> Value {
        let networks: Vec<String> = self
            .program
            .iter()
            .flat_map(|p| &p.rungs)
            .map(|rung| format_rung(rung, &|_| None))
            .collect();
        json!({
            "ok": self.errors.is_empty(),
            "errors": first(&self.errors, MAX_FINDINGS),
            "warnings": first(&self.warnings, MAX_FINDINGS),
            "networks": networks,
            "modbusTable": self.map.as_ref().map(|map| self.table(map)).unwrap_or_default(),
        })
    }

    /// The map as a SCADA engineer reads it, one row for each Modbus address.
    fn table(&self, map: &ModbusMapSnapshot) -> Vec<Value> {
        let name = self.name_of();
        let mut rows = Vec::new();
        for e in &map.entries {
            let span = match e.mapping_type {
                MappingType::Direct => e.length,
                MappingType::BitToRegister | MappingType::RegisterToBit => 1,
            };
            for i in 0..span {
                if rows.len() >= MAX_ROWS {
                    return rows;
                }
                let plc = Address {
                    area: e.plc_area,
                    index: e.plc_start.saturating_add(i),
                    bit: None,
                };
                let first = format_address(&plc);
                let address = e.modbus_start.saturating_add(i);
                let plc_text = match e.mapping_type {
                    MappingType::Direct => first,
                    MappingType::BitToRegister => format!(
                        "{first}..{}",
                        address_text(e.plc_area, e.plc_start.saturating_add(15))
                    ),
                    MappingType::RegisterToBit => format!("{first}.0..15"),
                };
                rows.push(json!({
                    "table": e.modbus_table,
                    "address": address,
                    "reference": reference(e.modbus_table, address),
                    "plc": plc_text,
                    "tag": name(&plc).unwrap_or_default(),
                    "writable": !e.is_write_protected,
                    "comment": e.comment,
                }));
            }
        }
        rows
    }
}

/// The first findings, and how many more there are.
pub fn first(all: &[Finding], limit: usize) -> Vec<Finding> {
    let mut shown: Vec<Finding> = all.iter().take(limit).cloned().collect();
    if all.len() > limit {
        shown.push(Finding {
            at: "project".into(),
            message: format!("and {} more", all.len() - limit),
        });
    }
    shown
}

/// `40101` for holding register 100: the numbering of many SCADA systems.
fn reference(table: ModbusTable, address: u16) -> String {
    let digit = match table {
        ModbusTable::Coil => 0,
        ModbusTable::Discrete => 1,
        ModbusTable::InputReg => 3,
        ModbusTable::Holding => 4,
    };
    let number = u32::from(address) + 1;
    match number <= 9_999 {
        true => format!("{digit}{number:04}"),
        false => format!("{digit}{number:05}"),
    }
}

/// How many addresses of an area the project may use.
fn allocated(config: &MemoryConfig, area: MemArea) -> u16 {
    match area {
        MemArea::Discrete => config.inputs,
        MemArea::Coil => config.outputs,
        MemArea::MemoryBit => config.markers,
        MemArea::Holding => config.data16,
        MemArea::MemoryWord => config.internal16,
        MemArea::InputReg => crate::plc::memory::INPUT_REGISTER_COUNT as u16,
        MemArea::Constant => u16::MAX,
    }
}

fn range_error(config: &MemoryConfig, a: &Address) -> Option<String> {
    let name = format_address(a);
    if a.area == MemArea::Holding && a.bit.is_none() && !name.starts_with('R') {
        let (count, block) = match name.starts_with('T') {
            true => (config.timers, "timers"),
            false => (config.counters, "counters"),
        };
        let number = (a.index - TIMER_HR_BASE) % (COUNTER_HR_BASE - TIMER_HR_BASE) / 2;
        return (number >= count).then(|| format!("{name}: only {count} {block} are allocated"));
    }
    if a.area == MemArea::Constant {
        return None;
    }
    let count = allocated(config, a.area);
    let first = address_text(a.area, 0);
    (a.index >= count).then(|| match count.checked_sub(1) {
        Some(last) => format!(
            "{name} is outside the allocated memory ({first} to {})",
            address_text(a.area, last)
        ),
        None => format!("{name}: nothing is allocated in this area"),
    })
}

pub(super) fn to_word(area: MemArea, value: &Value) -> Result<u16, &'static str> {
    let number = match value {
        Value::Bool(on) => Some(u64::from(*on)),
        other => other.as_u64(),
    };
    match number {
        Some(n) if is_bit_area(area) && n > 1 => Err("a bit takes 0 or 1"),
        Some(n) => u16::try_from(n).map_err(|_| "a word takes 0 to 65535"),
        None => Err("expected true, false or a whole number from 0"),
    }
}

/// The address that a value is given to or compared with.
fn value_address(checked: &Checked, text: &str) -> Result<Address, String> {
    match checked
        .resolve(text)
        .filter(|_| text.chars().count() <= MAX_NAME)
    {
        Some(a) if a.bit.is_some() => Err(format!("{text}: give the whole word")),
        Some(a) => Ok(a),
        None => Err(format!(
            "`{}` is neither an address nor the name of a tag",
            clean_text(text, MAX_NAME)
        )),
    }
}

/// Checks a project against the tags and the memory of the application.
pub fn check(spec: &ProjectSpec, current: &[PlcSymbol], config: &MemoryConfig) -> Checked {
    let mut out = Checked::default();
    if spec.program.is_none() && spec.tags.is_none() && spec.modbus_map.is_none() {
        out.error("project", "give a program, tags or a Modbus map");
        return out;
    }
    // Tags of the application count where the project brings none of its own.
    if spec.tags.is_none() || spec.program.is_none() {
        for tag in current.iter().filter(|t| is_tag_name(&t.name)) {
            let address = Address {
                area: tag.area,
                index: tag.index,
                bit: None,
            };
            out.names.insert(tag.name.clone(), address);
        }
    }
    if let Some(tags) = &spec.tags {
        check_tags(tags, config, &mut out);
    }
    if let Some(program) = &spec.program {
        check_program(program, config, &mut out);
    }
    check_values(&spec.initial_values, config, &mut out);
    if let Some(map) = &spec.modbus_map {
        check_map(map, &mut out);
    }
    if out.errors.is_empty() {
        lint(&mut out);
    }
    out
}

fn check_tags(tags: &[TagSpec], config: &MemoryConfig, out: &mut Checked) {
    if tags.len() > MAX_TAGS {
        return out.error("tags", format!("at most {MAX_TAGS} tags"));
    }
    let mut names = BTreeSet::new();
    let mut addresses: BTreeMap<String, String> = BTreeMap::new();
    let mut symbols = Vec::new();
    for (i, tag) in tags.iter().enumerate() {
        let at = format!("tags[{i}]");
        if !is_tag_name(&tag.name) || tag.name.chars().count() > MAX_NAME {
            out.error(
                &at,
                "a name has 1 to 40 letters, digits and `_`, starts with a letter, and is \
                 neither an address nor a word of the notation",
            );
            continue;
        }
        if !names.insert(tag.name.clone()) {
            out.error(&at, format!("the name {} is used twice", tag.name));
            continue;
        }
        let address = match parse_address(&tag.address) {
            Some(a) if a.bit.is_none() => a,
            _ => {
                out.error(&at, "expected an address such as I0, Q1, M2, R10 or MR3");
                continue;
            }
        };
        if let Some(message) = range_error(config, &address) {
            out.error(&at, message);
            continue;
        }
        let bit = is_bit_area(address.area);
        let data_type = match (tag.r#type, bit) {
            (None | Some(TagType::Bool), true) => DataType::Bool,
            (None | Some(TagType::Word), false) => DataType::Word,
            (Some(TagType::Int), false) => DataType::Int,
            (Some(TagType::UInt), false) => DataType::UInt,
            _ => {
                out.error(
                    &at,
                    "I, Q and M are bool; the other areas are word, int or u_int",
                );
                continue;
            }
        };
        let text = address_text(address.area, address.index);
        if let Some(first) = addresses.insert(text.clone(), tag.name.clone()) {
            out.warn(&at, format!("{first} and {} are both {text}", tag.name));
        }
        symbols.push(PlcSymbol {
            id: format!("ai_{}_{i}", text.to_lowercase()),
            name: tag.name.clone(),
            area: address.area,
            index: address.index,
            data_type,
            comment: clean_text(&tag.comment, MAX_TEXT),
            address_display: text,
            siemens: None,
        });
        out.names.insert(tag.name.clone(), address);
    }
    out.tags = Some(symbols);
}

fn check_program(spec: &ProgramSpec, config: &MemoryConfig, out: &mut Checked) {
    let name = clean_text(spec.name.trim(), MAX_NAME);
    if name.is_empty() {
        out.error("program.name", "give the program a name");
    }
    if spec.networks.is_empty() || spec.networks.len() > MAX_NETWORKS {
        return out.error("networks", format!("1 to {MAX_NETWORKS} networks"));
    }
    let mut rungs = Vec::new();
    for (i, network) in spec.networks.iter().enumerate() {
        let at = format!("networks[{i}]");
        if network.logic.chars().count() > MAX_LOGIC {
            out.error(&at, format!("logic has at most {MAX_LOGIC} characters"));
            continue;
        }
        let parsed = parse(&network.logic, &format!("n{i}"), &|name| {
            out.names.get(name).cloned()
        });
        let parsed = match parsed {
            Ok(parsed) => parsed,
            Err(e) => {
                let message = clean_text(&e.message, 300);
                out.error(&at, format!("character {}: {message}", e.column));
                continue;
            }
        };
        let rung = Rung {
            id: format!("ai_rung_{i}"),
            comment: clean_text(&network.comment, MAX_TEXT),
            elements: parsed.elements,
            or_branches: parsed.or_branches,
            enabled: network.enabled.unwrap_or(true),
        };
        let mut outside = BTreeSet::new();
        for (a, _) in uses(&rung) {
            outside.extend(range_error(config, &a));
        }
        for (number, count, letter) in instances(&rung, config) {
            if number >= count {
                outside.insert(format!("{letter}{number}: only {count} are allocated"));
            }
        }
        for message in outside {
            out.error(&at, message);
        }
        rungs.push(rung);
    }
    let program = LadderProgram {
        name,
        version: "1.0.0".into(),
        description: clean_text(&spec.description, MAX_SUMMARY),
        rungs,
        metadata: BTreeMap::new(),
    };
    if out.errors.is_empty() {
        match compile(program.clone()) {
            Ok(compiled) => out.compiled = Some(compiled),
            Err(e) => out.error("program", clean_text(&e.to_string(), 300)),
        }
    }
    out.program = Some(program);
}

fn check_values(values: &BTreeMap<String, Value>, config: &MemoryConfig, out: &mut Checked) {
    if values.len() > MAX_VALUES {
        return out.error("initialValues", format!("at most {MAX_VALUES} values"));
    }
    for (text, value) in values {
        let at = format!("initialValues.{}", clean_text(text, MAX_NAME));
        let address = match value_address(out, text) {
            Ok(address) => address,
            Err(message) => {
                out.error(at, message);
                continue;
            }
        };
        let allowed = matches!(
            address.area,
            MemArea::Holding | MemArea::MemoryWord | MemArea::MemoryBit | MemArea::Discrete
        );
        if !allowed || (address.area == MemArea::Holding && BLOCK_BANK.contains(&address.index)) {
            out.error(at, "only I, M, R and MR can start with a value");
            continue;
        }
        if let Some(message) = range_error(config, &address) {
            out.error(at, message);
            continue;
        }
        match to_word(address.area, value) {
            Ok(value) => out.seeds.push(Seed {
                area: address.area,
                index: address.index,
                value,
            }),
            Err(message) => out.error(at, message),
        }
    }
}

fn check_map(spec: &MapSpec, out: &mut Checked) {
    if spec.entries.len() > MAX_MAP_ENTRIES {
        return out.error("modbusMap", format!("at most {MAX_MAP_ENTRIES} entries"));
    }
    let mut entries: Vec<ModbusMapEntry> = Vec::new();
    let name_of = out.name_of();
    let mut addresses = 0u32;
    for (i, entry) in spec.entries.iter().enumerate() {
        let at = format!("modbusMap.entries[{i}]");
        let plc = match value_address(out, &entry.plc) {
            Ok(plc) => plc,
            Err(message) => {
                out.error(at, message);
                continue;
            }
        };
        let bits = is_bit_area(plc.area);
        let table = entry.table.unwrap_or(match plc.area {
            MemArea::Coil | MemArea::MemoryBit => ModbusTable::Coil,
            MemArea::Discrete => ModbusTable::Discrete,
            MemArea::Holding | MemArea::MemoryWord => ModbusTable::Holding,
            MemArea::InputReg | MemArea::Constant => ModbusTable::InputReg,
        });
        let count = entry.count.unwrap_or(1);
        if !(1..=MAX_MAP_COUNT).contains(&count) {
            out.error(at, format!("count must be 1 to {MAX_MAP_COUNT}"));
            continue;
        }
        if entry.writable && matches!(table, ModbusTable::Discrete | ModbusTable::InputReg) {
            out.error(
                at,
                "Modbus clients can only read this table; use coil or holding to let them write",
            );
            continue;
        }
        let bit_table = matches!(table, ModbusTable::Coil | ModbusTable::Discrete);
        // `parts` rules, each of which takes this many PLC and Modbus addresses.
        let (mapping_type, parts, plc_step, modbus_step, length) = match (bits, bit_table) {
            (true, false) => (MappingType::BitToRegister, count, 16, 1, 1),
            (false, true) => (MappingType::RegisterToBit, count, 1, 16, 1),
            _ => (MappingType::Direct, 1, 0, 0, count),
        };
        let plc_span = u32::from(parts.max(length)) * u32::from(plc_step.max(1u16));
        let modbus_span = u32::from(parts.max(length)) * u32::from(modbus_step.max(1u16));
        let last = u32::from(plc.index) + plc_span - 1;
        let physical = allocated(&MemoryConfig::limits(), plc.area);
        if last >= u32::from(physical) {
            out.error(
                at,
                format!("the entry ends behind the PLC memory of {physical}"),
            );
            continue;
        }
        if u32::from(entry.address) + modbus_span > 65_536 {
            out.error(at, "the entry ends behind Modbus address 65535");
            continue;
        }
        // Counted before anything is made of it.
        addresses += modbus_span.max(plc_span);
        if addresses > MAX_MAP_ADDRESSES {
            let text = format!("at most {MAX_MAP_ADDRESSES} addresses in one map");
            return out.error("modbusMap", text);
        }
        let name = name_of(&plc).unwrap_or_default();
        for part in 0..parts {
            entries.push(ModbusMapEntry {
                id: format!("ai_map_{i}_{part}"),
                enabled: true,
                mapping_type,
                symbol_name: name.clone(),
                plc_area: plc.area,
                plc_start: plc.index + part * plc_step,
                plc_bit_offset: 0,
                modbus_table: table,
                modbus_start: entry.address + part * modbus_step,
                length,
                is_write_protected: !entry.writable,
                comment: clean_text(&entry.comment, MAX_TEXT),
            });
        }
    }
    let map = ModbusMapSnapshot {
        entries,
        identity_fallback: spec.pass_unmapped,
        write_protect_mode: WriteProtectMode::Strict,
    };
    if let Err(message) = validate_snapshot(&map) {
        out.error("modbusMap", message);
    }
    out.map = Some(map);
}

// ---------------------------------------------------------------------------
// Warnings
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    Read,
    Write,
    /// A plain or inverted coil, which writes in every scan.
    Coil,
    Divisor,
}

/// Every address of a network and what is done with it.
fn uses(rung: &Rung) -> Vec<(Address, Use)> {
    fn of(e: &LadderElement, found: &mut Vec<(Address, Use)>) {
        use LadderElement as E;
        let mut add = |a: &Address, how: Use| found.push((a.clone(), how));
        match e {
            E::ContactNo { address, .. }
            | E::ContactNc { address, .. }
            | E::ContactRising { address, .. }
            | E::ContactFalling { address, .. } => add(address, Use::Read),
            E::Coil { address, .. } | E::CoilNegated { address, .. } => add(address, Use::Coil),
            E::CoilSet { address, .. } | E::CoilReset { address, .. } => add(address, Use::Write),
            E::Ton { done_address, .. } | E::Tof { done_address, .. } => {
                done_address.iter().for_each(|a| add(a, Use::Write));
            }
            E::Rto {
                done_address,
                reset_address: input,
                ..
            }
            | E::Ctu {
                done_address,
                reset_address: input,
                ..
            }
            | E::Ctd {
                done_address,
                load_address: input,
                ..
            } => {
                input.iter().for_each(|a| add(a, Use::Read));
                done_address.iter().for_each(|a| add(a, Use::Write));
            }
            E::Math { op, a, b, dest, .. } => {
                add(a, Use::Read);
                let divides = *op == crate::plc::compiler::MathOp::Div;
                add(b, if divides { Use::Divisor } else { Use::Read });
                add(dest, Use::Write);
            }
            E::Move { source, dest, .. } => {
                add(source, Use::Read);
                add(dest, Use::Write);
            }
            E::Compare { a, b, .. } => {
                add(a, Use::Read);
                add(b, Use::Read);
            }
            E::Wire { .. } => {}
            E::ParallelGroup { branches, .. } => {
                branches.iter().flatten().for_each(|e| of(e, found));
            }
        }
    }
    let mut found = Vec::new();
    rung.or_branches
        .iter()
        .flatten()
        .chain(&rung.elements)
        .for_each(|e| of(e, &mut found));
    found
}

/// Number of each timer and counter of a network, with how many are allocated.
fn instances(rung: &Rung, config: &MemoryConfig) -> Vec<(u16, u16, char)> {
    fn of(e: &LadderElement, config: &MemoryConfig, found: &mut Vec<(u16, u16, char)>) {
        use LadderElement as E;
        match e {
            E::Ton { timer_index, .. }
            | E::Tof { timer_index, .. }
            | E::Rto { timer_index, .. } => {
                found.push((*timer_index, config.timers, 'T'));
            }
            E::Ctu { counter_index, .. } | E::Ctd { counter_index, .. } => {
                found.push((*counter_index, config.counters, 'C'));
            }
            E::ParallelGroup { branches, .. } => {
                branches.iter().flatten().for_each(|e| of(e, config, found))
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    rung.or_branches
        .iter()
        .flatten()
        .chain(&rung.elements)
        .for_each(|e| of(e, config, &mut found));
    found
}

/// Mistakes that compile. Only for a project without errors.
fn lint(out: &mut Checked) {
    let Some(program) = out.program.clone() else {
        return;
    };
    // By word or bit, whatever part of a word is used.
    let key = |a: &Address| (a.area as u8, a.index);
    let mut coils: BTreeMap<String, usize> = BTreeMap::new();
    let mut written = BTreeSet::new();
    let mut blocks = BTreeSet::new();
    // With a rank: what stops the PLC or cannot work comes first.
    let mut warnings: Vec<(u8, usize, String)> = Vec::new();
    let everything = MemoryConfig::limits();
    for (i, rung) in program.rungs.iter().enumerate().filter(|(_, r)| r.enabled) {
        blocks.extend(
            instances(rung, &everything)
                .into_iter()
                .map(|(n, _, c)| (c, n)),
        );
        for (a, how) in uses(rung) {
            if how == Use::Read || how == Use::Divisor {
                continue;
            }
            let name = format_address(&a);
            written.insert(key(&a));
            if a.area == MemArea::Discrete {
                let text = format!("{name} is an input, and the program writes it");
                warnings.push((1, i, text));
            }
            if a.area == MemArea::Holding && BLOCK_BANK.contains(&a.index) {
                warnings.push((1, i, format!("{name} belongs to the timers and counters")));
            }
            if how == Use::Coil {
                if let Some(first) = coils.insert(name.clone(), i) {
                    let text = format!(
                        "{name} already has a coil in networks[{first}]; the last one wins"
                    );
                    warnings.push((1, i, text));
                }
            }
        }
    }
    let seeded: BTreeSet<_> = out.seeds.iter().map(|s| (s.area as u8, s.index)).collect();
    let from_clients: BTreeSet<_> = out
        .map
        .iter()
        .flat_map(|m| &m.entries)
        .filter(|e| !e.is_write_protected)
        .flat_map(|e| {
            let span = match e.mapping_type {
                MappingType::BitToRegister => 16,
                _ => e.length,
            };
            (0..span).map(|i| (e.plc_area as u8, e.plc_start.saturating_add(i)))
        })
        .collect();
    let mut told = BTreeSet::new();
    for (i, rung) in program.rungs.iter().enumerate().filter(|(_, r)| r.enabled) {
        for (a, how) in uses(rung) {
            if how == Use::Write || how == Use::Coil {
                continue;
            }
            let name = format_address(&a);
            let of_block = name
                .trim_start_matches(['T', 'C', 'V'])
                .parse::<u16>()
                .ok()
                .filter(|_| name.starts_with(['T', 'C']));
            if let Some(number) = of_block {
                let kind = if name.starts_with('T') { 'T' } else { 'C' };
                if !blocks.contains(&(kind, number)) && told.insert(name.clone()) {
                    let text =
                        format!("{name} is read, but no block has the number {kind}{number}");
                    warnings.push((1, i, text));
                }
                continue;
            }
            let known = matches!(
                a.area,
                MemArea::Discrete | MemArea::InputReg | MemArea::Constant
            ) || written.contains(&key(&a))
                || from_clients.contains(&key(&a));
            if known || seeded.contains(&key(&a)) || !told.insert(name.clone()) {
                continue;
            }
            let end = match how {
                Use::Divisor => ", and dividing by it stops the PLC with a fault",
                _ => "",
            };
            let rank = if how == Use::Divisor { 0 } else { 2 };
            let text = format!(
                "{name} is read, but nothing writes it and it has no initial value: it stays 0{end}"
            );
            warnings.push((rank, i, text));
        }
    }
    warnings.sort();
    for (_, i, text) in warnings {
        out.warn(format!("networks[{i}]"), text);
    }
    let coils: BTreeSet<_> = coils
        .keys()
        .filter_map(|n| parse_address(n))
        .map(|a| key(&a))
        .collect();
    let areas = [
        MemArea::Coil,
        MemArea::MemoryBit,
        MemArea::Holding,
        MemArea::MemoryWord,
    ];
    let fought: Vec<String> = from_clients
        .iter()
        .filter(|k| coils.contains(k))
        .filter_map(|&(area, index)| {
            let area = areas.into_iter().find(|a| *a as u8 == area)?;
            Some(address_text(area, index))
        })
        .take(10)
        .collect();
    if !fought.is_empty() {
        // Before the others, which may be many.
        let message = format!(
            "clients may write {}, but a coil of the program overwrites it in every scan",
            fought.join(", ")
        );
        let at = "modbusMap".to_string();
        out.warnings.insert(0, Finding { at, message });
    }
}

// ---------------------------------------------------------------------------
// The test run
// ---------------------------------------------------------------------------

pub(super) fn read(memory: &PlcMemory, a: &Address) -> Option<u16> {
    let bit = |on: bool| u16::from(on);
    match a.area {
        MemArea::Coil => memory.get_coil(a.index).map(bit).ok(),
        MemArea::Discrete => memory.get_discrete(a.index).map(bit).ok(),
        MemArea::MemoryBit => memory.get_memory_bit(a.index).map(bit).ok(),
        MemArea::Holding => memory.get_holding(a.index).ok(),
        MemArea::InputReg => memory.get_input_reg(a.index).ok(),
        MemArea::MemoryWord => memory.get_memory_word(a.index).ok(),
        MemArea::Constant => None,
    }
}

/// Runs the checked program through the scenario. It blocks for as long as the
/// computation takes, `TEST_TIME` at most.
pub fn run_scenario(checked: &Checked, scenario: &Scenario) -> Result<Value, Finding> {
    let wrong = |at: String, message: String| Finding { at, message };
    let program = checked
        .compiled
        .clone()
        .ok_or_else(|| wrong("program".into(), "there is no program to run".into()))?;
    let cycle = scenario.cycle_ms.unwrap_or(20);
    if !(5..=100).contains(&cycle) {
        return Err(wrong("cycleMs".into(), "must be 5 to 100".into()));
    }
    if scenario.steps.is_empty() || scenario.steps.len() > MAX_STEPS {
        return Err(wrong("steps".into(), format!("1 to {MAX_STEPS} steps")));
    }
    if scenario.watch.len() > MAX_WATCH {
        return Err(wrong(
            "watch".into(),
            format!("at most {MAX_WATCH} addresses"),
        ));
    }
    let scans: u64 = scenario
        .steps
        .iter()
        .map(|s| u64::from(s.run_ms.div_ceil(cycle).max(1)))
        .sum();
    if scans > u64::from(MAX_SCANS) {
        let text =
            format!("{scans} scans are too many (at most {MAX_SCANS}); use a longer cycleMs");
        return Err(wrong("steps".into(), text));
    }
    let look_up = |at: String, texts: Vec<&String>| -> Result<Vec<(String, Address)>, Finding> {
        texts
            .into_iter()
            .map(|text| match value_address(checked, text) {
                Ok(a) if read(&PlcMemory::new(), &a).is_some() => Ok((text.clone(), a)),
                Ok(a) => Err(format!("{} does not exist", format_address(&a))),
                Err(message) => Err(message),
            })
            .collect::<Result<_, _>>()
            .map_err(|message| wrong(at, message))
    };
    let watch = look_up("watch".into(), scenario.watch.iter().collect())?;
    let mut steps = Vec::new();
    for (i, step) in scenario.steps.iter().enumerate() {
        let mut sides = Vec::new();
        for (side, values) in [("set", &step.set), ("expect", &step.expect)] {
            let at = format!("steps[{i}].{side}");
            if values.len() > MAX_VALUES {
                return Err(wrong(at, format!("at most {MAX_VALUES} values")));
            }
            let mut found = Vec::new();
            for (text, a) in look_up(at.clone(), values.keys().collect())? {
                let value = values.get(&text).unwrap_or(&Value::Null);
                let word = to_word(a.area, value).map_err(|m| {
                    wrong(at.clone(), format!("{}: {m}", clean_text(&text, MAX_NAME)))
                })?;
                found.push((text, a, word));
            }
            sides.push(found);
        }
        steps.push((sides.remove(0), sides.remove(0), step.run_ms));
    }

    let mut run = OfflineRun::new(program);
    for seed in &checked.seeds {
        run.put(seed.area, seed.index, seed.value);
    }
    let started = Instant::now();
    let bits: Vec<&(String, Address)> = watch
        .iter()
        .filter(|(_, a)| {
            is_bit_area(a.area) || {
                let name = format_address(a);
                name.starts_with(['T', 'C']) && !name.contains('V')
            }
        })
        .collect();
    let mut last: Vec<Option<u16>> = bits.iter().map(|(_, a)| read(run.memory(), a)).collect();
    let (mut now, mut passed) = (0u64, true);
    let (mut results, mut changes) = (Vec::new(), Vec::new());
    for (i, (set, expect, run_ms)) in steps.iter().enumerate() {
        for (_, a, value) in set {
            run.put(a.area, a.index, *value);
        }
        for _ in 0..run_ms.div_ceil(cycle).max(1) {
            if started.elapsed() > TEST_TIME {
                return Err(wrong(
                    format!("steps[{i}]"),
                    "the test took too long".into(),
                ));
            }
            now += u64::from(cycle);
            if let Err(e) = run.scan(cycle) {
                let reason = match e {
                    ScanError::ArithmeticOverflow => {
                        "a result was below 0 or above 65535".to_string()
                    }
                    other => other.to_string(),
                };
                return Ok(json!({
                    "passed": false,
                    "fault": {"step": i, "atMs": now, "reason": reason},
                    "steps": results,
                    "changes": changes,
                }));
            }
            for ((name, a), last) in bits.iter().zip(&mut last) {
                let value = read(run.memory(), a);
                if value != *last {
                    *last = value;
                    if changes.len() < MAX_CHANGES {
                        changes.push(json!({"atMs": now, "name": name, "value": value}));
                    }
                }
            }
        }
        let failed: Vec<Value> = expect
            .iter()
            .filter_map(|(name, a, wanted)| {
                let seen = read(run.memory(), a);
                (seen != Some(*wanted))
                    .then(|| json!({"name": name, "expected": wanted, "actual": seen}))
            })
            .collect();
        passed &= failed.is_empty();
        let watched: serde_json::Map<String, Value> = watch
            .iter()
            .map(|(name, a)| (name.clone(), json!(read(run.memory(), a))))
            .collect();
        results.push(json!({
            "step": i, "atMs": now, "passed": failed.is_empty(), "failed": failed, "watch": watched,
        }));
    }
    Ok(json!({"passed": passed, "fault": null, "steps": results, "changes": changes}))
}

// ---------------------------------------------------------------------------
// Proposals
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    Pending,
    /// The window is loading it. A newer one does not take its place now.
    Applying,
    Applied,
    Rejected,
    /// The client has sent a newer one.
    Superseded,
}

#[derive(Debug, Clone, Serialize)]
pub struct Proposal {
    pub id: String,
    pub client: String,
    pub at: DateTime<Utc>,
    pub state: ProposalState,
    /// What the user wrote when deciding.
    pub note: String,
    pub title: String,
    pub summary: String,
    pub warnings: Vec<Finding>,
    pub program: Option<LadderProgram>,
    /// The networks as text, with the names of the tags.
    pub networks: Vec<String>,
    pub tags: Option<Vec<PlcSymbol>>,
    pub seeds: Vec<Seed>,
    pub map: Option<ModbusMapSnapshot>,
    /// Hash of the program that the PLC had at that time.
    pub base_hash: String,
}

/// The parts of the application that a client may look at, and its proposals.
/// They outlive the server, but not the application.
pub struct Workshop {
    engine: Arc<PlcEngine>,
    symbols: Arc<SymbolTable>,
    map: Arc<ModbusMap>,
    allocation: Arc<MemoryConfigStore>,
    memory: Arc<PlcMemory>,
    proposals: Mutex<Proposals>,
    /// One computation at a time, so that clients cannot take the processor.
    pub computing: tokio::sync::Semaphore,
    pub tia: Arc<TiaService>,
    /// The simulated CPU, the same one that the window shows.
    pub s7: Arc<Simulator>,
    /// Set once the window exists.
    pub desk: OnceLock<Desk>,
}

impl Workshop {
    pub fn new(
        engine: Arc<PlcEngine>,
        symbols: Arc<SymbolTable>,
        map: Arc<ModbusMap>,
        allocation: Arc<MemoryConfigStore>,
        memory: Arc<PlcMemory>,
    ) -> Arc<Self> {
        Arc::new(Self {
            engine,
            symbols,
            map,
            allocation,
            memory,
            proposals: Mutex::default(),
            computing: tokio::sync::Semaphore::new(1),
            tia: TiaService::new(),
            s7: Simulator::new(),
            desk: OnceLock::new(),
        })
    }

    /// The places in the ladder PLC that a client names, all of them or none.
    pub(super) fn places<'a>(
        &self,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<Vec<(String, Address)>, String> {
        let mut known = Checked::default();
        self.symbols.inspect(|table| {
            for tag in table {
                let address = Address {
                    area: tag.area,
                    index: tag.index,
                    bit: None,
                };
                known.names.insert(tag.name.clone(), address);
            }
        });
        let config = self.allocation.get();
        let place = |name: &String| {
            let a = value_address(&known, name).map_err(|e| format!("BAD_VALUES: {e}"))?;
            if let Some(e) = range_error(&config, &a) {
                return Err(format!("BAD_VALUES: {e}"));
            }
            if a.area == MemArea::Constant {
                return Err(format!("BAD_VALUES: {name} is no place in the memory"));
            }
            Ok((name.clone(), a))
        };
        names.map(place).collect()
    }

    pub(super) fn program_name(&self) -> String {
        self.engine
            .program_snapshot()
            .map(|p| p.name)
            .unwrap_or_default()
    }

    pub(super) fn has_program(&self) -> bool {
        self.engine.program_snapshot().is_some()
    }

    pub(super) fn ladder_runs(&self) -> bool {
        self.engine.is_running()
    }

    pub(super) fn stop_ladder(&self) {
        self.engine.stop();
    }

    pub fn check(&self, spec: &ProjectSpec) -> Checked {
        let config = self.allocation.get();
        // A copy, so that a long check does not hold up the window.
        check(spec, &self.symbols.list(), &config)
    }

    /// The project in the PLC, in the form in which a client writes one.
    pub fn current(&self) -> Value {
        let tags = self.symbols.list();
        let program = self.engine.program_snapshot();
        // A project for Siemens is shown, and may be sent back, in that notation.
        let siemens = self.tia.is_siemens();
        let show = |a: &Address| siemens.then(|| format_siemens(a));
        let text = |area, index| {
            let a = Address {
                area,
                index,
                bit: None,
            };
            show(&a).unwrap_or_else(|| address_text(area, index))
        };
        let networks: Vec<Value> = program
            .iter()
            .flat_map(|p| &p.source.rungs)
            .map(|rung| {
                json!({
                    "comment": clean_text(&rung.comment, MAX_TEXT),
                    "logic": format_rung(rung, &show),
                    "enabled": rung.enabled,
                })
            })
            .collect();
        let tags: Vec<Value> = tags
            .iter()
            .map(|t| {
                json!({
                    "name": clean_text(&t.name, 80),
                    "address": text(t.area, t.index),
                    "type": t.data_type,
                    "comment": clean_text(&t.comment, MAX_TEXT),
                })
            })
            .collect();
        let map = self.map.snapshot();
        let entries: Vec<Value> = map
            .entries
            .iter()
            .filter(|e| e.enabled)
            .map(|e| {
                json!({
                    "plc": text(e.plc_area, e.plc_start),
                    "table": e.modbus_table,
                    "address": e.modbus_start,
                    "count": if e.mapping_type == MappingType::Direct { e.length } else { 1 },
                    "writable": !e.is_write_protected,
                    "comment": clean_text(&e.comment, MAX_TEXT),
                })
            })
            .collect();
        let config = self.allocation.get();
        json!({
            "controller": if siemens { "siemens" } else { "plc_sim" },
            "program": program.map(|p| json!({
                "name": clean_text(&p.name, 80),
                "description": clean_text(&p.source.description, MAX_SUMMARY),
                "networks": networks,
            })),
            "tags": tags,
            "modbusMap": {"entries": entries, "passUnmapped": map.identity_fallback},
            "allocated": {
                "I": config.inputs, "Q": config.outputs, "M": config.markers,
                "R": config.data16, "MR": config.internal16, "T": config.timers,
                "C": config.counters,
            },
            "runState": self.memory.run_state(),
        })
    }

    /// Keeps a checked project for the user. An older one of the same client that
    /// still waits is taken back, so that only the latest is offered.
    pub fn submit(&self, client: &str, title: &str, summary: &str, checked: Checked) -> String {
        let name = checked.name_of();
        let networks = checked
            .program
            .iter()
            .flat_map(|p| &p.rungs)
            .map(|rung| format_rung(rung, &name))
            .collect();
        let mut proposals = self.proposals.lock();
        proposals.count += 1;
        proposals.revision += 1;
        let id = format!("P{}", proposals.count);
        for old in proposals.list.iter_mut() {
            if old.client == client && old.state == ProposalState::Pending {
                old.state = ProposalState::Superseded;
                old.empty();
            }
        }
        proposals.list.push_front(Proposal {
            id: id.clone(),
            client: client.to_string(),
            at: Utc::now(),
            state: ProposalState::Pending,
            note: String::new(),
            title: clean_text(title, MAX_TITLE),
            summary: clean_lines(summary),
            warnings: first(&checked.warnings, MAX_WARNINGS),
            program: checked.program,
            networks,
            tags: checked.tags,
            seeds: checked.seeds,
            map: checked.map,
            base_hash: self.memory.program_hash(),
        });
        proposals.list.truncate(KEPT_PROPOSALS);
        id
    }

    pub fn proposals(&self) -> Vec<Proposal> {
        self.proposals.lock().list.iter().cloned().collect()
    }

    pub fn waiting(&self) -> usize {
        let proposals = self.proposals.lock();
        let waits = |p: &&Proposal| p.state == ProposalState::Pending;
        proposals.list.iter().filter(waits).count()
    }

    /// State and note of a proposal of this client.
    pub fn outcome(&self, client: &str, id: &str) -> Option<Value> {
        let proposals = self.proposals.lock();
        let found = proposals
            .list
            .iter()
            .find(|p| p.id == id && p.client == client)?;
        Some(json!({
            "proposalId": found.id, "title": found.title, "state": found.state, "note": found.note,
        }))
    }

    /// Counts up with every change, so that the window knows when to look again.
    pub fn revision(&self) -> u32 {
        self.proposals.lock().revision
    }

    /// A step of the window. Gives what the audit trail says about it, if it is a
    /// decision.
    pub fn decide(&self, id: &str, step: Decision, note: &str) -> Result<Option<String>, String> {
        let mut proposals = self.proposals.lock();
        let found = proposals.list.iter_mut().find(|p| p.id == id);
        let found = found.ok_or("there is no such proposal")?;
        use ProposalState::{Applied, Applying, Pending, Rejected};
        let next = match (found.state, step) {
            (Pending, Decision::Claim) => Applying,
            (Applying, Decision::Release) => Pending,
            (Applying, Decision::Applied) => Applied,
            (Pending, Decision::Reject) => Rejected,
            _ => return Err("this proposal no longer waits for a decision".into()),
        };
        found.state = next;
        let count = |n: Option<usize>| n.map_or("-".to_string(), |n| n.to_string());
        let decision = matches!(next, Applied | Rejected).then(|| {
            format!(
                "{} client={} networks={} tags={} modbus={}",
                found.id,
                found.client,
                count(found.program.as_ref().map(|p| p.rungs.len())),
                count(found.tags.as_ref().map(Vec::len)),
                count(found.map.as_ref().map(|m| m.entries.len())),
            )
        });
        if decision.is_some() {
            found.note = clean_text(note, 500);
            found.empty();
        }
        proposals.revision += 1;
        Ok(decision)
    }
}

/// What the window does with a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// It starts to load it.
    Claim,
    /// Loading failed; the proposal waits again.
    Release,
    Applied,
    Reject,
}

#[derive(Default)]
struct Proposals {
    count: u32,
    revision: u32,
    /// Newest first.
    list: VecDeque<Proposal>,
}

impl Proposal {
    /// Only the outcome of a decided proposal is of use.
    fn empty(&mut self) {
        self.program = None;
        self.tags = None;
        self.map = None;
        self.networks.clear();
        self.seeds.clear();
        self.warnings.clear();
        self.summary.clear();
    }
}

/// Like `clean_text`, but keeps the lines.
fn clean_lines(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| clean_text(line, MAX_SUMMARY))
        .collect();
    lines.join("\n").chars().take(MAX_SUMMARY).collect()
}
