//! A project as a client sends it.

use super::*;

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
