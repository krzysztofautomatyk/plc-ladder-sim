//! The tools for an imported project of Siemens and for the simulation: arguments,
//! schemas and texts. `desk` answers those that read, `operate` those that change.

use super::contract::{asset_id, input, object, text, tool};
use super::project;
use crate::s7::{scene, signals, trial};
use rmcp::model::{Tool, ToolAnnotations};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const S7_LIST: &str = "s7_list_items";

pub const S7_ITEM: &str = "s7_read_item";

pub const S7_FIND: &str = "s7_find";

pub const S7_STATUS: &str = "s7_get_status";

pub const S7_READ: &str = "s7_read_values";

pub const S7_TEST: &str = "s7_test_program";

pub const S7_SCENE: &str = "s7_get_scene";

pub const APP_STATE: &str = "get_app_state";

pub const S7_CONTROL: &str = "s7_control";

pub const S7_WRITE: &str = "s7_write_values";

pub const S7_FORCE: &str = "s7_force_values";

pub const S7_STARTS: &str = "s7_set_start_values";

pub const S7_PLANT: &str = "s7_plant";

pub const S7_SAVE_SCENE: &str = "s7_save_scene";

pub const LAD_CONTROL: &str = "control_simulation";

pub const LAD_WRITE: &str = "write_values";

pub const LAD_FORCE: &str = "force_values";

/// What changes the simulation: only for an operator.
pub const OPERATING: [&str; 9] = [
    S7_CONTROL,
    S7_WRITE,
    S7_FORCE,
    S7_STARTS,
    S7_PLANT,
    S7_SAVE_SCENE,
    LAD_CONTROL,
    LAD_WRITE,
    LAD_FORCE,
];

pub const MAX_PAGE: usize = 200;

/// Characters of a block in one answer.
pub const PAGE_CHARS: usize = 20_000;

pub const MAX_READ: usize = 200;

pub const MAX_WRITE: usize = 100;

pub const MAX_STEPS: u32 = 1_000;

pub const MAX_HITS: usize = 200;

pub const MAX_LINES: usize = 50;

pub const MAX_VALUE: usize = 400;

/// Name of a variable, or an error with one in it.
pub const MAX_NAME: usize = 400;

/// Arguments that say which simulator is meant.
pub trait Addressed {
    fn asset_id(&self) -> &str;
}

macro_rules! addressed {
    ($($args:ty),* $(,)?) => {
        $(impl Addressed for $args {
            fn asset_id(&self) -> &str {
                &self.asset_id
            }
        })*
    };
}

addressed!(
    super::contract::AssetArgs,
    ListArgs,
    ItemArgs,
    FindArgs,
    NamesArgs,
    TestArgs,
    StateArgs,
    S7ControlArgs,
    WriteArgs,
    ForceArgs,
    StartArgs,
    PlantArgs,
    SceneArgs,
    SaveSceneArgs,
    LadControlArgs,
);

// ---------------------------------------------------------------------------
// Schemas
// ---------------------------------------------------------------------------

/// It changes the simulation, and doing it again can change it again.
fn operating(tool: Tool) -> Tool {
    tool.with_annotations(ToolAnnotations::from_raw(
        None,
        Some(false),
        Some(true),
        Some(false),
        Some(false),
    ))
}

fn flag() -> Value {
    json!({"type": "boolean"})
}

fn count() -> Value {
    json!({"type": "integer", "minimum": 0})
}

fn error() -> Value {
    json!({"type": ["string", "null"], "maxLength": MAX_NAME + 200})
}

fn list(of: Value) -> Value {
    json!({"type": "array", "items": object(of)})
}

fn given(description: &str, nullable: bool) -> Value {
    let kinds = match nullable {
        true => json!(["string", "number", "boolean", "null"]),
        false => json!(["string", "number", "boolean"]),
    };
    json!({"type": "object", "description": description, "additionalProperties": {"type": kinds}})
}

fn name() -> Value {
    json!({"type": "string", "minLength": 1, "maxLength": MAX_NAME})
}

fn names(most: usize, description: &str) -> Value {
    json!({"type": "array", "maxItems": most, "items": name(), "description": description})
}

fn cpu() -> Value {
    json!({"type": "string", "maxLength": 200, "description":
        "name of the CPU from s7_list_items; the first one if left out"})
}

fn cycle() -> Value {
    json!({"type": "integer", "minimum": 1, "maximum": 1000, "description":
        "scan cycle; 10 if left out, 20 for a big program"})
}

fn events() -> Value {
    list(json!({
        "kind": text(32), "text": text(MAX_VALUE), "block": text(200), "network": count(),
        "line": count(), "atMs": {"type": "integer"}, "stoppedCpu": flag(), "times": count(),
    }))
}

/// The state of the simulated CPU, short: every tool that changes it gives this back.
fn s7_state() -> Value {
    json!(object(json!({
        "state": {"enum": ["empty", "stop", "run", "pause", "fault"]},
        "cpu": text(200),
        "openProject": flag(),
        "scans": count(),
        "nowMs": {"type": "integer"},
        "clock": text(32),
        "cycleMs": count(),
        "speed": {"type": "number"},
        "forces": count(),
        "savedState": flag(),
    })))
}

fn scene_lists() -> Vec<&'static str> {
    scene::LISTS.iter().map(|(name, _)| *name).collect()
}

fn signal_filter() -> Value {
    json!(input(
        json!({
            "query": {"type": "string", "maxLength": 200, "description":
                "words in the name, comment or address"},
            "device": {"type": "string", "maxLength": 200},
            "unit": {"type": "string", "maxLength": 200},
            "safety": {"enum": ["any", "config", "name", "none"]},
            "shape": {"enum": ["input", "output", "value", "net"]},
            "unplaced": {"type": "boolean", "description": "only what is on no screen yet"},
            "spare": {"type": "boolean", "description": "spare channels too"},
        }),
        &[],
    ))
}

fn lad_values() -> Value {
    list(json!({
        "name": text(MAX_NAME), "address": text(32), "value": {"type": ["integer", "null"]},
        "forced": flag(),
    }))
}

pub fn all() -> Vec<Tool> {
    let mut out = reading();
    out.extend(changing().into_iter().map(operating));
    out
}

mod args;
mod changing;
mod reading;
pub use args::*;
use changing::*;
use reading::*;
