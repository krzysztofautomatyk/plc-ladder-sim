//! Tests of the engineering tools: what a project check finds, what a test run
//! gives, and that nothing of it reaches the simulator before the user agrees.

mod checks;
mod guide;
mod proposals;
mod runs;

use super::contract::GUIDE;
use super::project::{
    check, run_scenario, Checked, Decision, Finding, ProjectSpec, Scenario, Workshop,
};
use super::tests::{assert_conforms, fingerprint, Lab, ENGINEER, LIMITED, VIEWER};
use crate::plc::compiler::{compile, demo_program, LadderProgram};
use crate::plc::engine::PlcEngine;
use crate::plc::memconfig::{MemoryConfig, MemoryConfigStore};
use crate::plc::memory::PlcMemory;
use crate::plc::modbus_map::{ModbusMap, ModbusMapSnapshot};
use crate::plc::symbols::SymbolTable;
use serde_json::{json, Value};
use std::sync::Arc;

/// A workshop on parts of its own.
pub fn workshop(memory: &Arc<PlcMemory>, symbols: &Arc<SymbolTable>) -> Arc<Workshop> {
    Workshop::new(
        PlcEngine::new(Arc::clone(memory)),
        Arc::clone(symbols),
        ModbusMap::new(),
        MemoryConfigStore::new(),
        Arc::clone(memory),
    )
}

fn checked(project: Value) -> Checked {
    let spec: ProjectSpec = serde_json::from_value(project).unwrap();
    let table = SymbolTable::new().list();
    check(&spec, &table, &MemoryConfig::default())
}

fn networks(logic: &[&str]) -> Value {
    let networks: Vec<Value> = logic.iter().map(|l| json!({"logic": l})).collect();
    json!({"name": "Test", "networks": networks})
}

fn program(logic: &[&str]) -> Value {
    json!({"program": networks(logic)})
}

fn text(findings: &[Finding]) -> String {
    let lines: Vec<String> = findings
        .iter()
        .map(|f| format!("{}: {}", f.at, f.message))
        .collect();
    lines.join("\n")
}

/// Motor with start, a normally closed stop and a limit in a register.
fn motor() -> Value {
    json!({
        "program": {"name": "Motor", "networks": [
            {"comment": "Seal-in", "logic": "(Start_PB | Motor) & Stop_PB & !Hot -> Motor"},
            {"comment": "Limit", "logic": "Temp > Temp_Max -> Hot"},
        ]},
        "tags": [
            {"name": "Start_PB", "address": "I0"},
            {"name": "Stop_PB", "address": "I1", "comment": "NC"},
            {"name": "Motor", "address": "Q0", "type": "bool"},
            {"name": "Hot", "address": "M0"},
            {"name": "Temp", "address": "R10", "type": "int"},
            {"name": "Temp_Max", "address": "R11"},
        ],
        "initialValues": {"Temp_Max": 80, "Temp": 20, "Stop_PB": true},
        "modbusMap": {"entries": [
            {"plc": "Q0", "table": "holding", "address": 0, "comment": "Outputs"},
            {"plc": "Temp", "address": 10, "count": 2},
            {"plc": "MR0", "address": 20, "writable": true},
        ]},
    })
}

// ---------------------------------------------------------------------------
// Test run
// ---------------------------------------------------------------------------

fn run(project: Value, scenario: Value) -> Result<Value, Finding> {
    let done = checked(project);
    assert_eq!(text(&done.errors), "");
    let scenario: Scenario = serde_json::from_value(scenario).unwrap();
    run_scenario(&done, &scenario)
}
