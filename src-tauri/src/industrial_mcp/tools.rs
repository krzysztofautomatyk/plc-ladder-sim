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

// ---------------------------------------------------------------------------
// Arguments
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListArgs {
    pub asset_id: String,
    pub kind: Option<String>,
    pub query: Option<String>,
    #[serde(default)]
    pub offset: usize,
    pub limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemArgs {
    pub asset_id: String,
    pub id: Option<usize>,
    pub name: Option<String>,
    /// `hardware`, `messages` or the key of a table.
    pub part: Option<String>,
    #[serde(default)]
    pub offset: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Text,
    Uses,
    Calls,
    Problems,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FindArgs {
    pub asset_id: String,
    pub what: What,
    #[serde(default)]
    pub query: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NamesArgs {
    pub asset_id: String,
    pub names: Vec<String>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Begin {
    #[default]
    StartValues,
    Present,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TestArgs {
    pub asset_id: String,
    pub cpu: Option<String>,
    #[serde(default)]
    pub from: Begin,
    pub cycle_ms: Option<i64>,
    pub steps: Vec<trial::Step>,
    #[serde(default)]
    pub watch: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StateArgs {
    pub asset_id: String,
    /// Values to read, by address or tag.
    #[serde(default)]
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Move {
    Load,
    Run,
    Pause,
    Stop,
    Step,
    Cold,
    Warm,
    Save,
    Restore,
    /// Only the cycle and the speed.
    Settings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct S7ControlArgs {
    pub asset_id: String,
    pub action: Move,
    pub cpu: Option<String>,
    pub scans: Option<u32>,
    pub cycle_ms: Option<i64>,
    pub speed: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WriteArgs {
    pub asset_id: String,
    pub values: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ForceArgs {
    pub asset_id: String,
    #[serde(default)]
    pub values: BTreeMap<String, Value>,
    #[serde(default)]
    pub release_all: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartArgs {
    pub asset_id: String,
    pub cpu: Option<String>,
    pub values: BTreeMap<String, Value>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlantMove {
    Launch,
    Trip,
    Untrip,
    Move,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlantArgs {
    pub asset_id: String,
    pub action: PlantMove,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub track: String,
    #[serde(default)]
    pub at: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LadMove {
    Run,
    Stop,
    Reset,
    Settings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LadControlArgs {
    pub asset_id: String,
    pub action: LadMove,
    pub cycle_ms: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenePart {
    Overview,
    Guide,
    Entries,
    Signals,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SceneArgs {
    pub asset_id: String,
    pub part: ScenePart,
    #[serde(default)]
    pub list: String,
    #[serde(default)]
    pub screen: String,
    #[serde(default)]
    pub filter: signals::Filter,
    #[serde(default)]
    pub offset: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveSceneArgs {
    pub asset_id: String,
    pub base: String,
    pub cpu: Option<String>,
    #[serde(default)]
    pub check_only: bool,
    #[serde(default)]
    pub settings: scene::Settings,
    #[serde(default)]
    pub changes: Vec<scene::Change>,
    /// Puts every signal without a place onto the map, after the changes.
    #[serde(default)]
    pub map: bool,
}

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

fn reading() -> Vec<Tool> {
    let asset = || json!({"assetId": asset_id()});
    vec![
        tool(
            S7_LIST,
            "List an S7 project",
            "What the imported TIA Portal project in the window has: CPUs, blocks, data types, tag \
             tables, screens of the panels. Filter by kind (block, type, tags, watch, screen, \
             hmitags, alarms ...) and by a part of the name; nextOffset gives the next page.",
            input(
                json!({
                    "assetId": asset_id(),
                    "kind": text(32),
                    "query": text(200),
                    "offset": count(),
                    "limit": {"type": "integer", "minimum": 1, "maximum": MAX_PAGE},
                }),
                &["assetId"],
            ),
            object(json!({
                "error": error(),
                "project": text(200),
                "cpus": list(json!({"name": text(200), "type": text(200)})),
                "panels": {"type": "array", "items": text(200)},
                "parts": {"type": "array", "items": text(64)},
                "total": count(),
                "items": list(json!({
                    "id": count(), "kind": text(32), "name": text(200), "label": text(300),
                    "group": text(400), "of": text(200), "changedHere": flag(), "protected": flag(),
                    "hasCode": flag(),
                })),
                "nextOffset": {"type": ["integer", "null"]},
            })),
        ),
        tool(
            S7_ITEM,
            "Read an S7 block",
            "One item of the project as text, by id or by name: interface with types, addresses, \
             comments and start values, then every network (LAD and FBD as expressions, SCL and STL \
             as written). part instead gives `hardware`, `messages` of the compiler or one of the \
             tables from s7_list_items. A long text comes in pages: pass nextOffset as offset.",
            input(
                json!({
                    "assetId": asset_id(), "id": count(), "name": text(200), "part": text(64),
                    "offset": count(),
                }),
                &["assetId"],
            ),
            object(json!({
                "error": error(), "title": text(500), "text": text(PAGE_CHARS), "total": count(),
                "nextOffset": {"type": ["integer", "null"]},
            })),
        ),
        tool(
            S7_FIND,
            "Search an S7 project",
            "what=text looks for words in names, comments, networks and code. what=uses gives every \
             place that reads (R) or writes (W) a variable, also on the panels: query \
             \"DB\".member or \"Tag\". what=calls gives who calls the block in query and what it \
             calls. what=problems reports outputs written twice and unused blocks, without a query.",
            input(
                json!({
                    "assetId": asset_id(),
                    "what": {"enum": ["text", "uses", "calls", "problems"]},
                    "query": text(200),
                }),
                &["assetId", "what"],
            ),
            object(json!({
                "error": error(),
                "total": count(),
                "hits": list(json!({
                    "kind": text(32), "id": count(), "item": text(300), "network": count(),
                    "text": text(MAX_VALUE), "more": text(MAX_VALUE),
                })),
            })),
        ),
        tool(
            S7_STATUS,
            "Get the state of the simulated S7 CPU",
            "Whether it runs, its events and faults, forced variables, what the simulator leaves out \
             or does differently (notes), and the simulated machines around it. openProject is false \
             when it holds another program than the window has open.",
            input(asset(), &["assetId"]),
            object(json!({
                "status": s7_state(),
                "scanUs": count(),
                "scanUsMax": count(),
                "events": events(),
                "forced": list(json!({"name": text(MAX_NAME), "value": text(MAX_VALUE)})),
                "notesTotal": count(),
                "notes": list(json!({
                    "kind": text(32), "text": text(MAX_VALUE), "id": count(), "network": count(),
                })),
                "plant": {"type": ["object", "null"], "properties": {
                    "name": text(200),
                    "drives": list(json!({
                        "name": text(200), "state": text(32), "speed": {"type": "number"},
                        "setpoint": {"type": "number"}, "control": text(8), "status": text(8),
                    })),
                    "tracks": list(json!({"name": text(200), "length": {"type": "number"}})),
                    "carriers": list(json!({
                        "name": text(200), "track": text(200), "at": {"type": "number"},
                    })),
                    "problems": {"type": "array", "items": text(MAX_VALUE)},
                }, "required": ["name", "drives", "tracks", "carriers", "problems"],
                    "additionalProperties": false},
            })),
        ),
        tool(
            S7_READ,
            "Read values of the simulated S7 CPU",
            "Present values by name: \"DB\".member[3], \"Tag\", %I0.0, %MW20. The name of a whole data \
             block, structure or array gives everything in it. All are from the same scan. Values of \
             a block's own (#local) cannot be read; for a function block read its instance data block.",
            input(
                json!({"assetId": asset_id(), "names": names(MAX_READ, "variables")}),
                &["assetId", "names"],
            ),
            object(json!({
                "error": error(),
                "state": text(8),
                "nowMs": {"type": "integer"},
                "values": list(json!({
                    "name": text(MAX_NAME), "value": text(MAX_VALUE), "type": text(200),
                    "forced": flag(),
                })),
                "unknown": {"type": "array", "items": text(MAX_NAME)},
                "cutOff": flag(),
            })),
        ),
        tool(
            S7_TEST,
            "Test the S7 program on a copy",
            "Runs the program on a CPU of its own in virtual time; the simulation in the window is not \
             touched. Each step sets values, forces some (null lets go), runs for runMs and compares \
             with expect. from=start_values begins like a cold start, present begins with a copy of \
             the running simulation. A plant that is in the simulation takes part. Values are written \
             as in TIA Portal: true, 12, 2.5, \"T#3s\", \"16#FF\". At most one hour of simulated time and one \
             minute of computing; a big program may run slower than the real one.",
            input(
                json!({
                    "assetId": asset_id(),
                    "cpu": cpu(),
                    "from": {"enum": ["start_values", "present"]},
                    "cycleMs": cycle(),
                    "steps": {"type": "array", "minItems": 1, "maxItems": trial::MAX_STEPS,
                        "items": input(json!({
                            "launch": {"type": "boolean", "description":
                                "presses the start buttons of the plant description"},
                            "set": given("values to write once, before the run", false),
                            "force": given("values to hold from now on; null lets go", true),
                            "runMs": {"type": "integer", "minimum": 0,
                                "maximum": trial::MAX_RUN_MS},
                            "expect": given("values expected after the run", false),
                        }), &["runMs"])},
                    "watch": names(trial::MAX_WATCH,
                        "variables to report after each step; bits also at every change"),
                }),
                &["assetId", "steps"],
            ),
            object(json!({
                "error": error(),
                "passed": flag(),
                "lineRuns": {"type": ["boolean", "null"]},
                "steps": list(json!({
                    "step": count(), "atMs": {"type": "integer"}, "passed": flag(),
                    "failed": list(json!({
                        "name": text(MAX_NAME), "expected": text(MAX_VALUE),
                        "actual": text(MAX_VALUE),
                    })),
                    "watch": {"type": "object", "additionalProperties": text(MAX_VALUE)},
                    "notReady": list(json!({
                        "label": text(MAX_NAME), "due": flag(), "error": error(),
                        "missing": list(json!({
                            "name": text(MAX_NAME), "value": text(MAX_VALUE),
                            "wanted": text(MAX_VALUE), "choice": flag(),
                        })),
                    })),
                })),
                "changes": list(json!({
                    "atMs": {"type": "integer"}, "name": text(MAX_NAME), "value": text(MAX_VALUE),
                })),
                "events": events(),
            })),
        ),
        tool(
            S7_SCENE,
            "Read the simulation setup and the visualization",
            "What is saved with the open project around the simulated CPU: signals that let the line \
             start, simulated machines, signals to operate, and the 2D visualization. part=guide \
             tells how to find the signals and how entries are written: read it first. \
             part=overview counts everything and lists screens and symbols; part=entries gives one \
             list as JSON; part=signals lists inputs and outputs that fit filter, with their module \
             and what is known about safety. The user edits the same things in the window.",
            input(
                json!({
                    "assetId": asset_id(),
                    "part": {"enum": ["overview", "guide", "entries", "signals"]},
                    "list": {"enum": scene_lists()},
                    "screen": {"type": "string", "maxLength": 200, "description":
                        "id of the screen, for hmi.items"},
                    "filter": signal_filter(),
                    "offset": count(),
                }),
                &["assetId", "part"],
            ),
            object(json!({
                "error": error(), "revision": text(12), "waiting": flag(),
                "text": text(PAGE_CHARS), "total": count(),
                "nextOffset": {"type": ["integer", "null"]},
            })),
        ),
        tool(
            APP_STATE,
            "Get the state of the application",
            "The ladder simulation (state, cycle, fault, forces), Modbus TCP, the S7 simulation, the \
             latest entries of the audit trail and warnings of the log. With names also values of the \
             ladder PLC, by address (I0, Q1, M2, R10) or tag.",
            input(
                json!({
                    "assetId": asset_id(),
                    "names": names(MAX_READ, "addresses or tags to read"),
                }),
                &["assetId"],
            ),
            object(json!({
                "error": error(),
                "ladder": object(json!({
                    "state": {"enum": ["stop", "run", "fault"]},
                    "program": text(200),
                    "cycleMs": count(),
                    "scans": count(),
                    "lastScanUs": count(),
                    "faultCode": count(),
                    "forces": list(json!({
                        "address": text(32), "value": {"type": "integer"},
                    })),
                })),
                "values": lad_values(),
                "modbus": {"type": ["object", "null"], "properties": {
                    "running": flag(), "port": count(), "writesAllowed": flag(),
                    "lastError": text(MAX_VALUE),
                }, "required": ["running", "port", "writesAllowed", "lastError"],
                    "additionalProperties": false},
                "s7": s7_state(),
                "audit": list(json!({
                    "at": text(40), "actor": text(64), "action": text(64),
                    "detail": text(MAX_VALUE),
                })),
                "log": list(json!({
                    "at": text(40), "level": text(8), "message": text(MAX_VALUE),
                })),
            })),
        ),
    ]
}

fn changing() -> Vec<Tool> {
    let done = || {
        json!({
            "error": error(), "status": s7_state(),
            "written": list(json!({"name": text(MAX_NAME), "value": text(MAX_VALUE)})),
        })
    };
    let lad = || json!({"error": error(), "values": lad_values()});
    vec![
        tool(
            S7_CONTROL,
            "Control the simulated S7 CPU",
            "load puts the open project into it, with start values. run, pause, stop; step does \
             `scans` scans (1) and pauses; cold restarts with start values, warm keeps retentive \
             data; save and restore keep and bring back one state. cycleMs and speed (0 = as fast as \
             possible, 1 = real time) can go along with any action, or alone with settings. The user \
             sees all of it in the window.",
            input(
                json!({
                    "assetId": asset_id(),
                    "action": {"enum": ["load", "run", "pause", "stop", "step", "cold", "warm",
                        "save", "restore", "settings"]},
                    "cpu": cpu(),
                    "scans": {"type": "integer", "minimum": 1, "maximum": MAX_STEPS},
                    "cycleMs": cycle(),
                    "speed": {"type": "number", "minimum": 0, "maximum": 100},
                }),
                &["assetId", "action"],
            ),
            object(json!({"error": error(), "status": s7_state()})),
        ),
        tool(
            S7_WRITE,
            "Write values of the simulated S7 CPU",
            "Writes variables once, between two scans; the program may overwrite them. Use \
             s7_force_values to hold one. If one name or value is wrong, nothing is written.",
            input(
                json!({"assetId": asset_id(), "values": given("value by name", false)}),
                &["assetId", "values"],
            ),
            object(done()),
        ),
        tool(
            S7_FORCE,
            "Force values of the simulated S7 CPU",
            "Holds variables at a value until they are let go: null, or releaseAll for every force, \
             also those of the user.",
            input(
                json!({
                    "assetId": asset_id(),
                    "values": given("value by name; null lets go", true),
                    "releaseAll": flag(),
                }),
                &["assetId"],
            ),
            object(done()),
        ),
        tool(
            S7_STARTS,
            "Change start values of an S7 project",
            "Changes start values in data blocks of the open project, by the name of the variable. \
             The window takes the change up, and a loaded simulation starts again with the new start \
             values and runs on. All or nothing. The project in TIA Portal is not changed: the user \
             sends the block there from the window.",
            input(
                json!({
                    "assetId": asset_id(), "cpu": cpu(),
                    "values": given("start value by name, e.g. \"DB\".member", false),
                }),
                &["assetId", "values"],
            ),
            object(json!({
                "error": error(),
                "changed": list(json!({
                    "name": text(MAX_NAME), "before": text(MAX_VALUE), "after": text(MAX_VALUE),
                })),
                "restarted": flag(),
                "lostForces": {"type": "array", "items": text(MAX_NAME)},
            })),
        ),
        tool(
            S7_PLANT,
            "Operate the simulated machines",
            "launch presses the start buttons of the plant description. trip lets a drive fail and \
             untrip takes the reason away: give its name. move puts the carrier `name` on `track` at \
             the place `at`. s7_get_status has the names.",
            input(
                json!({
                    "assetId": asset_id(),
                    "action": {"enum": ["launch", "trip", "untrip", "move"]},
                    "name": text(200), "track": text(200),
                    "at": {"type": "number", "minimum": 0},
                }),
                &["assetId", "action"],
            ),
            object(json!({"error": error(), "status": s7_state()})),
        ),
        tool(
            S7_SAVE_SCENE,
            "Change the simulation setup and the visualization",
            "Changes entries of the lists that s7_get_scene part=guide describes, and saves them with \
             the project in the window. base is the revision that you have read. put replaces the \
             entries with the same key and appends new ones. Wrong entries are refused as a whole; \
             variables that the program does not have are saved and told in problems. checkOnly \
             saves nothing. New machines work in a loaded simulation at once. fill makes groups of \
             signals; map puts all signals without a place onto one screen. Groups are proposals \
             until the user approves them in the window.",
            input(
                json!({
                    "assetId": asset_id(),
                    "base": text(12),
                    "cpu": cpu(),
                    "checkOnly": flag(),
                    "settings": input(json!({
                        "plantName": text(200), "hmiName": text(200),
                        "spacing": {"type": "number", "minimum": 0},
                    }), &[]),
                    "changes": {"type": "array", "maxItems": 50, "items": input(json!({
                        "list": {"enum": scene_lists()},
                        "screen": {"type": "string", "maxLength": 200, "description":
                            "id of the screen, for hmi.items"},
                        "clear": {"type": "boolean", "description": "empties the list first"},
                        "put": {"type": "array", "maxItems": 500, "items": {"type": "object"}},
                        "remove": names(500, "keys of entries"),
                        "fill": {"type": "array", "maxItems": 50, "items": input(json!({
                            "id": name(), "x": {"type": "number"}, "y": {"type": "number"},
                            "label": {"type": "string", "maxLength": 200},
                            "columns": {"type": "integer", "minimum": 1, "maximum": 64},
                            "from": signal_filter(),
                        }), &["id", "x", "y", "from"])},
                    }), &["list"])},
                    "map": flag(),
                }),
                &["assetId", "base"],
            ),
            object(json!({
                "error": error(), "saved": flag(), "revision": text(12),
                "problemsTotal": count(),
                "problems": {"type": "array", "items": text(MAX_VALUE)},
                "signalsWithoutPlace": count(),
            })),
        ),
        tool(
            LAD_CONTROL,
            "Control the ladder simulation",
            "run and stop the program of the ladder editor that is loaded; reset clears its memory \
             while it is stopped; cycleMs (5 to 100) goes along with any action, or alone with \
             settings. A new program is handed in with submit_proposal.",
            input(
                json!({
                    "assetId": asset_id(),
                    "action": {"enum": ["run", "stop", "reset", "settings"]},
                    "cycleMs": {"type": "integer", "minimum": 5, "maximum": 100},
                }),
                &["assetId", "action"],
            ),
            object(json!({
                "error": error(), "state": {"enum": ["stop", "run", "fault"]}, "cycleMs": count(),
            })),
        ),
        tool(
            LAD_WRITE,
            "Write values of the ladder simulation",
            "Writes once, by address (I0, Q1, M2, R10, MR3, IW0) or tag: true, false or 0 to 65535. The \
             program may overwrite them. If one is wrong, nothing is written.",
            input(
                json!({"assetId": asset_id(), "values": super::contract::values("value by name")}),
                &["assetId", "values"],
            ),
            object(lad()),
        ),
        tool(
            LAD_FORCE,
            "Force values of the ladder simulation",
            "Holds values until they are let go: null, or releaseAll for every force, also those of \
             the user.",
            input(
                json!({
                    "assetId": asset_id(),
                    "values": {"type": "object", "maxProperties": project::MAX_VALUES,
                        "description": "value by address or tag; null lets go",
                        "additionalProperties": {"type": ["integer", "boolean", "null"]}},
                    "releaseAll": flag(),
                }),
                &["assetId"],
            ),
            object(lad()),
        ),
    ]
}
