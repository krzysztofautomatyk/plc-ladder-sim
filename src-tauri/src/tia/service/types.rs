//! What the service hands out and keeps in its files.

use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub process_id: u32,
    pub project: String,
    pub with_window: bool,
    #[serde(default)]
    pub version: u32,
}

/// The CPU of an open project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CpuRef {
    pub process_id: u32,
    pub version: u32,
    pub cpu: String,
}

/// A project that does not exist yet.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTiaProject {
    pub version: u32,
    pub folder: String,
    pub name: String,
    pub cpu: String,
    /// `6ES7 511-1AK02-0AB0/V2.9`
    pub order: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Create,
    Replace,
    /// It is there and stays as it is.
    Keep,
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub name: String,
    /// `OB`, `FC`, `DB`, `IDB` or `tag`.
    pub kind: String,
    pub action: Action,
    /// Address of a tag, or what is replaced.
    pub detail: String,
}

/// The two sides next to each other.
#[derive(Debug, Clone, Serialize)]
pub struct Differences {
    pub rows: Vec<Row>,
    /// Stands for the program that TIA Portal has now.
    pub tia: String,
    pub findings: Vec<Finding>,
    pub uncompiled: bool,
}

/// What a transfer would do. `hash` stands for exactly this plan.
#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub hash: String,
    /// Stands for the program that TIA Portal has now.
    pub tia: String,
    pub project: String,
    pub steps: Vec<Step>,
    pub findings: Vec<Finding>,
    pub ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    ToTia,
    FromTia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestState {
    Pending,
    Done,
    Rejected,
    Superseded,
}

/// A transfer that an AI client asks for. Only the user starts it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: String,
    pub client: String,
    pub at: String,
    pub direction: Direction,
    pub target: CpuRef,
    pub title: String,
    pub summary: String,
    pub state: RequestState,
    pub note: String,
}

#[derive(Default)]
pub(super) struct Requests {
    pub(super) count: u32,
    pub(super) list: VecDeque<Request>,
}

/// Where a whole project is read from: a running TIA Portal, or a file that is opened
/// for this in the background.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Origin {
    #[serde(default)]
    pub process_id: u32,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub path: String,
}

/// What to read of a whole project.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Scope {
    /// Compile the blocks that TIA Portal does not hand out otherwise.
    pub compile: bool,
    pub hardware: bool,
    /// Motor data and limits of the drives; slow, because each drive is opened for it.
    pub drives: bool,
    pub panels: bool,
    /// An import from before: only what has changed since then is read.
    pub before: String,
}

/// What the tools have done.
#[derive(Debug, Clone, Serialize)]
pub struct ToolsDone {
    pub kept: Archived,
    /// Files that were written for the user.
    pub files: Vec<PathBuf>,
    /// What went wrong, with the name of the tool.
    pub notes: Vec<ToolNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolNote {
    pub what: String,
    pub text: String,
}

/// One way from this computer to a PLC.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub cpu: String,
    pub mode: String,
    pub pc: String,
    pub number: u32,
    pub target: String,
    pub addresses: Vec<String>,
}
