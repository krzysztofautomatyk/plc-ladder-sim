//! Project files where the user wants them: the windows of the system for opening and
//! saving, and the list of the files that were used last.
//!
//! The web view never decides where something is read or written: a path comes from a
//! window of the system, or it is on the list that such a window has filled.

mod exports;
mod trust;

pub use exports::{save_archive, save_copy, save_gsd, save_workbook};
pub(crate) use trust::on_a_drive;
pub use trust::{allow_folder, allow_tia, remember_tia};
use trust::{same, with_its_ending};

use crate::desktop::safe_name;
use crate::stamp::Stamp;
use crate::storage;
use crate::tia::service::TiaService;
use crate::xlsx::Sheet;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, Runtime};

const LIST: &str = "recent.json";
/// Of each kind.
const KEPT: usize = 12;
const MAX_FILE: u64 = 256 * 1024 * 1024;
/// The import from TIA Portal inside a project file: `{id, data}`.
pub(crate) const IMPORT: &str = "tiaImport";
/// Its name in the metadata of the main program.
pub(crate) const MIRROR: &str = "tia:mirror";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Project,
    /// A project of TIA Portal, to import from.
    Tia,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub at: String,
    /// Id of the project in the file.
    #[serde(default)]
    pub id: String,
    /// The sum of its content when it was read or written here, to see when somebody else has written it.
    #[serde(default)]
    pub sum: String,
    /// Whether the file is still there; only for the window.
    #[serde(default)]
    pub found: bool,
}

/// When a window of the system may ask for a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// Save as.
    Always,
    /// The first time that a project is saved.
    IfNew,
    /// Auto save.
    Never,
    /// The user has agreed to write over a file that somebody else has changed.
    Over,
    /// A copy for somebody else: the project keeps the file that it has.
    Copy,
}

#[derive(Debug, Clone, Serialize)]
pub struct Opened {
    pub path: PathBuf,
    pub json: String,
    /// Why the import from TIA Portal in the file could not be used. It stays in the file.
    pub import_problem: Option<String>,
}

/// The list, one change at a time.
#[derive(Default)]
pub struct Files(Mutex<()>);

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Files {
    fn read(folder: &Path) -> Vec<Recent> {
        let content = storage::load_with_recovery(folder, LIST);
        let content = content.ok().flatten().unwrap_or_default();
        serde_json::from_str(&content).unwrap_or_default()
    }

    pub fn list(&self, folder: &Path) -> Vec<Recent> {
        let _turn = self.0.lock();
        let mut list = Self::read(folder);
        for item in &mut list {
            item.found = item.path.is_file();
        }
        list
    }

    pub fn remember(&self, folder: &Path, path: &Path, kind: Kind, [name, id, sum]: [&str; 3]) {
        let _turn = self.0.lock();
        let mut list = Self::read(folder);
        // One file for one project: after Save as the new one counts.
        list.retain(|r| r.path != path && !(kind == Kind::Project && !id.is_empty() && r.id == id));
        list.insert(
            0,
            Recent {
                path: path.to_path_buf(),
                name: name.into(),
                kind,
                at: Stamp::now().to_rfc3339(),
                id: id.into(),
                sum: sum.into(),
                found: true,
            },
        );
        let mut seen = 0;
        list.retain(|r| {
            seen += usize::from(r.kind == kind);
            r.kind != kind || seen <= KEPT
        });
        let content = serde_json::to_string_pretty(&list).unwrap_or_default();
        if let Err(e) = storage::save_atomic(folder, LIST, &content) {
            tracing::warn!(error = %e, "the list of recent files was not saved");
        }
    }

    pub fn forget(&self, folder: &Path, path: &Path) -> Result<(), String> {
        let _turn = self.0.lock();
        let mut list = Self::read(folder);
        list.retain(|r| r.path != path);
        let content = serde_json::to_string_pretty(&list).map_err(text)?;
        storage::save_atomic(folder, LIST, &content).map(drop)
    }

    /// A path from the window counts only when it is on the list.
    fn known(&self, folder: &Path, path: &Path, kind: Kind) -> Result<(), String> {
        let _turn = self.0.lock();
        let all = Self::read(folder);
        let known = all.iter().any(|r| same(&r.path, path) && r.kind == kind);
        known
            .then_some(())
            .ok_or_else(|| "this file was not opened before".to_string())
    }

    fn of(&self, folder: &Path, id: &str) -> Option<Recent> {
        let all = self.list(folder).into_iter();
        let mut own = all.filter(|r| r.kind == Kind::Project && !id.is_empty() && r.id == id);
        own.next()
    }
}

// ---------------------------------------------------------------------------
// The file
// ---------------------------------------------------------------------------

fn field<'a>(project: &'a Value, key: &str) -> &'a str {
    project.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub(crate) fn mirror_of(project: &Value) -> Option<String> {
    let programs = project.get("programs")?.as_array()?;
    programs.iter().find_map(|p| {
        let id = p.get("program")?.get("metadata")?.get(MIRROR)?.as_str()?;
        Some(id.to_string())
    })
}

/// The project with its import from TIA Portal, so that the file has everything. An
/// import that this computer cannot read is taken over from the file so far: `old` looks there.
pub(crate) fn pack(
    content: &str,
    tia: &TiaService,
    old: impl FnOnce(&str) -> Option<Value>,
) -> Result<(Value, String), String> {
    let mut project: Value = serde_json::from_str(content).map_err(text)?;
    if let Some(id) = mirror_of(&project) {
        let import = match tia.packed(&id) {
            Ok(data) => Some(json!({"id": id, "data": BASE64_STANDARD.encode(data)})),
            // Without its data the project is still worth saving.
            Err(_) => old(&id),
        };
        if let (Some(import), Some(fields)) = (import, project.as_object_mut()) {
            fields.insert(IMPORT.into(), import);
        }
    }
    let content = serde_json::to_string(&project).map_err(text)?;
    Ok((project, content))
}

/// The import `id` as it stands in a project file.
fn import_in(path: &Path, id: &str) -> Option<Value> {
    import_of(serde_json::from_str(&read(path).ok()?).ok()?, id)
}

/// The import in a project, unpacked. Nothing when there is none or it is damaged.
pub(crate) fn import_read(project: &Value) -> Option<crate::tia::mirror::Mirror> {
    let data = BASE64_STANDARD
        .decode(field(project.get(IMPORT)?, "data"))
        .ok()?;
    crate::tia::service::read_archive(&data)
}

pub(crate) fn import_of(mut project: Value, id: &str) -> Option<Value> {
    let import = project.as_object_mut()?.remove(IMPORT)?;
    (field(&import, "id") == id).then_some(import)
}

/// What was taken out of a project file.
pub(crate) struct Unpacked {
    pub project: Value,
    pub json: String,
    /// Why the import from TIA Portal in the file could not be used.
    pub problem: Option<String>,
}

/// Takes the import out of the file and keeps it where the application reads it.
pub(crate) fn unpack(content: &str, tia: &TiaService) -> Result<Unpacked, String> {
    let mut project: Value = serde_json::from_str(content).map_err(text)?;
    let import = project.as_object_mut().and_then(|p| p.remove(IMPORT));
    let problem = import.and_then(|import| {
        let data = BASE64_STANDARD.decode(field(&import, "data"));
        let kept = data.map_err(text).and_then(|data| {
            tia.adopt(field(&import, "id"), &data)
                .map_err(|e| e.message)
        });
        kept.err()
    });
    if let Some(e) = &problem {
        tracing::warn!(error = %e, "the import from TIA Portal in this file was not read");
    }
    let json = serde_json::to_string(&project).map_err(text)?;
    Ok(Unpacked {
        project,
        json,
        problem,
    })
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    storage::replace(path, content.as_bytes(), true)
}

fn sum(content: &str) -> String {
    hex::encode(Sha256::digest(content))
}

/// Refuses to write over what another computer or program has put into the file since it was read or written here.
fn untouched(last: &Recent) -> Result<(), String> {
    // A list of an older version has no sum, and a file that is gone can be written again.
    if last.sum.is_empty() || !last.path.is_file() {
        return Ok(());
    }
    match read(&last.path) {
        Ok(content) if sum(&content) == last.sum => Ok(()),
        // Also one that cannot be read: what is in it is not known.
        _ => Err(format!("FILE_CHANGED: {}", last.path.display())),
    }
}

/// Tells about the backup when the file itself is damaged.
fn damaged(path: &Path, error: &str) -> String {
    let mut backup = path.as_os_str().to_os_string();
    backup.push(".bak");
    let backup = PathBuf::from(backup);
    if backup.is_file() {
        format!("{error}. {} is from the save before", backup.display())
    } else {
        error.to_string()
    }
}

pub fn read(path: &Path) -> Result<String, String> {
    let size = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if size.len() > MAX_FILE {
        return Err("the file is too large".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // An editor of Windows can put a mark at the beginning.
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    })
}

// ---------------------------------------------------------------------------
// The windows
// ---------------------------------------------------------------------------

/// Whether the window of the application speaks English. It tells it when it opens.
static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn speak(language: Language) {
    ENGLISH.store(language == Language::En, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Pl,
    En,
}

/// The text in the language of the window.
pub(crate) fn said<'t>(polish: &'t str, english: &'t str) -> &'t str {
    match ENGLISH.load(Ordering::Relaxed) {
        true => english,
        false => polish,
    }
}

fn dialog<R: Runtime>(app: &AppHandle<R>, title: &str) -> rfd::AsyncFileDialog {
    let dialog = rfd::AsyncFileDialog::new().set_title(title);
    match app.get_webview_window("main") {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    }
}

fn data_folder<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(text)
}

fn begin_in(dialog: rfd::AsyncFileDialog, folder: Option<PathBuf>) -> rfd::AsyncFileDialog {
    match folder.filter(|f| f.is_dir()) {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

pub fn recent<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<Recent>, String> {
    Ok(app.state::<Files>().list(&data_folder(app)?))
}

pub fn forget<R: Runtime>(app: &AppHandle<R>, path: &Path) -> Result<Vec<Recent>, String> {
    app.state::<Files>().forget(&data_folder(app)?, path)?;
    recent(app)
}

/// Lets the user choose a project of TIA Portal. `None` when they gave up.
pub async fn pick_tia<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, String> {
    let folder = data_folder(app)?;
    let last = app.state::<Files>().list(&folder);
    let last = last.iter().find(|r| r.kind == Kind::Tia);
    // The folder of a project has the name of the project; the others stand beside it.
    let start = last
        .and_then(|r| Some(r.path.parent()?.parent()?.to_path_buf()))
        .or_else(|| Some(app.path().document_dir().ok()?.join("Automation")));
    let endings = ["ap20", "ap19", "ap18", "ap17"];
    let dialog = dialog(
        app,
        said(
            "Wybierz projekt TIA Portal",
            "Choose a project of TIA Portal",
        ),
    )
    .add_filter(said("Projekt TIA Portal", "TIA Portal project"), &endings);
    let chosen = begin_in(dialog, start).pick_file().await;
    let Some(path) = chosen.map(|f| f.path().to_path_buf()) else {
        return Ok(None);
    };
    remember_tia(app, &path)?;
    Ok(Some(path))
}

/// Opens a project file: one of the list, or the one that the user chooses. With `import` its project becomes one of
/// its own, so the file does not count as the place where it is saved.
pub async fn open<R: Runtime>(
    app: &AppHandle<R>,
    tia: &TiaService,
    path: Option<PathBuf>,
    import: bool,
) -> Result<Option<Opened>, String> {
    let folder = data_folder(app)?;
    let path = match path {
        Some(path) => {
            app.state::<Files>().known(&folder, &path, Kind::Project)?;
            path
        }
        None => {
            let last = app.state::<Files>().list(&folder);
            let last = last.iter().find(|r| r.kind == Kind::Project);
            let start = last.and_then(|r| Some(r.path.parent()?.to_path_buf()));
            let title = match import {
                true => said("Importuj projekt z pliku", "Import a project from a file"),
                false => said("Otwórz projekt", "Open project"),
            };
            let dialog = dialog(app, title).add_filter(
                said(
                    "Projekt PLC Ladder Simulator",
                    "PLC Ladder Simulator project",
                ),
                &["plcproj", "json"],
            );
            let start = start.or_else(|| app.path().document_dir().ok());
            match begin_in(dialog, start).pick_file().await {
                Some(file) => file.path().to_path_buf(),
                None => return Ok(None),
            }
        }
    };
    let content = read(&path)?;
    let unpacked = unpack(&content, tia).map_err(|e| damaged(&path, &e))?;
    let project = unpacked.project;
    if !import {
        let files = app.state::<Files>();
        let (name, id) = (field(&project, "name"), field(&project, "id"));
        files.remember(&folder, &path, Kind::Project, [name, id, &sum(&content)]);
    }
    Ok(Some(Opened {
        path,
        json: unpacked.json,
        import_problem: unpacked.problem,
    }))
}

/// Writes the project into its file. `None` when it has none and the user gave up, or
/// was not to be asked.
pub async fn save<R: Runtime>(
    app: &AppHandle<R>,
    tia: &TiaService,
    content: &str,
    ask: Ask,
) -> Result<Option<PathBuf>, String> {
    let folder = data_folder(app)?;
    let known: Value = serde_json::from_str(content).map_err(text)?;
    let last = app.state::<Files>().of(&folder, field(&known, "id"));
    let known = last.as_ref().map(|r| r.path.clone());
    if let (Some(last), Ask::IfNew | Ask::Never) = (&last, ask) {
        untouched(last)?;
    }
    let (project, content) = pack(content, tia, |id| import_in(known.as_deref()?, id))?;
    let (name, id) = (field(&project, "name"), field(&project, "id"));
    let path = match (known, ask) {
        (Some(path), Ask::IfNew | Ask::Never | Ask::Over) => path,
        (None, Ask::Never | Ask::Over) => return Ok(None),
        (known, _) => {
            let (stem, _) = safe_name(&format!("{name}.json"))?;
            let start = known
                .and_then(|p| Some(p.parent()?.to_path_buf()))
                .or_else(|| app.path().document_dir().ok());
            let title = match ask {
                Ask::Copy => said("Eksportuj kopię projektu", "Export a copy of the project"),
                _ => said("Zapisz projekt jako", "Save project as"),
            };
            let dialog = dialog(app, title)
                .add_filter(
                    said(
                        "Projekt PLC Ladder Simulator",
                        "PLC Ladder Simulator project",
                    ),
                    &["plcproj"],
                )
                .set_file_name(format!("{stem}.plcproj"));
            let Some(file) = begin_in(dialog, start).save_file().await else {
                return Ok(None);
            };
            with_its_ending(file.path(), "plcproj")?
        }
    };
    write(&path, &content)?;
    if ask != Ask::Copy {
        let files = app.state::<Files>();
        files.remember(&folder, &path, Kind::Project, [name, id, &sum(&content)]);
    }
    Ok(Some(path))
}

/// The content of an Excel workbook that the user chooses.
pub async fn pick_workbook<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Vec<u8>>, String> {
    let dialog = dialog(
        app,
        said(
            "Wybierz plik z alarmami HMI",
            "Choose the file with HMI alarms",
        ),
    )
    .add_filter("Excel", &["xlsx"]);
    let start = app.path().document_dir().ok();
    let Some(file) = begin_in(dialog, start).pick_file().await else {
        return Ok(None);
    };
    let size = std::fs::metadata(file.path()).map_err(text)?.len();
    if size > MAX_FILE {
        return Err("the file is too large".into());
    }
    std::fs::read(file.path()).map(Some).map_err(text)
}

pub async fn pick_folder<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
) -> Result<Option<PathBuf>, String> {
    let start = app.path().document_dir().ok();
    let folder = begin_in(dialog(app, title), start).pick_folder().await;
    Ok(folder.map(|f| f.path().to_path_buf()))
}

pub async fn pick_file<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    ending: &str,
) -> Result<Option<PathBuf>, String> {
    let start = app.path().document_dir().ok();
    let dialog = dialog(app, title).add_filter(ending.to_uppercase(), &[ending]);
    let file = begin_in(dialog, start).pick_file().await;
    Ok(file.map(|f| f.path().to_path_buf()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
