//! Project files where the user wants them: the windows of the system for opening and
//! saving, and the list of the files that were used last.
//!
//! The web view never decides where something is read or written: a path comes from a
//! window of the system, or it is on the list that such a window has filled.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crate::desktop::safe_name;
use crate::storage;
use crate::tia::service::TiaService;
use crate::xlsx::Sheet;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, Runtime};

const LIST: &str = "recent.json";
/// Of each kind.
const KEPT: usize = 12;
const MAX_FILE: u64 = 256 * 1024 * 1024;
/// The import from TIA Portal inside a project file: `{id, data}`.
pub(crate) const IMPORT: &str = "tiaImport";
/// GSD files of all languages and their bitmaps. An import can name anything else.
const GSD_ENDINGS: [&str; 12] = [
    "gsd", "gse", "gsg", "gsf", "gsi", "gsp", "gss", "xml", "gsdml", "bmp", "dib", "png",
];
/// Its name in the metadata of the main program.
const MIRROR: &str = "tia:mirror";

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

    pub fn remember(&self, folder: &Path, path: &Path, kind: Kind, name: &str, id: &str) {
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
                at: Utc::now().to_rfc3339(),
                id: id.into(),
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
        let all = self.list(folder);
        let known = all.iter().any(|r| r.path == path && r.kind == kind);
        known
            .then_some(())
            .ok_or_else(|| "this file was not opened before".to_string())
    }

    fn path_of(&self, folder: &Path, id: &str) -> Option<PathBuf> {
        let all = self.list(folder).into_iter();
        let mut own = all.filter(|r| r.kind == Kind::Project && !id.is_empty() && r.id == id);
        own.next().map(|r| r.path)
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

fn read(path: &Path) -> Result<String, String> {
    let size = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if size.len() > MAX_FILE {
        return Err("the file is too large".into());
    }
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------------------
// The windows
// ---------------------------------------------------------------------------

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
    let dialog =
        dialog(app, "Wybierz projekt TIA Portal").add_filter("Projekt TIA Portal", &endings);
    let chosen = begin_in(dialog, start).pick_file().await;
    let Some(path) = chosen.map(|f| f.path().to_path_buf()) else {
        return Ok(None);
    };
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let files = app.state::<Files>();
    files.remember(&folder, &path, Kind::Tia, &name, "");
    Ok(Some(path))
}

/// Opens a project file: one of the list, or the one that the user chooses.
pub async fn open<R: Runtime>(
    app: &AppHandle<R>,
    tia: &TiaService,
    path: Option<PathBuf>,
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
            let dialog = dialog(app, "Otwórz projekt")
                .add_filter("Projekt PLC Ladder Simulator", &["plcproj", "json"]);
            let start = start.or_else(|| app.path().document_dir().ok());
            match begin_in(dialog, start).pick_file().await {
                Some(file) => file.path().to_path_buf(),
                None => return Ok(None),
            }
        }
    };
    let unpacked = unpack(&read(&path)?, tia).map_err(|e| damaged(&path, &e))?;
    let project = unpacked.project;
    let files = app.state::<Files>();
    let (name, id) = (field(&project, "name"), field(&project, "id"));
    files.remember(&folder, &path, Kind::Project, name, id);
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
    let known = app.state::<Files>().path_of(&folder, field(&known, "id"));
    let (project, content) = pack(content, tia, |id| import_in(known.as_deref()?, id))?;
    let (name, id) = (field(&project, "name"), field(&project, "id"));
    let path = match (known, ask) {
        (Some(path), Ask::IfNew | Ask::Never) => path,
        (None, Ask::Never) => return Ok(None),
        (known, _) => {
            let (stem, _) = safe_name(&format!("{name}.json"))?;
            let start = known
                .and_then(|p| Some(p.parent()?.to_path_buf()))
                .or_else(|| app.path().document_dir().ok());
            let dialog = dialog(app, "Zapisz projekt jako")
                .add_filter("Projekt PLC Ladder Simulator", &["plcproj"])
                .set_file_name(format!("{stem}.plcproj"));
            let Some(file) = begin_in(dialog, start).save_file().await else {
                return Ok(None);
            };
            let path = file.path().to_path_buf();
            // The window of Linux does not add the ending.
            match path.extension() {
                Some(e) if e.eq_ignore_ascii_case("plcproj") => path,
                _ => PathBuf::from(format!("{}.plcproj", path.display())),
            }
        }
    };
    write(&path, &content)?;
    let files = app.state::<Files>();
    files.remember(&folder, &path, Kind::Project, name, id);
    Ok(Some(path))
}

/// The content of an Excel workbook that the user chooses.
pub async fn pick_workbook<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Vec<u8>>, String> {
    let dialog = dialog(app, "Wybierz plik z alarmami HMI").add_filter("Excel", &["xlsx"]);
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

/// Writes tables into an Excel workbook that the user names.
pub async fn save_workbook<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    sheets: &[Sheet],
) -> Result<Option<PathBuf>, String> {
    let data = crate::xlsx::write(sheets)?;
    let what = ("Zapisz arkusz Excela", "Excel", "xlsx");
    save_as(app, what, name, &data).await
}

/// Writes a ZIP file that the user names.
pub async fn save_archive<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    data: &[u8],
) -> Result<Option<PathBuf>, String> {
    save_as(app, ("Zapisz diagnostykę", "ZIP", "zip"), name, data).await
}

/// Asks where to write a file; `(title, kind, ending)` say what it is.
async fn save_as<R: Runtime>(
    app: &AppHandle<R>,
    (title, kind, ending): (&str, &str, &str),
    name: &str,
    data: &[u8],
) -> Result<Option<PathBuf>, String> {
    let (stem, _) = safe_name(&format!("{name}.json"))?;
    let dialog = dialog(app, title)
        .add_filter(kind, &[ending])
        .set_file_name(format!("{stem}.{ending}"));
    let start = app.path().document_dir().ok();
    let Some(file) = begin_in(dialog, start).save_file().await else {
        return Ok(None);
    };
    let path = match file.path().extension() {
        Some(e) if e.eq_ignore_ascii_case(ending) => file.path().to_path_buf(),
        _ => PathBuf::from(format!("{}.{ending}", file.path().display())),
    };
    std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(path))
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

/// Writes the GSD files of an imported project into a folder that the user chooses.
pub async fn save_gsd<R: Runtime>(
    app: &AppHandle<R>,
    files: Vec<(String, Vec<u8>)>,
) -> Result<Option<PathBuf>, String> {
    let start = app.path().document_dir().ok();
    let dialog = dialog(app, "Folder na pliki GSD");
    let Some(folder) = begin_in(dialog, start).pick_folder().await else {
        return Ok(None);
    };
    let folder = folder.path().to_path_buf();
    for (name, content) in files {
        // Only the name of a file, whatever the import says.
        let name = Path::new(&name).file_name().ok_or("a file has no name")?;
        let ending = Path::new(name).extension().and_then(|e| e.to_str());
        if !ending.is_some_and(|e| GSD_ENDINGS.contains(&e.to_ascii_lowercase().as_str())) {
            tracing::warn!(name = %name.to_string_lossy(), "not a GSD file, so it was not written");
            continue;
        }
        let path = folder.join(name);
        if !path.exists() {
            std::fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(Some(folder))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::tia::mirror::{Mirror, FORMAT};

    fn folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("plc-files-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_newest_file_of_a_project_comes_first_and_old_ones_go() {
        let (folder, files) = (folder(), Files::default());
        let path = |n: usize| folder.join(format!("{n}.plcproj"));
        for n in 0..KEPT + 3 {
            files.remember(&folder, &path(n), Kind::Project, "P", &format!("id{n}"));
        }
        files.remember(&folder, Path::new("C:/x.ap19"), Kind::Tia, "x", "");
        let list = files.list(&folder);
        assert_eq!(list.len(), KEPT + 1);
        assert!(list.iter().all(|r| !r.found));
        // Save as gives the project another file.
        let other = folder.join("other.plcproj");
        files.remember(&folder, &other, Kind::Project, "P", "id9");
        assert_eq!(files.path_of(&folder, "id9"), Some(other.clone()));
        assert_eq!(files.path_of(&folder, ""), None);
        // Only files of the list can be named, and only as what they are.
        assert!(files.known(&folder, &other, Kind::Project).is_ok());
        assert!(files.known(&folder, &other, Kind::Tia).is_err());
        let strange = Path::new("C:/Windows/win.ini");
        assert!(files.known(&folder, strange, Kind::Project).is_err());
        files.forget(&folder, &other).unwrap();
        assert_eq!(files.path_of(&folder, "id9"), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_project_file_carries_its_import_to_another_computer() {
        let (here, there) = (folder(), folder());
        let service = |folder: &Path| {
            let tia = TiaService::default();
            tia.open(folder.to_path_buf());
            tia
        };
        let mirror = Mirror {
            format: FORMAT,
            name: "Linia".into(),
            ..Mirror::default()
        };
        let one = service(&here);
        let id = one.keep(mirror).unwrap().id;
        let project = json!({"id": "p1", "name": "Moj", "programs": [
            {"kind": "main", "program": {"metadata": {MIRROR: id}}}
        ]});
        let (_, content) = pack(&project.to_string(), &one, |_| None).unwrap();
        let file = here.join("Moj.plcproj");
        write(&file, &content).unwrap();

        let two = service(&there);
        assert!(two.mirror_index(&id).is_err());
        // Not known here yet: the file keeps its import even when it is saved.
        let (_, again) = pack(&project.to_string(), &two, |id| import_in(&file, id)).unwrap();
        assert_eq!(again, content);
        let (_, without) = pack(&project.to_string(), &two, |_| None).unwrap();
        assert!(!without.contains(IMPORT));
        let unpacked = unpack(&read(&file).unwrap(), &two).unwrap();
        assert_eq!(unpacked.project, project);
        assert_eq!(unpacked.problem, None);
        assert!(!unpacked.json.contains(IMPORT));
        assert_eq!(two.mirror_index(&id).unwrap().name, "Linia");

        // Data that are not what their name says are not taken, but the project opens.
        let bad = content.replace(
            &format!("\"id\":\"{id}\""),
            "\"id\":\"00000000000000000000000000000000\"",
        );
        let unpacked = unpack(&bad, &two).unwrap();
        assert_eq!(unpacked.project["name"], "Moj");
        assert!(unpacked.problem.is_some());
        assert!(two
            .mirror_index("00000000000000000000000000000000")
            .is_err());
        std::fs::remove_dir_all(here).unwrap();
        std::fs::remove_dir_all(there).unwrap();
    }
}
