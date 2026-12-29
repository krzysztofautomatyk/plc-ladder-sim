//! Arguments of the tools.

use super::*;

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
