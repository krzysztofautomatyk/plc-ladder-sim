//! Files that must survive a crash: every save leaves either the old or the new content
//! on the disk, and the content before it in a backup.

use crate::stamp::Stamp;
use parking_lot::Mutex;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime};

/// The user's saved project, restored when the app opens again.
const PROJECT_FILE: &str = "project.json";
/// All projects of the workspace (catalog, favorites, last project, UI prefs).
const WORKSPACE_FILE: &str = "workspace.json";
/// What is typed in S7 blocks and not applied yet, for the time after a crash.
const DRAFTS_FILE: &str = "block-drafts.json";
/// The workspace as it was when the application was started, for the last starts.
const BACKUPS: &str = "backups";
const KEPT_BACKUPS: usize = 10;
const MAX_BYTES: usize = 256 * 1024 * 1024;

/// Files whose backup was read, until the window tells the user.
static RECOVERED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub fn take_recovered() -> Vec<String> {
    std::mem::take(&mut *RECOVERED.lock()).into_iter().collect()
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(ending);
    PathBuf::from(name)
}

fn at(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// A rename is on the disk only when its folder is. Not every system can do it.
fn sync_folder(path: &Path) {
    #[cfg(unix)]
    if let Some(folder) = path.parent().and_then(|f| std::fs::File::open(f).ok()) {
        let _ = folder.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// The lock of one file. Saves of different files do not wait for each other.
fn turn_of(path: &Path) -> Arc<Mutex<()>> {
    static TURNS: Mutex<BTreeMap<PathBuf, Weak<Mutex<()>>>> = Mutex::new(BTreeMap::new());
    let mut turns = TURNS.lock();
    turns.retain(|_, turn| turn.strong_count() > 0);
    if let Some(turn) = turns.get(path).and_then(Weak::upgrade) {
        return turn;
    }
    let turn = Arc::default();
    turns.insert(path.to_path_buf(), Arc::downgrade(&turn));
    turn
}

/// Whether another program holds the file only for a moment: a virus scanner, a search index or
/// a cloud folder opens every new file on Windows.
fn is_held(e: &std::io::Error) -> bool {
    // ERROR_ACCESS_DENIED, _SHARING_VIOLATION, _LOCK_VIOLATION, _USER_MAPPED_FILE, and
    // _DIR_NOT_EMPTY: a file that was removed stays in its folder until it is let go.
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 145 | 1224))
}

/// Does something with a file and waits for up to half a second for whoever holds it.
fn patiently(work: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut tries = 10;
    loop {
        match work() {
            Err(e) if tries > 0 && is_held(&e) => {
                tries -= 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

pub(crate) fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    patiently(|| std::fs::rename(from, to))
}

/// Removes a folder with everything in it.
pub(crate) fn remove_folder(folder: &Path) -> std::io::Result<()> {
    patiently(|| match std::fs::remove_dir_all(folder) {
        // Gone in an earlier try.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    })
}

/// Where `replace` keeps the previous file.
pub fn backup_of(path: &Path) -> PathBuf {
    with_ending(path, ".bak")
}

/// Puts `content` at `path` in one step. With `backup` the previous file becomes
/// `<path>.bak`; a damaged one never replaces a good backup.
pub fn replace(path: &Path, content: &[u8], backup: bool) -> Result<(), String> {
    // Two at once would write the same temporary file.
    let turn = turn_of(path);
    let _turn = turn.lock();
    if std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().readonly()) {
        return Err(at(path)(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "the file is read-only",
        )));
    }
    // With the number of the process, so that a file of the user is not taken for it.
    let tmp = with_ending(path, &format!(".{}.tmp", std::process::id()));
    let write = |to: &Path, content: &[u8]| -> std::io::Result<()> {
        let mut file = std::fs::File::create(to)?;
        file.write_all(content)?;
        file.sync_all()
    };
    let undo = |e: String| {
        let _ = std::fs::remove_file(&tmp);
        e
    };
    write(&tmp, content).map_err(at(&tmp)).map_err(undo)?;
    if let Some(before) = backup.then(|| read_valid_json(path)).flatten() {
        let bak = with_ending(path, ".bak");
        let bak_tmp = with_ending(path, &format!(".{}.bak.tmp", std::process::id()));
        let keep = write(&bak_tmp, before.as_bytes()).and_then(|()| rename(&bak_tmp, &bak));
        if let Err(e) = keep {
            let _ = std::fs::remove_file(&bak_tmp);
            return Err(undo(at(&bak)(e)));
        }
    }
    rename(&tmp, path).map_err(at(path)).map_err(undo)?;
    sync_folder(path);
    Ok(())
}

/// Saves a JSON document in a folder of the application, with a backup.
pub fn save_atomic(folder: &Path, name: &str, content: &str) -> Result<String, String> {
    if content.len() > MAX_BYTES {
        return Err("the project file is too large".into());
    }
    std::fs::create_dir_all(folder).map_err(at(folder))?;
    let path = folder.join(name);
    replace(&path, content.as_bytes(), true)?;
    Ok(path.display().to_string())
}

fn read_valid_json(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    if meta.len() > MAX_BYTES as u64 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<serde::de::IgnoredAny>(&text).ok()?;
    Some(text)
}

/// Reads a saved JSON document and falls back to its backup when the main file
/// is missing or damaged — crash recovery after an interrupted write.
pub fn load_with_recovery(folder: &Path, name: &str) -> Result<Option<String>, String> {
    let path = folder.join(name);
    let backup = with_ending(&path, ".bak");
    if let Some(text) = read_valid_json(&path) {
        return Ok(Some(text));
    }
    if let Some(text) = read_valid_json(&backup) {
        tracing::warn!(file = %path.display(), "damaged or missing, its backup is used");
        RECOVERED.lock().insert(name.to_string());
        return Ok(Some(text));
    }
    let damaged = [path, backup].into_iter().find(|p| p.is_file());
    match damaged {
        Some(damaged) => Err(format!("{}: not valid project JSON", damaged.display())),
        None => Ok(None),
    }
}

/// Sets the workspace of the last start aside before this start writes over it,
/// whatever is in it: also one that the window could not read.
fn keep_copy(folder: &Path) -> std::io::Result<()> {
    let path = folder.join(WORKSPACE_FILE);
    if !path.is_file() {
        return Ok(());
    }
    let backups = folder.join(BACKUPS);
    std::fs::create_dir_all(&backups)?;
    let name = format!("workspace-{}.json", Stamp::now().utc("%Y%m%d-%H%M%S%3f"));
    std::fs::copy(&path, backups.join(name))?;
    let mut all: Vec<PathBuf> = std::fs::read_dir(&backups)?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    // The names hold the time, so their order is the order of the copies.
    all.sort();
    let old = all.len().saturating_sub(KEPT_BACKUPS);
    for path in all.into_iter().take(old) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn keep_old_workspace(folder: &Path) {
    static DONE: AtomicBool = AtomicBool::new(false);
    if !DONE.swap(true, Ordering::SeqCst) {
        if let Err(e) = keep_copy(folder) {
            tracing::warn!(error = %e, "the workspace of the last start was not copied");
        }
    }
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
    keep_old_workspace(&folder);
    save_atomic(&folder, WORKSPACE_FILE, content)
}

/// Reads the workspace, falling back to its backup after damage.
pub fn load_workspace<R: Runtime>(app: &AppHandle<R>) -> Result<Option<String>, String> {
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    load_with_recovery(&folder, WORKSPACE_FILE)
}

/// Keeps the drafts of S7 blocks. There is no backup: an older draft must not come back
/// after its block was applied or thrown away.
fn save_drafts_in(folder: &Path, content: &str) -> Result<(), String> {
    if content.len() > MAX_BYTES {
        return Err("the drafts are too large".into());
    }
    std::fs::create_dir_all(folder).map_err(at(folder))?;
    replace(&folder.join(DRAFTS_FILE), content.as_bytes(), false)
}

fn load_drafts_in(folder: &Path) -> Result<Option<String>, String> {
    let path = folder.join(DRAFTS_FILE);
    match read_valid_json(&path) {
        Some(text) => Ok(Some(text)),
        None if path.is_file() => Err(format!("{}: not valid JSON", path.display())),
        None => Ok(None),
    }
}

pub fn save_drafts<R: Runtime>(app: &AppHandle<R>, content: &str) -> Result<(), String> {
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    save_drafts_in(&folder, content)
}

pub fn load_drafts<R: Runtime>(app: &AppHandle<R>) -> Result<Option<String>, String> {
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    load_drafts_in(&folder)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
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
    fn drafts_come_back_and_an_older_one_does_not() {
        let folder = Folder::new();
        let dir = folder.0.join("app-data");
        assert_eq!(load_drafts_in(&dir).unwrap(), None);
        save_drafts_in(&dir, "{\"drafts\":[1]}").unwrap();
        save_drafts_in(&dir, "{\"drafts\":[]}").unwrap();
        assert_eq!(
            load_drafts_in(&dir).unwrap().as_deref(),
            Some("{\"drafts\":[]}")
        );
        assert!(!dir.join("block-drafts.json.bak").exists());
        std::fs::write(dir.join(DRAFTS_FILE), "{broken").unwrap();
        assert!(load_drafts_in(&dir).is_err());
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
    fn a_save_beside_the_file_leaves_only_the_file_and_its_backup() {
        let folder = Folder::new();
        let path = folder.0.join("Moj.plcproj");
        replace(&path, b"{\"n\":1}", true).unwrap();
        assert_eq!(folder.files(), ["Moj.plcproj"]);
        replace(&path, b"{\"n\":2}", true).unwrap();
        assert_eq!(folder.files(), ["Moj.plcproj", "Moj.plcproj.bak"]);
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"n\":2}");
        assert_eq!(
            std::fs::read(folder.0.join("Moj.plcproj.bak")).unwrap(),
            b"{\"n\":1}"
        );
        // Where nothing can be written, the old file stays and nothing else is left.
        let taken = folder.0.join("folder.plcproj");
        std::fs::create_dir(&taken).unwrap();
        assert!(replace(&taken, b"{}", true).is_err());
        assert_eq!(
            folder.files(),
            ["Moj.plcproj", "Moj.plcproj.bak", "folder.plcproj"]
        );
    }

    #[test]
    fn a_read_only_file_is_left_alone_and_told() {
        let folder = Folder::new();
        let path = folder.0.join("a.json");
        replace(&path, b"1", true).unwrap();
        let writable = std::fs::metadata(&path).unwrap().permissions();
        let mut locked = writable.clone();
        locked.set_readonly(true);
        std::fs::set_permissions(&path, locked).unwrap();
        let said = replace(&path, b"2", true).unwrap_err();
        std::fs::set_permissions(&path, writable).unwrap();
        assert!(said.contains("read-only"), "{said}");
        assert_eq!(folder.files(), ["a.json"]);
        assert_eq!(std::fs::read(&path).unwrap(), b"1");
    }

    #[cfg(windows)]
    #[test]
    fn a_save_waits_for_a_program_that_holds_the_file_for_a_moment() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let folder = Folder::new();
        let path = folder.0.join("a.json");
        replace(&path, b"1", true).unwrap();
        // As a virus scanner does it: others may read, but not replace.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .unwrap();
        assert!(std::fs::rename(&path, folder.0.join("b.json")).is_err());
        let scanner = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            drop(held);
        });
        replace(&path, b"2", true).unwrap();
        scanner.join().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"2");
        assert_eq!(folder.files(), ["a.json", "a.json.bak"]);
    }

    #[test]
    fn every_start_keeps_the_workspace_that_it_found() {
        let folder = Folder::new();
        keep_copy(&folder.0).unwrap();
        assert!(folder.files().is_empty());
        for n in 0..KEPT_BACKUPS + 3 {
            // Also what the window cannot read.
            std::fs::write(folder.0.join(WORKSPACE_FILE), format!("not json {n}")).unwrap();
            keep_copy(&folder.0).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let mut kept: Vec<String> = std::fs::read_dir(folder.0.join(BACKUPS))
            .unwrap()
            .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
            .collect();
        kept.sort();
        assert_eq!(kept.len(), KEPT_BACKUPS);
        assert!(!kept.contains(&"not json 0".to_string()));
        assert!(kept.contains(&format!("not json {}", KEPT_BACKUPS + 2)));
    }
}
