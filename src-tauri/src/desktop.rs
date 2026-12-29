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
    open_page(&address(link))
}

/// Shows a page in the browser. Only for an address that the application has made itself.
pub fn open_page(address: &str) -> Result<(), String> {
    let mut command = if cfg!(windows) {
        let mut command = Command::new(windows_program(r"System32\rundll32.exe"));
        command.args(["url.dll,FileProtocolHandler", address]);
        command
    } else {
        let mut command = Command::new(if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        });
        command.arg(address);
        command
    };
    run(&mut command)
}

/// By its whole path: a bare name would first be looked for beside this application.
fn windows_program(path: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join(path)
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
        Command::new(windows_program("explorer.exe"))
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
    let mut command = Command::new(windows_program("explorer.exe"));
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
