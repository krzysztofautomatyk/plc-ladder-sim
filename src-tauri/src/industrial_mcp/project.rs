//! A project as an AI client writes it: checked, rendered and tried out, but never
//! loaded. Everything here works on copies; the one thing that lasts is a proposal
//! that waits for the user.

mod check;
mod lint;
mod scenario;
mod spec;
mod workshop;

pub use check::*;
use lint::*;
pub use scenario::*;
pub use spec::*;
pub use workshop::*;

use super::contract::clean_text;
use super::desk::Desk;
use crate::plc::compiler::{
    compile, Address, CompiledProgram, LadderElement, LadderProgram, MemArea, Rung,
};
use crate::plc::engine::{OfflineRun, PlcEngine, ScanError};
use crate::plc::memconfig::{MemoryConfig, MemoryConfigStore};
use crate::plc::memory::{PlcMemory, COUNTER_HR_BASE, TIMER_HR_BASE};
use crate::plc::modbus_map::{
    clients_only_read, validate_snapshot, MappingType, ModbusMap, ModbusMapEntry,
    ModbusMapSnapshot, ModbusTable, WriteProtectMode,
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

/// Unoptimized code beside hundreds of other tests is no measure of the application.
const TEST_TIME: Duration = Duration::from_secs(if cfg!(test) { 60 } else { 5 });

/// Findings, table rows and changes in one answer.
const MAX_FINDINGS: usize = 50;

/// Warnings that a proposal keeps for the user.
const MAX_WARNINGS: usize = 300;

const MAX_ROWS: usize = 300;

const MAX_CHANGES: usize = 200;

const KEPT_PROPOSALS: usize = 20;

/// The timers and counters use the holding registers from here to the end of both
/// banks.
use crate::plc::memory::BLOCK_BANK;
