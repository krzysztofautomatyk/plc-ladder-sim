//! The steps of a transfer: look, preview, apply, read back. The window and MCP use
//! the same ones, but only the window can apply.

use super::bridge::{self, Installation, TiaError};
use super::export::{export, Block, BlockKind, Package, TagOut, Target};
use super::find::{self, Hit, Problem};
use super::import::{import, Imported, Tree};
use super::mirror::{self, Base, Changes, Draft, Item, Mirror, Table};
use super::model::{keys, Finding, Findings, Level, Project, Unit, UnitKind};
use super::panel;
use super::pictures::{self, Catalogue, Gsd, GsdFacts, Picture};
use super::refs;
use super::starts::Changed;
use super::sync::{self, Row, Side};
use crate::plc::compiler::{Address, LadderElement, Rung};
use crate::plc::notation::format_rung;
use crate::plc::siemens::format_siemens;
use crate::s7::scene::Texts;
use chrono::{Local, Utc};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const KEPT_REQUESTS: usize = 20;

pub type Outcome<T> = Result<T, TiaError>;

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
struct Requests {
    count: u32,
    list: VecDeque<Request>,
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

/// A mirror that was read, and the name of its file.
#[derive(Debug, Clone, Serialize)]
pub struct Archived {
    pub id: String,
    pub mirror: Mirror,
    /// What is different from the import before.
    pub changes: Option<Changes>,
}

/// Limit of an archive that is unpacked: a file must not fill the memory.
const MAX_ARCHIVE: u64 = 1024 * 1024 * 1024;

/// The import that has taken the place of others. The window takes it up when it has one
/// of them open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Successor {
    pub from: Vec<String>,
    pub to: String,
}

#[derive(Default)]
pub struct TiaService {
    folder: RwLock<Option<PathBuf>>,
    /// The project in the window while it is one for Siemens.
    project: RwLock<Option<Project>>,
    requests: Mutex<Requests>,
    /// TIA Portal takes one change at a time.
    busy: Mutex<()>,
    /// File of the project that was made last.
    created: Mutex<Option<PathBuf>>,
    /// The folder of a reading that is under way.
    reading: Mutex<Option<PathBuf>>,
    /// The mirror that was opened last.
    mirror: Mutex<Option<(String, Arc<Mirror>)>>,
    /// Ids of the imports that edits have made in this session, the oldest first.
    drafts: Mutex<std::collections::VecDeque<String>>,
    /// Imports that a change has replaced, and which one it is now, until the window has
    /// it open.
    successor: Mutex<Option<Successor>>,
    /// Scenes that a client has saved, by project, until the window has taken them up.
    scenes: Mutex<BTreeMap<String, Waiting>>,
    /// Where the drawings of the devices are; read once, because it takes seconds.
    catalogue: Mutex<Option<Arc<Catalogue>>>,
}

/// A scene of a client that the window does not have yet.
#[derive(Debug, Clone)]
struct Waiting {
    /// The states of the window that it follows on.
    from: Vec<String>,
    texts: Texts,
    client: String,
    /// The window has it; what it hands over next is newer.
    taken: bool,
}

/// The scene of a project as the clients see it.
#[derive(Debug, Clone)]
pub struct Scene {
    pub texts: Texts,
    pub waiting: bool,
}

/// What the window is told about a scene that waits for it.
#[derive(Debug, Clone, Serialize)]
pub struct Offered {
    pub to: String,
    pub client: String,
    /// The user has changed something in the meantime, so they decide.
    pub conflict: bool,
    pub texts: Texts,
}

/// More projects are never changed at the same time; nothing that waits is dropped.
const MAX_WAITING: usize = 8;

/// What the worker says about a project.
#[derive(Debug, Default, Deserialize)]
struct Inspection {
    project: String,
    #[serde(default)]
    culture: String,
    cpus: Vec<Value>,
}

#[derive(Debug, Default, Deserialize)]
struct Inventory {
    blocks: Vec<OldBlock>,
    tables: Vec<OldTable>,
}

#[derive(Debug, Deserialize)]
struct OldBlock {
    name: String,
    kind: String,
    number: u32,
    #[serde(default)]
    protected: bool,
}

#[derive(Debug, Deserialize)]
struct OldTable {
    tags: Vec<OldTag>,
}

#[derive(Debug, Deserialize)]
struct OldTag {
    name: String,
    address: String,
    r#type: String,
    accessible: bool,
    writable: bool,
    visible: bool,
}

struct Prepared {
    preview: Preview,
    package: Package,
    culture: String,
}

fn strange(e: serde_json::Error) -> TiaError {
    TiaError::new("SDK_ERROR", format!("unexpected answer: {e}"))
}

fn on_disk(e: std::io::Error) -> TiaError {
    TiaError::new("DISK", e.to_string())
}

fn groups_of(project: &Project) -> Vec<String> {
    let mut groups: Vec<String> = Vec::new();
    for unit in &project.programs {
        let all = unit.program.metadata.get(keys::GROUPS);
        groups.extend(all.into_iter().flat_map(|g| g.lines()).map(String::from));
    }
    groups
}

/// Folders and the default tag table, as the worker found them.
fn tree_of(answer: Option<&Value>) -> Tree {
    let mut tree = Tree::default();
    let Some(answer) = answer else {
        return tree;
    };
    let list = |key: &str| answer.get(key).and_then(Value::as_array);
    let groups = list("groups").into_iter().flatten();
    tree.groups = groups
        .filter_map(|g| Some(g.as_str()?.to_string()))
        .collect();
    for file in list("files").into_iter().flatten() {
        let text = |key: &str| file.get(key).and_then(Value::as_str).unwrap_or_default();
        match text("kind") {
            "tags" if file.get("default") == Some(&Value::Bool(true)) => {
                tree.default_table = text("name").to_string();
            }
            "block" => {
                let place = (text("name").to_string(), text("group").to_string());
                tree.blocks.extend([place]);
            }
            _ => {}
        }
    }
    tree
}

/// A file that the worker has left in its folder.
#[derive(Debug, Deserialize)]
struct ToolFile {
    what: String,
    #[serde(default)]
    cpu: String,
    file: String,
}

impl ToolFile {
    /// With the time, so that nothing that is there already is overwritten.
    fn name(&self, project: &str, time: &impl std::fmt::Display) -> String {
        let good = |text: &str| -> String {
            let one = |c: char| match c {
                c if c.is_alphanumeric() || "-_ .".contains(c) => c,
                _ => '_',
            };
            text.chars().map(one).take(60).collect()
        };
        let ending = Path::new(&self.file).extension().unwrap_or_default();
        let about = match self.cpu.as_str() {
            "" => self.what.clone(),
            cpu => format!("{} {}", self.what, good(cpu)),
        };
        let ending = ending.to_string_lossy();
        format!("{} {about} {time}.{ending}", good(project))
    }
}

/// The first sheet with content of a workbook that TIA Portal has written.
fn workbook(path: &Path, key: &str, now: &str) -> Result<Table, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let sheets = crate::xlsx::read(&data)?;
    let mut table = Table {
        key: key.into(),
        made_at: now.into(),
        ..Table::default()
    };
    for sheet in sheets {
        let mut rows = sheet.rows.into_iter().filter(|r| !r.is_empty());
        let Some(head) = rows.next() else { continue };
        if table.head.is_empty() {
            table.head = head;
        } else if table.head != head {
            continue;
        }
        table.rows.extend(rows);
    }
    // One column for each language and extra text, most of them empty in every project.
    let used = |c: &usize| {
        let mut cells = table.rows.iter().filter_map(|r| r.get(*c));
        cells.any(|t| !t.trim().is_empty())
    };
    let columns: Vec<usize> = (0..table.head.len()).filter(used).collect();
    if !table.rows.is_empty() {
        for row in std::iter::once(&mut table.head).chain(&mut table.rows) {
            let cell = |c: &usize| row.get(*c).cloned().unwrap_or_default();
            *row = columns.iter().map(cell).collect();
        }
    }
    Ok(table)
}

/// Alarms came from a file of the user and not from TIA Portal, so a new reading keeps them.
fn keep_alarms(before: &Mirror, found: &mut Mirror) {
    let mut next = found.items().map(|i| i.id).max().unwrap_or_default() + 1;
    for panel in &mut found.panels {
        let old = before.panels.iter().find(|p| p.name == panel.name);
        let alarms = old.into_iter().flat_map(|p| &p.items);
        for item in alarms.filter(|i| i.kind == "alarms") {
            if !panel.items.iter().any(|i| i.kind == "alarms") {
                panel.items.push(Item {
                    id: next,
                    ..item.clone()
                });
                next += 1;
            }
        }
    }
}

/// The GSD files that the devices need, from the project or from the installed ones.
fn gsd_files(mirror: &Mirror) -> Vec<Gsd> {
    let names = pictures::used(&mirror.devices);
    let project = Path::new(&mirror.path).parent();
    let mut folders = Vec::new();
    for tia in bridge::installations() {
        let data = std::env::var_os("ProgramData").map(PathBuf::from);
        let own = data.map(|d| {
            d.join(r"Siemens\Automation")
                .join(format!("Portal V{}", tia.version))
                .join("data")
        });
        let portal = tia.portal().map(|p| p.join("Data"));
        let both = own.into_iter().chain(portal);
        folders.extend(both.map(|d| d.join("XDD").join("GSD")));
    }
    pictures::collect(&names, project, &folders)
}

/// The version of TIA Portal that a project file belongs to: `.ap19` or `.ap15_1`.
fn version_of(path: &Path) -> Outcome<u32> {
    let bad = || {
        TiaError::new(
            "BAD_REQUEST",
            "this is no project file of TIA Portal (.apNN)",
        )
    };
    let ending = path.extension().ok_or_else(bad)?.to_string_lossy();
    let ending = ending.to_lowercase();
    let digits: String = ending
        .strip_prefix("ap")
        .ok_or_else(bad)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let version = digits.parse().map_err(|_| bad())?;
    match path.is_file() {
        true => Ok(version),
        false => Err(TiaError::new("PROJECT_CLOSED", "there is no such file")),
    }
}

/// A new folder for the files of one transfer. In the temporary files of the user and
/// not beside the data of the application: Windows can hide those from TIA Portal when
/// the application runs in a package.
fn work_folder() -> Outcome<PathBuf> {
    let name = format!("plc-ladder-sim-tia-{}", uuid::Uuid::new_v4());
    let folder = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&folder).map_err(on_disk)?;
    Ok(folder)
}

impl TiaService {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The folder for the worker, its files and the backups.
    pub fn open(&self, folder: PathBuf) {
        *self.folder.write() = Some(folder);
    }

    pub fn set_project(&self, project: Option<Project>) {
        *self.project.write() = project;
        self.settle();
        let open = self.opened();
        let mut next = self.successor.lock();
        // The window has taken it up, or it shows another project.
        if next
            .as_ref()
            .is_some_and(|s| !open.is_some_and(|id| s.from.contains(&id)))
        {
            *next = None;
        }
    }

    /// The import that the window has open, by the project that it has handed over.
    fn opened(&self) -> Option<String> {
        self.note("tia:mirror")
    }

    /// A line of the metadata of the main program.
    pub fn note(&self, key: &str) -> Option<String> {
        let project = self.project.read();
        let units = project.iter().flat_map(|p| &p.programs);
        let mut notes = units.filter_map(|u| u.program.metadata.get(key));
        notes.find(|text| !text.is_empty()).cloned()
    }

    // -- the scene: the machines around the CPU and the drawing of them ------------------

    /// What the window has handed over: the project and its scene.
    fn shown_scene(&self) -> Option<(String, Texts)> {
        let id = self.project.read().as_ref().map(|p| p.id.clone())?;
        let text = |key| self.note(key).unwrap_or_default();
        Some((
            id,
            Texts {
                plant: text("s7:plant"),
                hmi: text("s7:hmi"),
            },
        ))
    }

    /// Forgets a scene as soon as the project of the window has it, or a newer one.
    fn settle(&self) {
        let Some((id, texts)) = self.shown_scene() else {
            return;
        };
        let now = texts.revision();
        let mut scenes = self.scenes.lock();
        let done = |w: &Waiting| w.texts.revision() == now || w.taken && !w.from.contains(&now);
        if scenes.get(&id).is_some_and(done) {
            scenes.remove(&id);
        }
    }

    /// The scene of the open project, with the changes that the window has not seen yet.
    pub fn scene(&self) -> Option<Scene> {
        let (project, texts) = self.shown_scene()?;
        let waiting = self.scenes.lock().get(&project).map(|w| w.texts.clone());
        Some(Scene {
            waiting: waiting.is_some(),
            texts: waiting.unwrap_or(texts),
        })
    }

    /// Keeps a scene of a client for the window, if it follows on the one that is there.
    pub fn offer_scene(&self, base: &str, texts: Texts, client: &str) -> Result<(), String> {
        let (id, shown) = self
            .shown_scene()
            .ok_or("NO_PROJECT: no project is open in the window")?;
        let mut scenes = self.scenes.lock();
        if scenes.len() >= MAX_WAITING && !scenes.contains_key(&id) {
            return Err("SCENE_WAITING: too many projects wait for the window".into());
        }
        let old = scenes.get(&id);
        let there = old.map_or_else(|| shown.revision(), |w| w.texts.revision());
        if there != base {
            return Err(format!("SCENE_CHANGED: the revision is {there} now"));
        }
        let mut from = old.map(|w| w.from.clone()).unwrap_or_default();
        from.push(there);
        // The oldest states are gone from every window by now.
        let many = from.len().saturating_sub(200);
        from.drain(..many);
        let one = Waiting {
            from,
            texts,
            client: client.into(),
            taken: false,
        };
        scenes.insert(id, one);
        Ok(())
    }

    /// Projects with a scene that the window should take up, and its revision.
    pub fn waiting_scenes(&self) -> Vec<(String, String)> {
        let scenes = self.scenes.lock();
        let open = scenes.iter().filter(|(_, w)| !w.taken);
        open.map(|(id, w)| (id.clone(), w.texts.revision()))
            .collect()
    }

    /// The scene that waits for a project whose window shows `mine`.
    pub fn offered_scene(&self, project: &str, mine: &Texts) -> Option<Offered> {
        let mine = mine.revision();
        let scenes = self.scenes.lock();
        let w = scenes.get(project).filter(|w| !w.taken)?;
        let to = w.texts.revision();
        (to != mine).then(|| Offered {
            conflict: !w.from.contains(&mine),
            to,
            client: w.client.clone(),
            texts: w.texts.clone(),
        })
    }

    /// The window has taken a scene up, or the user does not want it. A newer one stays.
    pub fn close_scene(&self, project: &str, to: &str, taken: bool) -> bool {
        let mut scenes = self.scenes.lock();
        let Some(w) = scenes.get_mut(project).filter(|w| w.texts.revision() == to) else {
            return false;
        };
        w.taken = taken;
        if !taken {
            scenes.remove(project);
        }
        true
    }

    pub fn successor(&self) -> Option<Successor> {
        self.successor.lock().clone()
    }

    fn newest(&self, id: &str) -> String {
        match self.successor.lock().as_ref() {
            Some(s) if s.from.iter().any(|f| f == id) => s.to.clone(),
            _ => id.to_string(),
        }
    }

    /// The import that the window works with, with the changes that it has not seen yet.
    pub fn current(&self) -> Option<String> {
        self.opened().map(|id| self.newest(&id))
    }

    /// Changes start values of data blocks in the open import.
    pub fn set_starts(
        &self,
        cpu: usize,
        values: &[(String, String)],
    ) -> Outcome<(String, Vec<Changed>)> {
        let none = || TiaError::new("NO_MIRROR", "no imported project is open in the window");
        let id = self.current().ok_or_else(none)?;
        let mut done = Vec::new();
        let (kept, _) = self.changed(&id, |m| {
            done = super::starts::set(m, cpu, values)?;
            Ok(0)
        })?;
        Ok((kept.id, done))
    }

    pub fn is_siemens(&self) -> bool {
        self.project.read().is_some()
    }

    pub fn project(&self) -> Option<Project> {
        self.project.read().clone()
    }

    fn folder(&self, name: &str) -> Outcome<PathBuf> {
        let folder = self.folder.read().clone();
        let folder = folder.ok_or_else(|| TiaError::new("DISK", "there is no data folder"))?;
        let folder = folder.join(name);
        std::fs::create_dir_all(&folder).map_err(on_disk)?;
        Ok(folder)
    }

    fn installation(version: u32) -> Outcome<Installation> {
        let all = bridge::installations();
        all.into_iter()
            .find(|i| i.version == version)
            .ok_or_else(|| {
                let message = format!("TIA Portal V{version} with Openness is not installed");
                TiaError::new("BRIDGE_NOT_INSTALLED", message)
            })
    }

    fn call(&self, version: u32, request: Value, stage: &dyn Fn(&str)) -> Outcome<Value> {
        let folder = self.folder("tia-bridge")?;
        bridge::call(&Self::installation(version)?, &folder, &request, stage)
    }

    // -- looking -------------------------------------------------------------

    /// Installed versions and running portals. Asks TIA Portal for nothing.
    pub fn status(&self) -> Outcome<Value> {
        let mut installed = bridge::installations();
        let mut unusable = Vec::new();
        let mut sessions: Vec<Session> = Vec::new();
        let mut problem = None;
        for tia in &installed {
            let list = self.call(tia.version, json!({"command": "list"}), &|_| {});
            let list =
                list.and_then(|l| serde_json::from_value::<Vec<Session>>(l).map_err(strange));
            match list {
                Ok(list) => {
                    for mut session in list {
                        session.version = tia.version;
                        if !sessions.iter().any(|s| s.process_id == session.process_id) {
                            sessions.push(session);
                        }
                    }
                }
                // A TIA Portal without STEP 7 has no programs to transfer.
                Err(e) if e.code == "BRIDGE_BUILD_FAILED" => unusable.push((tia.version, e)),
                Err(e) => problem = problem.or(Some(e)),
            }
        }
        installed.retain(|i| !unusable.iter().any(|(version, _)| *version == i.version));
        if installed.is_empty() {
            problem = problem.or(unusable.pop().map(|(_, e)| e));
        }
        Ok(json!({"installed": installed, "sessions": sessions, "problem": problem}))
    }

    /// Project and CPUs of a running portal, which may ask the user for access.
    pub fn inspect(&self, process: u32, version: u32, stage: &dyn Fn(&str)) -> Outcome<Value> {
        let request = json!({"command": "inspect", "processId": process});
        self.call(version, request, stage)
    }

    fn inventory(&self, target: &CpuRef, stage: &dyn Fn(&str)) -> Outcome<(Inspection, Inventory)> {
        let request = json!({
            "command": "inspect", "processId": target.process_id, "cpu": target.cpu,
        });
        let found = self.call(target.version, request, stage)?;
        let found: Inspection = serde_json::from_value(found).map_err(strange)?;
        let cpu = found.cpus.iter().find_map(|c| c.get("inventory"));
        let inventory = cpu.ok_or_else(|| {
            let message = format!("there is no CPU {} in the project", target.cpu);
            TiaError::new("TARGET_AMBIGUOUS", message)
        })?;
        let inventory = serde_json::from_value(inventory.clone()).map_err(strange)?;
        Ok((found, inventory))
    }

    // -- to TIA Portal ---------------------------------------------------------

    fn prepare(
        &self,
        project: &Project,
        target: &CpuRef,
        stage: &dyn Fn(&str),
    ) -> Outcome<Prepared> {
        let (found, old) = self.inventory(target, stage)?;
        // Without it the plan only knows less: everything is replaced.
        let current = self.pull(target, false, stage).ok();
        Ok(plan(project, target, &found, &old, current.as_ref()))
    }

    pub fn preview(
        &self,
        project: &Project,
        target: &CpuRef,
        stage: &dyn Fn(&str),
    ) -> Outcome<Preview> {
        Ok(self.prepare(project, target, stage)?.preview)
    }

    /// Checks a project without TIA Portal.
    pub fn check(&self, project: &Project) -> Vec<Finding> {
        export(project, &Target::default()).findings.0
    }

    fn write_files(
        &self,
        package: &Package,
        steps: &[Step],
    ) -> Outcome<(PathBuf, Vec<Value>, Vec<Value>)> {
        let folder = work_folder()?;
        let step = |name: &str, tag: bool| {
            let mut all = steps.iter();
            all.find(|s| s.name == name && (s.kind == "tag") == tag)
                .map_or(Action::Create, |s| s.action)
        };
        let mut files = Vec::new();
        for (i, block) in package.blocks.iter().enumerate() {
            let action = step(&block.name, false);
            if action == Action::Keep {
                continue;
            }
            let file = format!("{:04}.xml", i + 1);
            std::fs::write(folder.join(&file), &block.xml).map_err(on_disk)?;
            files.push(json!({
                "name": block.name, "file": file, "replace": action == Action::Replace,
                "group": block.group,
            }));
        }
        let tags = package.tags.iter().map(|t| {
            json!({
                "name": t.name, "type": t.r#type, "address": t.address, "comment": t.comment,
                "accessible": t.accessible, "writable": t.writable, "visible": t.visible,
                "table": t.table, "replace": step(&t.name, true) == Action::Replace,
            })
        });
        Ok((folder, files, tags.collect()))
    }

    /// Does what `preview` said, if nothing has changed since then. Without `keep_old` the
    /// replaced blocks are gone: TIA Portal does not hand out a block that has errors.
    pub fn apply(
        &self,
        project: &Project,
        target: &CpuRef,
        hash: &str,
        save: bool,
        keep_old: bool,
        stage: &dyn Fn(&str),
    ) -> Outcome<Value> {
        let _turn = self.turn()?;
        let prepared = self.prepare(project, target, stage)?;
        if prepared.preview.hash != hash {
            let message = "the project or TIA Portal has changed since the preview";
            return Err(TiaError::new("STALE_PLAN", message));
        }
        if !prepared.preview.ready {
            return Err(TiaError::new("NOT_READY", "the project has errors"));
        }
        let (folder, files, tags) = self.write_files(&prepared.package, &prepared.preview.steps)?;
        let backup = format!("tia-backup/{}", Utc::now().format("%Y%m%d-%H%M%S-%3f"));
        let backup = self.folder(&backup)?;
        let request = json!({
            "command": "import", "processId": target.process_id, "cpu": target.cpu,
            "folder": folder, "backup": keep_old.then_some(&backup), "files": files, "tags": tags, "groups": groups_of(project),
            "culture": prepared.culture, "save": save,
        });
        let result = self.call(target.version, request, stage);
        let _ = std::fs::remove_dir_all(&folder);
        // An empty folder is no backup.
        let kept = std::fs::remove_dir(&backup).is_err();
        let mut result = result?;
        stage("verify");
        let verified = match self.pull(target, false, stage) {
            Ok(back) => compare(project, &back.project),
            Err(e) => json!({"error": e.message}),
        };
        if let Some(fields) = result.as_object_mut() {
            fields.insert("verified".into(), verified);
            fields.insert("backup".into(), json!(kept.then_some(backup)));
        }
        Ok(result)
    }

    /// Makes a project of TIA Portal with this program. It works without a window.
    pub fn create(
        &self,
        project: &Project,
        new: &NewTiaProject,
        stage: &dyn Fn(&str),
    ) -> Outcome<Value> {
        let _turn = self.turn()?;
        let name = new.name.trim();
        let bad = |c: char| c.is_control() || r#"\/:*?"<>|."#.contains(c);
        if name.is_empty() || name.chars().any(bad) || new.folder.trim().is_empty() {
            return Err(TiaError::new(
                "BAD_REQUEST",
                "give a folder and a name of a project",
            ));
        }
        let target = Target {
            version: new.version,
            ..Target::default()
        };
        let package = export(project, &target);
        if package.findings.failed() {
            return Err(TiaError::new("NOT_READY", "the project has errors"));
        }
        let parent = std::path::Path::new(new.folder.trim());
        // A second attempt must not end at the folder of the first one.
        let name = std::iter::once(name.to_string())
            .chain((2..1000).map(|n| format!("{name}_{n}")))
            .find(|name| !parent.join(name).exists())
            .ok_or_else(|| TiaError::new("CONFLICT", "the folder has too many such projects"))?;
        // A new CPU has an empty OB1.
        let main = package.blocks.iter().filter(|b| b.kind == BlockKind::Ob);
        let steps: Vec<Step> = main.map(|b| step(b, Action::Replace, "")).collect();
        let (folder, files, tags) = self.write_files(&package, &steps)?;
        let request = json!({
            "command": "create", "parent": new.folder.trim(), "name": name, "cpu": new.cpu,
            "order": new.order, "folder": folder, "files": files, "tags": tags, "groups": groups_of(project),
            "culture": target.culture,
        });
        let result = self.call(new.version, request, stage);
        let _ = std::fs::remove_dir_all(&folder);
        let path = result.as_ref().ok().and_then(|r| r.get("path")?.as_str());
        *self.created.lock() = path.map(PathBuf::from);
        result
    }

    /// The file of the project that `create` has made. The window never names a path.
    pub fn created(&self) -> Result<PathBuf, String> {
        let path = self.created.lock().clone();
        let path = path.ok_or("no project has been created yet")?;
        let known = path.extension().is_some_and(|e| {
            let e = e.to_string_lossy().to_lowercase();
            e.strip_prefix("ap")
                .is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '_'))
        });
        match known && path.is_file() {
            true => Ok(path),
            false => Err(format!("{} is gone", path.display())),
        }
    }

    /// Puts the window of a TIA Portal into a rectangle: that of a running one, or of
    /// the project that `create` has made, which is then waited for.
    pub fn arrange(
        &self,
        session: Option<(u32, u32)>,
        place: [i32; 4],
        stage: &dyn Fn(&str),
    ) -> Outcome<()> {
        let [x, y, width, height] = place;
        let mut request = json!({
            "command": "arrange", "x": x, "y": y, "width": width, "height": height,
        });
        let (key, value, version) = match session {
            Some((process, version)) => ("processId", json!(process), version),
            None => {
                let path = self.created().map_err(|e| TiaError::new("NO_WINDOW", e))?;
                let ending = path.extension().unwrap_or_default().to_string_lossy();
                let version: String = ending
                    .chars()
                    .filter(char::is_ascii_digit)
                    .take(2)
                    .collect();
                ("project", json!(path), version.parse().unwrap_or_default())
            }
        };
        if let Some(fields) = request.as_object_mut() {
            fields.insert(key.into(), value);
        }
        self.call(version, request, stage).map(drop)
    }

    // -- both ways ---------------------------------------------------------------

    /// What the project here and the program of the CPU do not have in common.
    pub fn differences(
        &self,
        project: &Project,
        target: &CpuRef,
        compile: bool,
        stage: &dyn Fn(&str),
    ) -> Outcome<Differences> {
        let back = self.pull(target, compile, stage)?;
        Ok(Differences {
            rows: sync::differences(project, &back.project),
            tia: sync::fingerprint(&back.project),
            findings: back.findings.0,
            uncompiled: back.uncompiled,
        })
    }

    /// One program out of both. `tia` is what `differences` has shown.
    pub fn merge(
        &self,
        project: &Project,
        target: &CpuRef,
        tia: &str,
        choices: &BTreeMap<String, Side>,
        stage: &dyn Fn(&str),
    ) -> Outcome<Project> {
        let back = self.pull(target, false, stage)?;
        if back.uncompiled || sync::fingerprint(&back.project) != tia {
            let message = "the program in TIA Portal has changed since the comparison";
            return Err(TiaError::new("STALE_PLAN", message));
        }
        let stamp = format!("{:x}", Utc::now().timestamp_millis());
        sync::merge(project, &back.project, choices, &stamp)
            .map_err(|e| TiaError::new("NOT_READY", e))
    }

    // -- from TIA Portal -------------------------------------------------------

    /// With `compile` TIA Portal compiles the program first, which changes its project:
    /// it hands out compiled blocks only.
    pub fn pull(&self, target: &CpuRef, compile: bool, stage: &dyn Fn(&str)) -> Outcome<Imported> {
        let folder = work_folder()?;
        let request = json!({
            "command": "export", "processId": target.process_id, "cpu": target.cpu,
            "folder": folder, "compile": compile,
        });
        let answer = self.call(target.version, request, stage);
        let (mut files, mut findings) = (Vec::new(), Findings::default());
        let list = answer
            .as_ref()
            .ok()
            .and_then(|a| a.get("files")?.as_array());
        for file in list.into_iter().flatten() {
            let text = |key: &str| file.get(key).and_then(Value::as_str).unwrap_or_default();
            if !text("error").is_empty() {
                // Protected or not compiled.
                findings.add(
                    Level::Warning,
                    text("name"),
                    format!("stays in TIA Portal: {}", text("error")),
                );
                continue;
            }
            // Only names that the worker makes: digits and `.xml`.
            let name = text("file");
            if !name
                .trim_end_matches(".xml")
                .bytes()
                .all(|b| b.is_ascii_digit())
            {
                continue;
            }
            match std::fs::read_to_string(folder.join(name)) {
                Ok(content) => files.push((text("name").to_string(), content)),
                Err(e) => findings.add(Level::Warning, text("name"), e.to_string()),
            }
        }
        let _ = std::fs::remove_dir_all(&folder);
        let tree = tree_of(answer.as_ref().ok());
        let uncompiled = answer?.get("uncompiled") == Some(&Value::Bool(true));
        let mut imported = import(&target.cpu, &files, &tree);
        findings.0.append(&mut imported.findings.0);
        imported.findings = findings;
        imported.uncompiled = uncompiled;
        Ok(imported)
    }

    // -- a whole project -----------------------------------------------------------

    /// Reads devices, networks and all blocks, and keeps them in a file of their own. A
    /// project file is never saved.
    pub fn mirror(
        &self,
        origin: &Origin,
        scope: &Scope,
        stage: &dyn Fn(&str),
    ) -> Outcome<Archived> {
        let _turn = self.turn()?;
        let version = self.version(origin)?;
        let before = match scope.before.as_str() {
            "" => None,
            id => Some(self.mirrored(id)?),
        };
        let mut known = Vec::new();
        for cpu in before.iter().flat_map(|m| &m.cpus) {
            for item in cpu.items.iter().filter(|i| !i.stamp.is_empty()) {
                // One that was refused deserves another try.
                if item.body.is_some() {
                    let key = mirror::stamp_key(&cpu.name, item);
                    known.push(json!({"key": key, "stamp": item.stamp}));
                }
            }
        }
        let folder = work_folder()?;
        *self.reading.lock() = Some(folder.clone());
        let request = json!({
            "command": "everything", "processId": origin.process_id, "path": origin.path.trim(),
            "folder": folder, "compile": scope.compile, "hardware": scope.hardware,
            "drives": scope.drives, "hmi": scope.panels, "known": known,
        });
        let answer = self.call(version, request, stage);
        *self.reading.lock() = None;
        let read = |file: &str| {
            // Only names that the worker makes: digits and `.xml`.
            let digits = file.trim_end_matches(".xml");
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err("a strange name of a file".into());
            }
            std::fs::read_to_string(folder.join(file)).map_err(|e| e.to_string())
        };
        let found = answer.map(|answer| mirror::build(&answer, before.as_deref(), &read, stage));
        let _ = std::fs::remove_dir_all(&folder);
        let mut found = found?;
        found.read_at = Utc::now().to_rfc3339();
        stage("gsd");
        found.gsd = gsd_files(&found);
        if let Some(before) = &before {
            keep_alarms(before, &mut found);
        }
        stage("keep");
        let changes = before.map(|b| mirror::changes(&b, &found));
        let kept = self.keep(found)?;
        Ok(Archived { changes, ..kept })
    }

    /// A request about a project, open or in a file, with a folder for the worker.
    fn work(
        &self,
        origin: &Origin,
        mut request: Value,
        stage: &dyn Fn(&str),
        done: impl FnOnce(Value, &Path) -> Outcome<ToolsDone>,
    ) -> Outcome<ToolsDone> {
        let _turn = self.turn()?;
        let version = self.version(origin)?;
        let folder = work_folder()?;
        *self.reading.lock() = Some(folder.clone());
        if let Some(map) = request.as_object_mut() {
            map.insert("processId".into(), json!(origin.process_id));
            map.insert("path".into(), json!(origin.path.trim()));
            map.insert("folder".into(), json!(folder));
            map.insert("version".into(), json!(version));
        }
        let answer = self.call(version, request, stage);
        *self.reading.lock() = None;
        let done = answer.and_then(|answer| done(answer, &folder));
        let _ = std::fs::remove_dir_all(&folder);
        done
    }

    fn version(&self, origin: &Origin) -> Outcome<u32> {
        match origin.path.trim() {
            "" => Ok(origin.version),
            path => version_of(Path::new(path)),
        }
    }

    /// Lets TIA Portal read or write several things at once. Tables become a part of the
    /// import `id`, files go to the folder `out`.
    pub fn tools(
        &self,
        origin: &Origin,
        id: &str,
        what: &[String],
        language: &str,
        out: Option<&Path>,
        stage: &dyn Fn(&str),
    ) -> Outcome<ToolsDone> {
        let mirror = self.mirrored(id)?;
        let request = json!({"command": "tools", "what": what, "language": language});
        self.work(origin, request, stage, |answer, folder| {
            stage("keep");
            self.done(Mirror::clone(&mirror), &answer, folder, out)
        })
    }

    /// Compares the project with the program in the PLC, which is only read.
    pub fn compare_online(
        &self,
        origin: &Origin,
        id: &str,
        way: &Interface,
        stage: &dyn Fn(&str),
    ) -> Outcome<ToolsDone> {
        let mirror = self.mirrored(id)?;
        let request = json!({
            "command": "compare", "cpu": way.cpu, "mode": way.mode, "pc": way.pc,
            "number": way.number, "target": way.target,
        });
        self.work(origin, request, stage, |answer, folder| {
            self.done(Mirror::clone(&mirror), &answer, folder, None)
        })
    }

    pub fn interfaces(&self, origin: &Origin, stage: &dyn Fn(&str)) -> Outcome<Vec<Interface>> {
        let _turn = self.turn()?;
        let request = json!({
            "command": "interfaces", "processId": origin.process_id, "path": origin.path.trim(),
        });
        let answer = self.call(self.version(origin)?, request, stage)?;
        serde_json::from_value(answer).map_err(strange)
    }

    /// Takes a file with devices or texts into the project that is open in TIA Portal.
    /// It is not saved there: the user looks first.
    pub fn take(
        &self,
        origin: &Origin,
        what: &str,
        file: &Path,
        stage: &dyn Fn(&str),
    ) -> Outcome<Value> {
        if origin.process_id == 0 {
            let message = "open the project in TIA Portal first";
            return Err(TiaError::new("PROJECT_CLOSED", message));
        }
        let _turn = self.turn()?;
        let folder = work_folder()?;
        let request = json!({
            "command": "take", "processId": origin.process_id, "folder": folder,
            "what": what, "file": file,
        });
        let answer = self.call(origin.version, request, stage);
        let _ = std::fs::remove_dir_all(&folder);
        answer
    }

    fn done(
        &self,
        mut mirror: Mirror,
        answer: &Value,
        folder: &Path,
        out: Option<&Path>,
    ) -> Outcome<ToolsDone> {
        let list = |key: &str| answer.get(key).cloned().unwrap_or_else(|| json!([]));
        let now = Utc::now().to_rfc3339();
        let mut notes: Vec<ToolNote> = serde_json::from_value(list("notes")).map_err(strange)?;
        let tables: Vec<Table> = serde_json::from_value(list("tables")).map_err(strange)?;
        for mut table in tables {
            table.made_at.clone_from(&now);
            if let Some(equal) = answer.get("equal").and_then(Value::as_u64) {
                table.note = equal.to_string();
            }
            mirror.put(table);
        }
        let written: Vec<ToolFile> = serde_json::from_value(list("files")).map_err(strange)?;
        let mut files = Vec::new();
        for file in &written {
            let Some(name) = Path::new(&file.file).file_name() else {
                continue;
            };
            let from = folder.join(name);
            if matches!(file.what.as_str(), "alarms" | "textlists") {
                match workbook(&from, &file.what, &now) {
                    Ok(table) => mirror.put(table),
                    Err(text) => notes.push(ToolNote {
                        what: file.what.clone(),
                        text,
                    }),
                }
            }
            if let Some(out) = out {
                let to = out.join(file.name(&mirror.name, &Local::now().format("%Y%m%d-%H%M%S")));
                std::fs::copy(&from, &to).map_err(on_disk)?;
                files.push(to);
            }
        }
        let kept = self.keep(mirror)?;
        Ok(ToolsDone { kept, files, notes })
    }

    /// Changes the import, not the project in TIA Portal.
    fn changed(
        &self,
        id: &str,
        work: impl FnOnce(&mut Mirror) -> Result<usize, String>,
    ) -> Outcome<(Archived, usize)> {
        // One change at a time, each on top of the one before it, whoever makes it.
        let mut row = self.drafts.lock();
        let id = self.newest(id);
        let before = self.mirrored(&id)?;
        let mut mirror = Mirror::clone(&before);
        let item = work(&mut mirror).map_err(|e| {
            let (code, text) = e.split_once(": ").unwrap_or(("BAD_BLOCK", &e));
            TiaError::new(code, text)
        })?;
        let kept = self.keep(mirror)?;
        if kept.id != id {
            let mut next = self.successor.lock();
            let known = next.take().filter(|s| s.to == id);
            let mut from = known.map(|s| s.from).unwrap_or_default();
            from.push(id);
            // A change that was taken back leads to an import that was there before.
            from.retain(|f| *f != kept.id);
            *next = Some(Successor {
                from,
                to: kept.id.clone(),
            });
        }
        // Of a row of changes only the last ones are kept: each has the size of the import.
        row.push_back(kept.id.clone());
        if row.len() > 20 {
            let folder = self.folder("tia-mirror")?;
            if let Some(old) = row.pop_front().filter(|old| *old != kept.id) {
                let _ = std::fs::remove_file(folder.join(format!("{old}.json.gz")));
            }
        }
        Ok((kept, item))
    }

    pub fn edit(&self, id: &str, draft: Draft) -> Outcome<(Archived, usize)> {
        self.changed(id, |m| m.edit(draft))
    }

    pub fn revert(&self, id: &str, item: usize) -> Outcome<(Archived, usize)> {
        self.changed(id, |m| m.revert(item).map(|()| item))
    }

    pub fn table(&self, id: &str, key: &str) -> Outcome<Table> {
        let mirror = self.mirrored(id)?;
        let found = mirror.tables.iter().find(|t| t.key == key).cloned();
        found.ok_or_else(|| TiaError::new("NO_MIRROR", "there is no such table"))
    }

    /// Makes the present state of a table the one that later ones are compared with.
    pub fn set_base(&self, id: &str, key: &str) -> Outcome<Archived> {
        let mut mirror = Mirror::clone(self.mirrored(id)?.as_ref());
        let table = mirror.tables.iter_mut().find(|t| t.key == key);
        let table = table.ok_or_else(|| TiaError::new("NO_MIRROR", "there is no such table"))?;
        table.base = Some(Base {
            made_at: table.made_at.clone(),
            rows: table.rows.clone(),
        });
        self.keep(mirror)
    }

    /// Asks a reading to stop. TIA Portal ends the step that it is at, and nothing is kept.
    pub fn cancel(&self) -> bool {
        let folder = self.reading.lock().clone();
        folder.is_some_and(|f| std::fs::write(f.join("cancel"), b"").is_ok())
    }

    pub(crate) fn keep(&self, mirror: Mirror) -> Outcome<Archived> {
        let text = serde_json::to_vec(&mirror).map_err(strange)?;
        let mut id = hex::encode(Sha256::digest(&text));
        id.truncate(32);
        let folder = self.folder("tia-mirror")?;
        let fresh = folder.join(format!("{id}.part"));
        let write = || -> std::io::Result<()> {
            let file = std::fs::File::create(&fresh)?;
            let mut packed = flate2::write::GzEncoder::new(file, flate2::Compression::default());
            packed.write_all(&text)?;
            packed.finish()?.sync_all()?;
            std::fs::rename(&fresh, folder.join(format!("{id}.json.gz")))
        };
        write().map_err(on_disk)?;
        let index = mirror.index();
        *self.mirror.lock() = Some((id.clone(), Arc::new(mirror)));
        Ok(Archived {
            id,
            mirror: index,
            changes: None,
        })
    }

    /// Adds the alarms of a workbook to a panel, or to the first one when none is named.
    pub fn add_alarms(&self, id: &str, panel: &str, data: &[u8]) -> Outcome<Archived> {
        let bad = |e: String| TiaError::new("BAD_FILE", e);
        let sheets = crate::xlsx::read(data).map_err(bad)?;
        let mut mirror = Mirror::clone(self.mirrored(id)?.as_ref());
        let culture = mirror.languages.first().cloned().unwrap_or_default();
        let tags = panel::alarms(&sheets, &culture);
        if tags.is_empty() {
            return Err(bad("there are no alarms with a trigger tag in it".into()));
        }
        let next = mirror.items().map(|i| i.id).max().unwrap_or_default() + 1;
        let place = mirror.panels.iter().position(|p| p.name == panel);
        let Some(target) = mirror.panels.get_mut(place.unwrap_or_default()) else {
            return Err(bad("the import has no panel".into()));
        };
        target.items.retain(|i| i.kind != "alarms");
        target.items.push(Item {
            id: next,
            kind: "alarms".into(),
            name: "HMI alarms".into(),
            body: Some(mirror::Body {
                tags,
                ..mirror::Body::default()
            }),
            ..Item::default()
        });
        self.keep(mirror)
    }

    pub fn search(&self, id: &str, wanted: &str, language: &str) -> Outcome<Vec<Hit>> {
        Ok(find::search(self.mirrored(id)?.as_ref(), wanted, language))
    }

    pub fn problems(&self, id: &str) -> Outcome<Vec<Problem>> {
        Ok(find::problems(self.mirrored(id)?.as_ref()))
    }

    pub fn on_panels(&self, id: &str, operand: &str) -> Outcome<Vec<Hit>> {
        let mirror = self.mirrored(id)?;
        let mut hits = find::on_panels(&mirror, operand);
        hits.extend(find::references(&mirror, operand));
        Ok(hits)
    }

    /// The tables of tags of all CPUs, for the addresses beside the operands.
    pub fn plc_tags(&self, id: &str) -> Outcome<Vec<Item>> {
        let mirror = self.mirrored(id)?;
        let all = mirror.cpus.iter().flat_map(|c| &c.items);
        Ok(all.filter(|i| i.kind == "tags").cloned().collect())
    }

    /// The file of an import as it is on the disk, for a project file.
    pub fn packed(&self, id: &str) -> Outcome<Vec<u8>> {
        self.mirrored(id)?;
        let path = self.folder("tia-mirror")?.join(format!("{id}.json.gz"));
        std::fs::read(path).map_err(on_disk)
    }

    /// Keeps an import that a project file has brought, if it is what its name says.
    pub fn adopt(&self, id: &str, packed: &[u8]) -> Outcome<()> {
        if self.mirrored(id).is_ok() {
            return Ok(());
        }
        let bad = |e: String| TiaError::new("NO_MIRROR", e);
        let mut text = Vec::new();
        flate2::read::GzDecoder::new(packed)
            .take(MAX_ARCHIVE)
            .read_to_end(&mut text)
            .map_err(|e| bad(e.to_string()))?;
        let sum = hex::encode(Sha256::digest(&text));
        if id.len() != 32 || !sum.starts_with(id) {
            return Err(bad("the import in the file is damaged".into()));
        }
        serde_json::from_slice::<Mirror>(&text).map_err(|e| bad(e.to_string()))?;
        let folder = self.folder("tia-mirror")?;
        let fresh = folder.join(format!("{id}.part"));
        std::fs::write(&fresh, packed).map_err(on_disk)?;
        std::fs::rename(&fresh, folder.join(format!("{id}.json.gz"))).map_err(on_disk)
    }

    /// The GSD files of an import. One from before they were kept still has its project.
    fn gsd(&self, id: &str) -> Outcome<Vec<Gsd>> {
        let mirror = self.mirrored(id)?;
        Ok(match mirror.gsd.is_empty() {
            true => gsd_files(&mirror),
            false => mirror.gsd.clone(),
        })
    }

    pub fn gsd_facts(&self, id: &str) -> Outcome<Vec<GsdFacts>> {
        Ok(self.gsd(id)?.iter().map(pictures::facts).collect())
    }

    pub fn gsd_contents(&self, id: &str) -> Outcome<Vec<(String, Vec<u8>)>> {
        Ok(pictures::contents(&self.gsd(id)?))
    }

    /// Drawings for types of devices, such as `SCALANCE X208 PRO` or `GSD:…/DAP/1`.
    pub fn pictures(&self, id: &str, models: &[String]) -> Outcome<BTreeMap<String, Picture>> {
        let gsd = self.gsd(id)?;
        let mut open = self.catalogue.lock();
        let catalogue = open.get_or_insert_with(|| {
            // The newest version that is installed draws best.
            let mut all = bridge::installations();
            all.sort_by_key(|i| std::cmp::Reverse(i.version));
            let portal = all.iter().find_map(|i| i.portal());
            Arc::new(Catalogue::read(portal.as_deref().unwrap_or(Path::new(""))))
        });
        let catalogue = Arc::clone(catalogue);
        drop(open);
        let one = |model: &String| {
            let picture = match pictures::gsd_name(model) {
                Some(_) => pictures::gsd_picture(&gsd, model),
                None => catalogue.find(model),
            };
            Some((model.clone(), picture?))
        };
        Ok(models.iter().filter_map(one).collect())
    }

    /// The list of everything that was read, without the contents of the blocks.
    pub(crate) fn mirrored(&self, id: &str) -> Outcome<Arc<Mirror>> {
        let mut open = self.mirror.lock();
        if let Some((known, mirror)) = open.as_ref() {
            if known == id {
                return Ok(Arc::clone(mirror));
            }
        }
        let gone = |e: String| TiaError::new("NO_MIRROR", e);
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(gone("this is no name of an imported project".into()));
        }
        let path = self.folder("tia-mirror")?.join(format!("{id}.json.gz"));
        let file = std::fs::File::open(path).map_err(|e| gone(e.to_string()))?;
        let mut text = Vec::new();
        flate2::read::GzDecoder::new(file)
            .take(MAX_ARCHIVE)
            .read_to_end(&mut text)
            .map_err(|e| gone(e.to_string()))?;
        let mirror: Mirror = serde_json::from_slice(&text).map_err(|e| gone(e.to_string()))?;
        if mirror.format != mirror::FORMAT {
            return Err(gone("it was made by another version".into()));
        }
        let mirror = Arc::new(mirror);
        *open = Some((id.to_string(), Arc::clone(&mirror)));
        Ok(mirror)
    }

    pub fn mirror_index(&self, id: &str) -> Outcome<Mirror> {
        Ok(self.mirrored(id)?.index())
    }

    pub fn mirror_calls(&self, id: &str) -> Outcome<Vec<refs::Call>> {
        Ok(refs::calls(self.mirrored(id)?.as_ref()))
    }

    pub fn mirror_uses(
        &self,
        id: &str,
        operand: &str,
        inside: Option<usize>,
    ) -> Outcome<Vec<refs::Use>> {
        Ok(refs::uses(self.mirrored(id)?.as_ref(), operand, inside))
    }

    pub fn mirror_item(&self, id: &str, item: usize) -> Outcome<Item> {
        let mirror = self.mirrored(id)?;
        let found = mirror.item(item).cloned();
        found.ok_or_else(|| TiaError::new("NO_MIRROR", "there is no such block"))
    }

    fn turn(&self) -> Outcome<parking_lot::MutexGuard<'_, ()>> {
        let turn = self.busy.try_lock();
        turn.ok_or_else(|| TiaError::new("BUSY", "another transfer is running"))
    }

    // -- requests of AI clients ------------------------------------------------

    pub fn ask(
        &self,
        client: &str,
        direction: Direction,
        target: CpuRef,
        title: String,
        summary: String,
    ) -> String {
        let mut requests = self.requests.lock();
        for old in requests.list.iter_mut() {
            if old.client == client && old.state == RequestState::Pending {
                old.state = RequestState::Superseded;
            }
        }
        requests.count += 1;
        let id = format!("T{}", requests.count);
        requests.list.push_front(Request {
            id: id.clone(),
            client: client.to_string(),
            at: Utc::now().to_rfc3339(),
            direction,
            target,
            title,
            summary,
            state: RequestState::Pending,
            note: String::new(),
        });
        requests.list.truncate(KEPT_REQUESTS);
        id
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().list.iter().cloned().collect()
    }

    pub fn request(&self, client: &str, id: &str) -> Option<Request> {
        let requests = self.requests.lock();
        let mut all = requests.list.iter();
        all.find(|r| r.id == id && r.client == client).cloned()
    }

    pub fn decide(&self, id: &str, done: bool, note: &str) -> Result<(), String> {
        let mut requests = self.requests.lock();
        let waiting = |r: &&mut Request| r.id == id && r.state == RequestState::Pending;
        let found = requests.list.iter_mut().find(waiting);
        let found = found.ok_or("this request no longer waits for a decision")?;
        found.state = if done {
            RequestState::Done
        } else {
            RequestState::Rejected
        };
        found.note = note.chars().filter(|c| !c.is_control()).take(500).collect();
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// The plan
// ---------------------------------------------------------------------------

fn step(block: &Block, action: Action, detail: &str) -> Step {
    let kind = serde_json::to_value(block.kind).unwrap_or_default();
    Step {
        name: block.name.clone(),
        kind: kind.as_str().unwrap_or_default().to_string(),
        action,
        detail: detail.to_string(),
    }
}

fn plan(
    project: &Project,
    cpu: &CpuRef,
    found: &Inspection,
    old: &Inventory,
    current: Option<&Imported>,
) -> Prepared {
    let mut project = project.clone();
    // OB1 can have any name in TIA Portal.
    let main = old.blocks.iter().find(|b| b.kind == "OB" && b.number == 1);
    if let Some(name) = main.map(|b| b.name.clone()) {
        let mut units = project.programs.iter_mut();
        if let Some(unit) = units.find(|u| u.kind == UnitKind::Main) {
            unit.name = name;
        }
    }
    let class = |kind: &str| match kind {
        "FC" => Some("FC"),
        kind if kind.ends_with("DB") => Some("DB"),
        _ => None,
    };
    let numbers = old.blocks.iter();
    let target = Target {
        version: cpu.version,
        culture: match found.culture.as_str() {
            "" => "en-US".into(),
            culture => culture.into(),
        },
        numbers: numbers
            .filter_map(|b| Some((class(&b.kind)?, b.number, b.name.clone())))
            .collect(),
    };
    let mut package = export(&project, &target);
    if let Some(current) = current {
        sync::keep_values(&mut package, current);
    }
    let same_there = current.map(|c| sync::already_there(&project, &package, c));
    let same_there = same_there.unwrap_or_default();
    let mut steps = Vec::new();
    for block in &package.blocks {
        let there = old.blocks.iter().find(|b| same(&b.name, &block.name));
        let expected = match block.kind {
            BlockKind::Ob => "OB",
            BlockKind::Fc => "FC",
            BlockKind::Db => "GlobalDB",
            BlockKind::Instance => "InstanceDB",
        };
        let action = match there {
            None => Action::Create,
            Some(_) if block.kind == BlockKind::Instance => Action::Keep,
            Some(_) if same_there.contains(&block.name.to_lowercase()) => Action::Keep,
            Some(_) => Action::Replace,
        };
        if let Some(there) = there {
            if there.kind != expected {
                let message = format!("is a {} in TIA Portal, not a {expected}", there.kind);
                package.findings.add(Level::Error, &block.name, message);
            }
            if there.protected {
                let message = "is protected in TIA Portal and cannot be replaced";
                package.findings.add(Level::Error, &block.name, message);
            }
        }
        steps.push(step(block, action, ""));
    }
    for tag in &package.tags {
        steps.push(tag_step(tag, old));
    }
    let mut findings = std::mem::take(&mut package.findings.0);
    findings.sort_by_key(|f| f.level);
    let mut hash = Sha256::new();
    hash.update(format!(
        "{cpu:?}{}{steps:?}{:?}",
        found.project, package.tags
    ));
    for block in &package.blocks {
        hash.update(&block.xml);
    }
    let tia = current.map(|c| sync::fingerprint(&c.project));
    let tia = tia.unwrap_or_default();
    hash.update(&tia);
    Prepared {
        preview: Preview {
            hash: hex::encode(hash.finalize()),
            project: found.project.clone(),
            tia,
            steps,
            ready: !findings.iter().any(|f| f.level == Level::Error),
            findings,
        },
        package,
        culture: target.culture,
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn tag_step(tag: &TagOut, old: &Inventory) -> Step {
    let there = old.tables.iter().flat_map(|t| &t.tags);
    let there = there.into_iter().find(|t| same(&t.name, &tag.name));
    let (action, detail) = match there {
        None => (Action::Create, tag.address.clone()),
        Some(t)
            if same(&t.address, &tag.address)
                && same(&t.r#type, tag.r#type)
                && (t.accessible, t.writable, t.visible)
                    == (tag.accessible, tag.writable, tag.visible) =>
        {
            (Action::Keep, tag.address.clone())
        }
        Some(t) => (
            Action::Replace,
            format!(
                "{} {} → {} {}",
                t.address, t.r#type, tag.address, tag.r#type
            ),
        ),
    };
    Step {
        name: tag.name.clone(),
        kind: "tag".into(),
        action,
        detail,
    }
}

// ---------------------------------------------------------------------------
// Reading back
// ---------------------------------------------------------------------------

/// The networks of a program as text, with every address in one notation. The `Q`
/// output of a block is a coil behind it, as TIA Portal has it.
pub fn networks(unit: &Unit) -> Vec<String> {
    fn plain(list: &[LadderElement]) -> Vec<LadderElement> {
        use LadderElement as E;
        let mut out = Vec::new();
        for e in list {
            let mut e = e.clone();
            let done = match &mut e {
                E::Ton { done_address, .. }
                | E::Tof { done_address, .. }
                | E::Rto { done_address, .. }
                | E::Ctu { done_address, .. }
                | E::Ctd { done_address, .. } => done_address.take(),
                E::ParallelGroup { branches, .. } => {
                    branches.iter_mut().for_each(|b| *b = plain(b));
                    None
                }
                E::Wire { .. } => continue,
                _ => None,
            };
            out.push(e);
            out.extend(done.map(|address| E::Coil {
                id: String::new(),
                address,
            }));
        }
        out
    }
    let name = |a: &Address| Some(format_siemens(a));
    let kept = |rung: &&Rung| {
        let key = format!("{}{}", keys::NETWORK, rung.id);
        rung.enabled || unit.program.metadata.contains_key(&key)
    };
    let rungs = unit.program.rungs.iter().filter(kept);
    rungs
        .map(|rung| {
            if !rung.enabled {
                return "(kept from TIA Portal)".to_string();
            }
            let mut rung = rung.clone();
            rung.elements = plain(&rung.elements);
            rung.or_branches = rung.or_branches.iter().map(|b| plain(b)).collect();
            if rung.or_branches.len() == 1 {
                // One branch is no group.
                rung.elements.splice(0..0, rung.or_branches.remove(0));
            }
            format_rung(&rung, &name)
        })
        .collect()
}

/// Whether TIA Portal now has the networks that were sent. Members of data blocks
/// may come back at other addresses, so names are compared where there is one.
pub fn compare(sent: &Project, back: &Project) -> Value {
    let named = |project: &Project, unit: &Unit| -> Vec<String> {
        let names: BTreeMap<String, String> = project
            .tags
            .iter()
            .map(|t| {
                let a = Address {
                    area: t.area,
                    index: t.index,
                    bit: None,
                };
                (format_siemens(&a), t.name.to_lowercase())
            })
            .collect();
        let replace = |word: &str| names.get(word).cloned().unwrap_or_else(|| word.to_string());
        let end = |c: char| c == ' ' || c == ',' || c == ')' || c == '(' || c == '!';
        let all = networks(unit).into_iter();
        all.map(|text| {
            let parts = text.split_inclusive(end).map(|part| {
                let word = part.trim_end_matches(end);
                part.replacen(word, &replace(word), usize::from(!word.is_empty()))
            });
            parts.collect()
        })
        .collect()
    };
    let (mut equal, mut different) = (0, Vec::new());
    for unit in &sent.programs {
        let other = back.programs.iter().find(|u| {
            (u.kind == UnitKind::Main && unit.kind == UnitKind::Main) || same(&u.name, &unit.name)
        });
        let ours = named(sent, unit);
        let theirs = other.map(|u| named(back, u)).unwrap_or_default();
        for i in 0..ours.len().max(theirs.len()) {
            if ours.get(i) == theirs.get(i) {
                equal += 1;
            } else {
                different.push(format!("{}, network {}", unit.name, i + 1));
            }
        }
    }
    json!({"equal": equal, "different": different})
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod mirror_tests {
    use super::*;

    #[test]
    fn an_import_is_kept_and_found_again() {
        let folder = std::env::temp_dir().join(format!("plc-mirror-{}", uuid::Uuid::new_v4()));
        let service = TiaService::default();
        service.open(folder.clone());
        let mirror = Mirror {
            format: mirror::FORMAT,
            name: "Linia".into(),
            ..Mirror::default()
        };
        let kept = service.keep(mirror).unwrap();
        // As after a new start of the application.
        let again = TiaService::default();
        again.open(folder.clone());
        assert_eq!(again.mirror_index(&kept.id).unwrap().name, "Linia");
        for bad in ["", "../../secret", "00000000000000000000000000000000"] {
            assert_eq!(again.mirror_index(bad).unwrap_err().code, "NO_MIRROR");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn alarms_of_a_workbook_stay_after_a_new_reading() {
        let folder = std::env::temp_dir().join(format!("plc-alarms-{}", uuid::Uuid::new_v4()));
        let service = TiaService::default();
        service.open(folder.clone());
        let panel = mirror::Panel {
            name: "HMI_1".into(),
            ..mirror::Panel::default()
        };
        let mirror = Mirror {
            format: mirror::FORMAT,
            panels: vec![panel],
            ..Mirror::default()
        };
        let id = service.keep(mirror.clone()).unwrap().id;
        let book = |heads: [&str; 4]| {
            let row = |cells: [&str; 4]| cells.map(String::from).to_vec();
            crate::xlsx::write(&[crate::xlsx::Sheet {
                name: "DiscreteAlarms".into(),
                rows: vec![row(heads), row(["1", "Brak oleju", "Alarmy", "3"])],
            }])
            .unwrap()
        };
        let good = book([
            "ID",
            "Alarm text [pl-PL], Alarm text",
            "Trigger tag",
            "Trigger bit",
        ]);
        let kept = service.add_alarms(&id, "HMI_1", &good).unwrap();
        let with = service.mirrored(&kept.id).unwrap();
        assert_eq!(with.panels[0].items[0].kind, "alarms");
        let mut fresh = mirror;
        keep_alarms(&with, &mut fresh);
        let body = fresh.panels[0].items[0].body.as_ref().unwrap();
        assert_eq!(body.tags[0].comment, "Brak oleju");
        // Another workbook is refused and changes nothing.
        let other = book(["A", "B", "C", "D"]);
        for bad in [other.as_slice(), b"text"] {
            let refused = service.add_alarms(&id, "HMI_1", bad).unwrap_err();
            assert_eq!(refused.code, "BAD_FILE");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn tables_of_the_tools_become_a_part_of_the_import() {
        let folder = std::env::temp_dir().join(format!("plc-tools-{}", uuid::Uuid::new_v4()));
        let out = folder.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let service = TiaService::default();
        service.open(folder.clone());
        let mirror = Mirror {
            format: mirror::FORMAT,
            name: "Linia/1".into(),
            ..Mirror::default()
        };
        let sheet = crate::xlsx::Sheet {
            name: "Alarms".into(),
            rows: vec![vec!["ID".into(), "Empty".into()], vec!["1".into()]],
        };
        let book = crate::xlsx::write(&[sheet]).unwrap();
        std::fs::write(folder.join("alarms-0.xlsx"), book).unwrap();
        std::fs::write(folder.join("project.aml"), "aml").unwrap();
        std::fs::write(folder.join("secret.txt"), "x").unwrap();
        let sums = |value: &str| {
            json!({
                "tables": [{"key": "sums", "head": ["a", "b"], "rows": [["Main", value]]}],
                "files": [
                    {"what": "alarms", "cpu": "PLC", "file": "alarms-0.xlsx"},
                    {"what": "aml", "file": "../project.aml"},
                ],
                "notes": [{"what": "texts", "text": "no"}],
            })
        };
        let done = service
            .done(mirror, &sums("1"), &folder, Some(&out))
            .unwrap();
        assert_eq!((done.files.len(), done.notes.len()), (2, 1));
        // A name never leads out of the folder that the user has chosen.
        assert!(done
            .files
            .iter()
            .all(|f| f.parent() == Some(out.as_path()) && f.is_file()));
        let index = &done.kept.mirror;
        assert_eq!((index.tables[0].count, index.tables[0].rows.len()), (1, 0));
        assert_eq!(
            service.table(&done.kept.id, "alarms").unwrap().rows,
            [["1"]]
        );

        // The state of the acceptance stays while new ones come.
        let id = service.set_base(&done.kept.id, "sums").unwrap().id;
        let mirror = Mirror::clone(&service.mirrored(&id).unwrap());
        let done = service.done(mirror, &sums("2"), &folder, None).unwrap();
        assert!(done.files.is_empty());
        let table = service.table(&done.kept.id, "sums").unwrap();
        assert_eq!(table.rows, [["Main", "2"]]);
        assert_eq!(table.base.unwrap().rows, [["Main", "1"]]);
        assert!(service.table(&id, "nothing").is_err());
        assert!(service.set_base(&id, "nothing").is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn files_are_only_taken_into_an_open_project() {
        let service = TiaService::default();
        let origin = Origin {
            process_id: 0,
            version: 19,
            path: "C:/x.ap19".into(),
        };
        let refused = service.take(&origin, "aml", Path::new("C:/x.aml"), &|_| {});
        assert_eq!(refused.unwrap_err().code, "PROJECT_CLOSED");
    }

    #[test]
    fn nothing_is_stopped_when_nothing_is_read() {
        assert!(!TiaService::default().cancel());
    }

    #[test]
    fn only_project_files_are_opened() {
        for bad in ["C:/x.exe", "C:/x", "C:/x.apx"] {
            assert_eq!(version_of(Path::new(bad)).unwrap_err().code, "BAD_REQUEST");
        }
        let gone = version_of(Path::new("C:/nothing/x.ap19")).unwrap_err();
        assert_eq!(gone.code, "PROJECT_CLOSED");
    }
}
