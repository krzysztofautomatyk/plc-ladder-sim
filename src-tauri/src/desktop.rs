//! What the window needs from the desktop around it: facts about the build,
//! pages of the project in the browser, and exports saved where the user finds
//! them. The webview has no rights of its own to any of this.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Manager, Runtime};

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
/// Endings that an export may have. None of them runs on a double click.
const ENDINGS: [&str; 6] = ["json", "md", "csv", "hex", "txt", "plcproj"];
const MAX_BYTES: usize = 20 * 1024 * 1024;
const MAX_NAME: usize = 100;
/// The user's saved project, restored when the app opens again.
const PROJECT_FILE: &str = "project.json";
/// All projects of the workspace (catalog, favorites, last project, UI prefs).
const WORKSPACE_FILE: &str = "workspace.json";

#[derive(Debug, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub tauri_version: &'static str,
    /// Version of the webview, or none if it does not tell.
    pub webview_version: Option<String>,
    pub os: &'static str,
    pub arch: &'static str,
    pub debug: bool,
    pub data_folder: Option<String>,
}

pub fn app_info<R: Runtime>(app: &AppHandle<R>) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        tauri_version: tauri::VERSION,
        webview_version: tauri::webview_version().ok(),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        debug: cfg!(debug_assertions),
        data_folder: app
            .path()
            .app_data_dir()
            .ok()
            .map(|folder| folder.display().to_string()),
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectLink {
    Repository,
    Releases,
    Documentation,
    Issues,
    Security,
}

fn address(link: ProjectLink) -> String {
    let page = match link {
        ProjectLink::Repository => "",
        ProjectLink::Releases => "/releases",
        ProjectLink::Documentation => "/tree/main/docs",
        ProjectLink::Issues => "/issues/new",
        ProjectLink::Security => "/blob/main/SECURITY.md",
    };
    format!("{REPOSITORY}{page}")
}

pub fn open_link(link: ProjectLink) -> Result<(), String> {
    let address = address(link);
    let mut command = if cfg!(windows) {
        let mut command = Command::new("rundll32");
        command.args(["url.dll,FileProtocolHandler", &address]);
        command
    } else {
        let mut command = Command::new(if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        });
        command.arg(&address);
        command
    };
    run(&mut command)
}

fn run(command: &mut Command) -> Result<(), String> {
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    // Waited for elsewhere, so that no finished process is left behind.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct SavedFile {
    pub name: String,
    pub path: PathBuf,
    /// The same file was there already, so nothing was written.
    pub unchanged: bool,
}

/// A name that every system takes, from one that may hold anything.
pub(crate) fn safe_name(name: &str) -> Result<(String, String), String> {
    let (stem, ending) = name.rsplit_once('.').ok_or("the name has no ending")?;
    let ending = ending.to_ascii_lowercase();
    if !ENDINGS.contains(&ending.as_str()) {
        return Err(format!("files with the ending .{ending} are not saved"));
    }
    let stem: String = stem
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(MAX_NAME)
        .collect();
    let stem = stem.trim_matches([' ', '.']);
    // Windows keeps these names for devices, whatever the ending is.
    let first = stem.split('.').next().unwrap_or_default().to_uppercase();
    let device = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (first.len() == 4
            && (first.starts_with("COM") || first.starts_with("LPT"))
            && first.ends_with(|c: char| c.is_ascii_digit()));
    let stem = match stem {
        "" => "plik".to_string(),
        stem if device => format!("_{stem}"),
        stem => stem.to_string(),
    };
    Ok((stem, ending))
}

/// Writes a new file and never over another one. A file with the same content is
/// used as it is.
pub fn save(folder: &Path, name: &str, content: &str) -> Result<SavedFile, String> {
    if content.len() > MAX_BYTES {
        return Err("the file is too large".into());
    }
    let (stem, ending) = safe_name(name)?;
    for number in 1..1000 {
        let name = match number {
            1 => format!("{stem}.{ending}"),
            n => format!("{stem} ({n}).{ending}"),
        };
        let path = folder.join(&name);
        let created = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        match created {
            Ok(mut file) => {
                let written = file
                    .write_all(content.as_bytes())
                    .and_then(|()| file.sync_all());
                if let Err(e) = written {
                    drop(file);
                    // Half a file must not look like an export.
                    let _ = std::fs::remove_file(&path);
                    return Err(format!("{}: {e}", path.display()));
                }
                return Ok(SavedFile {
                    name,
                    path,
                    unchanged: false,
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let same_size = std::fs::metadata(&path)
                    .is_ok_and(|m| m.is_file() && m.len() == content.len() as u64);
                if same_size && std::fs::read(&path).is_ok_and(|b| b == content.as_bytes()) {
                    return Ok(SavedFile {
                        name,
                        path,
                        unchanged: true,
                    });
                }
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Err("there are too many files with this name".into())
}

/// Atomic save with one-generation backup: the previous file becomes `<name>.bak`
/// before the temporary file replaces it. A crash leaves either old or new data.
pub(crate) fn save_atomic(folder: &Path, name: &str, content: &str) -> Result<String, String> {
    if content.len() > MAX_BYTES {
        return Err("the project file is too large".into());
    }
    // Two at once would write the same temporary file.
    static ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let _one = ONE.lock();
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let path = folder.join(name);
    let tmp = folder.join(format!("{name}.tmp"));
    let write = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()
    })();
    if let Err(e) = write {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", tmp.display()));
    }
    if path.is_file() && read_valid_json(&path).is_some() {
        let backup = folder.join(format!("{name}.bak"));
        let backup_tmp = folder.join(format!("{name}.bak.tmp"));
        let result = (|| -> std::io::Result<()> {
            std::fs::copy(&path, &backup_tmp)?;
            // Opened for writing: Windows refuses to flush a read-only handle.
            std::fs::OpenOptions::new()
                .write(true)
                .open(&backup_tmp)?
                .sync_all()?;
            match std::fs::rename(&backup_tmp, &backup) {
                Ok(()) => Ok(()),
                Err(first) => {
                    if backup.exists() {
                        std::fs::remove_file(&backup)?;
                        std::fs::rename(&backup_tmp, &backup)?;
                        Ok(())
                    } else {
                        Err(first)
                    }
                }
            }
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_file(&backup_tmp);
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("{}: {e}", backup.display()));
        }
    }
    if let Err(first) = std::fs::rename(&tmp, &path) {
        // On Windows a rename over an existing file fails; replace it explicitly.
        if path.exists() {
            if let Err(e) = std::fs::remove_file(&path) {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("{}: {e}", path.display()));
            }
            if let Err(e) = std::fs::rename(&tmp, &path) {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("{}: {e}", path.display()));
            }
        } else {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("{}: {first}", path.display()));
        }
    }
    Ok(path.display().to_string())
}

fn read_valid_json(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_BYTES as u64 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?;
    Some(text)
}

/// Reads a saved JSON document and falls back to its backup when the main file
/// is missing or damaged — crash recovery after an interrupted write.
pub(crate) fn load_with_recovery(folder: &Path, name: &str) -> Result<Option<String>, String> {
    let path = folder.join(name);
    let backup = folder.join(format!("{name}.bak"));
    if let Some(text) = read_valid_json(&path) {
        return Ok(Some(text));
    }
    if let Some(text) = read_valid_json(&backup) {
        return Ok(Some(text));
    }
    if path.is_file() {
        return Err(format!("{}: not valid project JSON", path.display()));
    }
    if backup.is_file() {
        return Err(format!("{}: not valid project JSON", backup.display()));
    }
    Ok(None)
}

/// Saves the current project JSON in the app data folder (overwrites the previous one).
fn save_project_in(folder: &Path, content: &str) -> Result<String, String> {
    save_atomic(folder, PROJECT_FILE, content)
}

fn load_project_in(folder: &Path) -> Result<Option<String>, String> {
    load_with_recovery(folder, PROJECT_FILE)
}

/// Saves the project in the app data folder and gives the file path.
pub fn save_project<R: Runtime>(app: &AppHandle<R>, content: &str) -> Result<String, String> {
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    save_project_in(&folder, content)
}

/// Reads the saved project, or `None` when the user has not saved one yet.
pub fn load_project<R: Runtime>(app: &AppHandle<R>) -> Result<Option<String>, String> {
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    load_project_in(&folder)
}

/// Saves the whole workspace (all projects, favorites, last project) atomically.
pub fn save_workspace<R: Runtime>(app: &AppHandle<R>, content: &str) -> Result<String, String> {
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    save_atomic(&folder, WORKSPACE_FILE, content)
}

/// Reads the workspace, falling back to its backup after damage.
pub fn load_workspace<R: Runtime>(app: &AppHandle<R>) -> Result<Option<String>, String> {
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    load_with_recovery(&folder, WORKSPACE_FILE)
}

/// The file that `show` may show. The window cannot name another one.
#[derive(Default)]
pub struct LastSaved(Mutex<Option<PathBuf>>);

impl LastSaved {
    pub fn set(&self, path: &Path) {
        *self.0.lock() = Some(path.to_path_buf());
    }
}

/// Shows a file in its folder.
pub fn show_path(path: &Path) -> Result<(), String> {
    run(&mut show_command(path))
}

/// Opens a file with its own program, as a double click does. Only for a path that the
/// application has made itself.
pub fn open_path(path: &Path) -> Result<(), String> {
    let mut command = if cfg!(windows) {
        // Not `cmd /c start`: that would read `&` in a name as a command.
        Command::new("explorer")
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    run(command.arg(path))
}

pub fn show(last: &LastSaved) -> Result<(), String> {
    let path = last.0.lock().clone().ok_or("nothing has been saved yet")?;
    if !path.is_file() {
        return Err(format!("{} is gone", path.display()));
    }
    run(&mut show_command(&path))
}

#[cfg(windows)]
fn show_command(path: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("explorer");
    // Explorer wants the quotes around the path only. A file name has none.
    command.raw_arg(format!("/select,\"{}\"", path.display()));
    command
}

#[cfg(target_os = "macos")]
fn show_command(path: &Path) -> Command {
    let mut command = Command::new("open");
    command.arg("-R").arg(path);
    command
}

#[cfg(not(any(windows, target_os = "macos")))]
fn show_command(path: &Path) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(path.parent().unwrap_or(path));
    command
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("plc-save-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn files(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn same_content_is_saved_once_and_other_content_beside_it() {
        let folder = Folder::new();
        assert!(!save(&folder.0, "a.json", "one").unwrap().unchanged);
        assert!(save(&folder.0, "a.json", "one").unwrap().unchanged);
        let second = save(&folder.0, "a.json", "two").unwrap();
        assert_eq!(second.name, "a (2).json");
        assert!(save(&folder.0, "a.json", "two").unwrap().unchanged);
        assert_eq!(folder.files(), ["a (2).json", "a.json"]);
        assert_eq!(std::fs::read(folder.0.join("a.json")).unwrap(), b"one");
    }

    #[test]
    fn name_cannot_leave_the_folder_or_be_a_program() {
        let folder = Folder::new();
        for (name, saved) in [
            ("../../x.json", "_.._x.json"),
            ("C:\\x\\y.md", "C__x_y.md"),
            ("nul.txt", "_nul.txt"),
            ("com1.csv", "_com1.csv"),
            (" . .json", "plik.json"),
            ("Pompa: 1/2?.JSON", "Pompa_ 1_2_.json"),
            ("a\nb.hex", "a_b.hex"),
        ] {
            let file = save(&folder.0, name, name).unwrap();
            assert_eq!(file.name, saved, "{name}");
            assert_eq!(file.path.parent().unwrap(), folder.0);
        }
        for name in ["x.exe", "x.bat", "x.lnk", "x", "x.json.ps1", ""] {
            assert!(save(&folder.0, name, "x").is_err(), "{name}");
        }
    }

    #[test]
    fn missing_folder_is_an_error() {
        let folder = Folder::new();
        assert!(save(&folder.0.join("none"), "a.md", "x").is_err());
        assert!(show(&LastSaved::default()).is_err());
    }

    #[test]
    fn project_is_saved_loaded_and_overwritten() {
        let folder = Folder::new();
        let dir = folder.0.join("app-data");
        assert_eq!(load_project_in(&dir).unwrap(), None);
        let first = save_project_in(&dir, "{\"name\":\"one\"}").unwrap();
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"one\"}")
        );
        let second = save_project_in(&dir, "{\"name\":\"two\"}").unwrap();
        assert_eq!(first, second);
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"two\"}")
        );
        assert!(save_project_in(&dir, &"x".repeat(MAX_BYTES + 1)).is_err());
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"two\"}")
        );
    }

    #[test]
    fn damaged_project_falls_back_to_its_backup() {
        let folder = Folder::new();
        let dir = folder.0.join("app-data");
        save_project_in(&dir, "{\"name\":\"one\"}").unwrap();
        save_project_in(&dir, "{\"name\":\"two\"}").unwrap();
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"two\"}")
        );
        std::fs::write(dir.join("project.json"), "{broken").unwrap();
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"one\"}")
        );
        std::fs::remove_file(dir.join("project.json")).unwrap();
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"one\"}")
        );
        std::fs::write(dir.join("project.json.bak"), "not json").unwrap();
        assert!(load_project_in(&dir).is_err());
    }

    #[test]
    fn corrupt_primary_does_not_destroy_the_good_backup_on_the_next_save() {
        let folder = Folder::new();
        let dir = folder.0.join("app-data");
        save_project_in(&dir, "{\"name\":\"one\"}").unwrap();
        save_project_in(&dir, "{\"name\":\"two\"}").unwrap();
        std::fs::write(dir.join("project.json"), "{broken").unwrap();
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"one\"}")
        );

        // Saving after a damaged primary must not copy the damaged file over
        // the only good backup.
        save_project_in(&dir, "{\"name\":\"three\"}").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("project.json.bak")).unwrap(),
            "{\"name\":\"one\"}"
        );
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"three\"}")
        );
        std::fs::write(dir.join("project.json"), "{broken again").unwrap();
        assert_eq!(
            load_project_in(&dir).unwrap().as_deref(),
            Some("{\"name\":\"one\"}")
        );
    }

    #[test]
    fn workspace_is_saved_atomically_with_backup() {
        let folder = Folder::new();
        let dir = folder.0.join("app-data");
        assert_eq!(load_with_recovery(&dir, WORKSPACE_FILE).unwrap(), None);
        save_atomic(&dir, WORKSPACE_FILE, "{\"projects\":[]}").unwrap();
        save_atomic(&dir, WORKSPACE_FILE, "{\"projects\":[1]}").unwrap();
        assert_eq!(
            load_with_recovery(&dir, WORKSPACE_FILE).unwrap().as_deref(),
            Some("{\"projects\":[1]}")
        );
        std::fs::write(dir.join(WORKSPACE_FILE), "damaged").unwrap();
        assert_eq!(
            load_with_recovery(&dir, WORKSPACE_FILE).unwrap().as_deref(),
            Some("{\"projects\":[]}")
        );
    }

    #[test]
    fn saves_at_the_same_time_leave_one_whole_file() {
        let folder = Folder::new();
        let dir = folder.0.join("app-data");
        std::thread::scope(|s| {
            for n in 0..8 {
                let dir = &dir;
                s.spawn(move || {
                    let text = format!(
                        "{{\"projects\":[{}]}}",
                        vec![n.to_string(); 20_000].join(",")
                    );
                    for _ in 0..5 {
                        save_atomic(dir, WORKSPACE_FILE, &text).unwrap();
                    }
                });
            }
        });
        for name in [WORKSPACE_FILE.to_string(), format!("{WORKSPACE_FILE}.bak")] {
            let text = std::fs::read_to_string(dir.join(name)).unwrap();
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            let all = value["projects"].as_array().unwrap();
            assert!(all.len() == 20_000 && all.iter().all(|one| *one == all[0]));
        }
    }

    #[test]
    fn links_stay_in_the_project() {
        assert!(REPOSITORY.starts_with("https://github.com/"));
        for link in [
            ProjectLink::Repository,
            ProjectLink::Releases,
            ProjectLink::Documentation,
            ProjectLink::Issues,
            ProjectLink::Security,
        ] {
            assert!(address(link).starts_with(REPOSITORY));
        }
    }
}
