//! What is left on the disk when something goes wrong: the log of the last days, a record of
//! every crash, and one file with both for whoever helps the user. Nothing leaves the computer
//! on its own.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crate::logbuf::{self, LogEntry};
use once_cell::sync::OnceCell;
use parking_lot::Mutex;
use serde::Serialize;
use std::fs::File;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const LOG: &str = "simulator.log";
/// One file of the log, and how many older ones stay: at most 30 MB in all.
const LOG_BYTES: u64 = 5 * 1024 * 1024;
const OLD_LOGS: usize = 5;
const CRASHES: usize = 10;
/// A crash that the user has not been told about has this at the start of its name.
const NEW: &str = "new-";
const CRASH: &str = "crash-";

static FOLDER: OnceCell<PathBuf> = OnceCell::new();
static LINES: OnceCell<NonBlocking> = OnceCell::new();
static WRITER: Mutex<Option<WorkerGuard>> = Mutex::new(None);

/// A log file that starts anew when it is full, so that a noisy night cannot fill the disk.
struct Rolling {
    folder: PathBuf,
    file: File,
    written: u64,
    limit: u64,
}

impl Rolling {
    fn open(folder: &Path, limit: u64) -> io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let file = File::options()
            .create(true)
            .append(true)
            .open(folder.join(LOG))?;
        Ok(Self {
            folder: folder.to_path_buf(),
            written: file.metadata()?.len(),
            file,
            limit,
        })
    }

    fn turn(&mut self) -> io::Result<()> {
        let old = |n: usize| self.folder.join(format!("{LOG}.{n}"));
        for n in (1..OLD_LOGS).rev() {
            if old(n).is_file() {
                std::fs::rename(old(n), old(n + 1))?;
            }
        }
        std::fs::rename(self.folder.join(LOG), old(1))?;
        *self = Self::open(&self.folder, self.limit)?;
        Ok(())
    }
}

impl Write for Rolling {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        if self.written >= self.limit {
            // A file that cannot be renamed goes on growing for one more round.
            if self.turn().is_err() {
                self.written = 0;
            }
        }
        self.file.write_all(line)?;
        self.written = self.written.saturating_add(line.len() as u64);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn line(entry: &LogEntry) -> String {
    // One event is one line, whatever the text holds.
    let text = format!("{} {}", entry.message, entry.fields).replace(['\n', '\r'], " ");
    let level = entry.level.to_uppercase();
    format!("{} {level:5} {} {}\n", entry.ts, entry.target, text.trim())
}

/// Keeps one line of the log. Does not wait for the disk: the scan writes to the log too.
pub fn keep(entry: &LogEntry) {
    if let Some(lines) = LINES.get() {
        let _ = lines.clone().write_all(line(entry).as_bytes());
    }
}

/// Starts to write the log and the crashes into the folder. What was logged before is added.
pub fn open(folder: &Path) -> io::Result<()> {
    let (lines, guard) = tracing_appender::non_blocking(Rolling::open(folder, LOG_BYTES)?);
    let _ = FOLDER.set(folder.to_path_buf());
    let earlier = logbuf::snapshot(usize::MAX, "info");
    if LINES.set(lines).is_ok() {
        *WRITER.lock() = Some(guard);
        earlier.iter().for_each(keep);
    }
    Ok(())
}

/// Writes what still waits. Call once, at the end.
pub fn close() {
    drop(WRITER.lock().take());
}

/// Release builds end at a panic, so its record is written by the hook, before the end.
pub fn catch_crashes() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |crash| {
        if let Some(folder) = FOLDER.get() {
            let trace = std::backtrace::Backtrace::force_capture();
            let thread = std::thread::current();
            let name = thread.name().unwrap_or("?");
            let what = format!("thread {name}: {crash}\n\n{trace}");
            let _ = write_crash(folder, &what, &logbuf::last_without_waiting(200));
        }
        usual(crash);
    }));
}

fn write_crash(folder: &Path, what: &str, log: &[LogEntry]) -> io::Result<PathBuf> {
    let now = chrono::Local::now();
    let path = folder.join(format!(
        "{NEW}{CRASH}{}.txt",
        now.format("%Y%m%d-%H%M%S%3f")
    ));
    let mut text = format!(
        "PLC Ladder Simulator Pro {} · {} {}\n{}\n\n{what}\n\nLast lines of the log:\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        now.format("%Y-%m-%d %H:%M:%S")
    );
    log.iter().for_each(|entry| text.push_str(&line(entry)));
    let mut file = File::create(&path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    Ok(path)
}

fn names(folder: &Path, starts: &[&str]) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| starts.iter().any(|start| name.starts_with(start)))
        .collect();
    names.sort();
    names
}

/// The newest crash that the user has not been told about. The next call gives none.
fn news_of_crash(folder: &Path) -> Option<PathBuf> {
    let mut newest = None;
    for name in names(folder, &[NEW]) {
        let told = folder.join(name.trim_start_matches(NEW));
        if std::fs::rename(folder.join(&name), &told).is_ok() {
            newest = Some(told);
        }
    }
    let all = names(folder, &[CRASH]);
    for name in all.iter().take(all.len().saturating_sub(CRASHES)) {
        let _ = std::fs::remove_file(folder.join(name));
    }
    newest
}

/// What the user should hear about at the start.
#[derive(Debug, Serialize)]
pub struct StartNotices {
    /// Files that were damaged, so their copies from before the last saving were read.
    pub recovered: Vec<String>,
    /// The record of a crash of the last run.
    pub crash: Option<PathBuf>,
}

pub fn start_notices() -> StartNotices {
    StartNotices {
        recovered: crate::storage::take_recovered(),
        crash: FOLDER.get().and_then(|folder| news_of_crash(folder)),
    }
}

/// Puts `to` in the place of every `from`, in small and capital letters alike. With `whole` only
/// where no letter or digit goes on, so that a short name is not cut out of other words.
fn masked(text: &str, from: &str, to: &str, whole: bool) -> String {
    // This keeps the length of every letter, so places in one text are places in the other.
    let (low, wanted) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut done = String::with_capacity(text.len());
    let mut rest = 0;
    for (at, found) in low.match_indices(&wanted) {
        let end = at.saturating_add(found.len());
        let before = text.get(..at).and_then(|t| t.chars().next_back());
        let after = text.get(end..).and_then(|t| t.chars().next());
        if whole && (letter(before) || letter(after)) {
            continue;
        }
        done.push_str(text.get(rest..at).unwrap_or_default());
        done.push_str(to);
        rest = end;
    }
    done.push_str(text.get(rest..).unwrap_or_default());
    done
}

/// The name of the user is a part of most paths, and nobody needs it to help. `names` are other
/// words that say who or where it is.
fn without_home(text: &str, home: Option<&Path>, names: &[(String, &str)]) -> String {
    let home = home.map(|h| h.display().to_string());
    let mut text = text.to_string();
    if let Some(home) = home.filter(|h| h.len() > 1) {
        // As a path, in quotes with every backslash doubled, and in an address (`file:///C:/...`).
        for form in [
            home.replace('\\', "\\\\"),
            home.clone(),
            home.replace('\\', "/"),
        ] {
            text = masked(&text, &form, "~", false);
        }
        // The short form of Windows: `C:\Users\KRZYSZ~1`.
        let folder = home.rsplit(['/', '\\']).next().unwrap_or_default();
        let short: String = folder
            .chars()
            .filter(|c| !" .".contains(*c))
            .take(6)
            .collect();
        if cfg!(windows) && short.chars().count() == 6 {
            for number in 1..=9 {
                text = masked(&text, &format!("{short}~{number}"), "<user>", true);
            }
        }
        text = named(&text, folder, "<user>");
    }
    for (name, to) in names {
        text = named(&text, name, to);
    }
    text
}

/// A name of one or two letters stands in too many words.
fn named(text: &str, name: &str, to: &str) -> String {
    match name.chars().count() > 2 {
        true => masked(text, name, to, true),
        false => text.to_string(),
    }
}

/// How this computer and its user are called.
fn names_here() -> Vec<(String, &'static str)> {
    let all = [
        ("USERNAME", "<user>"),
        ("USER", "<user>"),
        ("COMPUTERNAME", "<computer>"),
        ("HOSTNAME", "<computer>"),
    ];
    all.iter()
        .filter_map(|(key, to)| Some((std::env::var(key).ok()?, *to)))
        .collect()
}

/// One ZIP file with the facts about this installation, the log and the crashes. Programs,
/// tags and the audit trail are not in it.
pub fn package(facts: &str, home: Option<&Path>) -> Result<Vec<u8>, String> {
    packed(FOLDER.get().map(PathBuf::as_path), facts, home)
}

fn packed(folder: Option<&Path>, facts: &str, home: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let hidden = names_here();
    let mut add = |name: &str, text: &str| -> Result<(), String> {
        zip.start_file(name, SimpleFileOptions::default())
            .map_err(|e| e.to_string())?;
        zip.write_all(without_home(text, home, &hidden).as_bytes())
            .map_err(|e| e.to_string())
    };
    add("information.json", facts)?;
    // From memory as well: the file may be missing when its folder cannot be written.
    let recent: String = logbuf::snapshot(usize::MAX, "trace")
        .iter()
        .map(line)
        .collect();
    add("log-of-this-run.txt", &recent)?;
    if let Some(folder) = folder {
        for name in names(folder, &[LOG, NEW, CRASH]) {
            // Read as it is: a line cut by a crash must not hide the rest.
            let bytes = std::fs::read(folder.join(&name)).unwrap_or_default();
            add(&name, &String::from_utf8_lossy(&bytes))?;
        }
    }
    let done = zip.finish().map_err(|e| e.to_string())?;
    Ok(done.into_inner())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::io::Read;

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("plc-log-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn entry(message: &str) -> LogEntry {
        LogEntry {
            seq: 1,
            ts: "2026-01-01 00:00:00.000".into(),
            level: "warn".into(),
            target: "test".into(),
            message: message.into(),
            fields: "code=5".into(),
        }
    }

    #[test]
    fn who_and_where_is_taken_out_of_all_forms_of_a_path() {
        let home = Path::new(r"C:\Users\Kowalska");
        let names = [
            ("kow".to_string(), "<user>"),
            ("PC-7".to_string(), "<computer>"),
        ];
        let clean = |text: &str| without_home(text, Some(home), &names);
        assert_eq!(clean(r"c:\users\KOWALSKA\a.log"), r"~\a.log");
        assert_eq!(clean(r#""C:\\Users\\Kowalska\\a""#), r#""~\\a""#);
        assert_eq!(clean("file:///c:/Users/kowalska/a"), "file:///~/a");
        assert_eq!(clean(r"\\pc-7\x of kowalska"), r"\\<computer>\x of <user>");
        // No part of another word, and other letters stay as they are.
        assert_eq!(clean("kowal żółw Ż KOW"), "kowal żółw Ż <user>");
        #[cfg(windows)]
        assert_eq!(clean(r"C:\Users\KOWALS~1\a"), r"C:\Users\<user>\a");
    }

    #[test]
    fn a_full_log_starts_anew_and_only_a_few_old_ones_stay() {
        let folder = Folder::new();
        let mut log = Rolling::open(&folder.0, 100).unwrap();
        for n in 0..200 {
            log.write_all(format!("line number {n:03}\n").as_bytes())
                .unwrap();
        }
        let files = names(&folder.0, &[LOG]);
        assert_eq!(files.len(), OLD_LOGS + 1);
        for name in &files {
            assert!(std::fs::metadata(folder.0.join(name)).unwrap().len() < 200);
        }
        let last = std::fs::read_to_string(folder.0.join(LOG)).unwrap();
        assert!(last.ends_with("line number 199\n"));
        // The next start goes on in the same file.
        drop(log);
        let mut log = Rolling::open(&folder.0, 1000).unwrap();
        log.write_all(b"next run\n").unwrap();
        let text = std::fs::read_to_string(folder.0.join(LOG)).unwrap();
        assert_eq!(text, format!("{last}next run\n"));
    }

    #[test]
    fn one_event_is_one_line() {
        let text = line(&entry("first\nsecond"));
        assert_eq!(
            text,
            "2026-01-01 00:00:00.000 WARN  test first second code=5\n"
        );
    }

    #[test]
    fn a_crash_is_told_once_and_old_ones_go() {
        let folder = Folder::new();
        for n in 0..CRASHES + 3 {
            std::fs::write(folder.0.join(format!("{CRASH}2020010{n:02}.txt")), "old").unwrap();
        }
        assert_eq!(news_of_crash(&folder.0), None);
        let path = write_crash(&folder.0, "thread scan: boom", &[entry("before")]).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("thread scan: boom") && text.contains("WARN  test before code=5"));
        let told = news_of_crash(&folder.0).unwrap();
        assert!(told.is_file());
        assert_eq!(news_of_crash(&folder.0), None);
        assert_eq!(names(&folder.0, &[CRASH]).len(), CRASHES);
    }

    /// Run by the test below in a process of its own, because the hook is there for good.
    #[test]
    #[ignore = "crashes on purpose"]
    fn crash_on_purpose() {
        let Some(folder) = std::env::var_os("PLC_CRASH_FOLDER") else {
            return;
        };
        open(Path::new(&folder)).unwrap();
        catch_crashes();
        let scan = std::thread::Builder::new().name("scan".into());
        let _ = scan.spawn(|| panic!("on purpose")).unwrap().join();
        close();
    }

    #[test]
    fn a_real_panic_leaves_its_description() {
        let folder = Folder::new();
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "support::tests::crash_on_purpose"])
            .env("PLC_CRASH_FOLDER", &folder.0)
            .output()
            .unwrap();
        assert!(run.status.success());
        let told = news_of_crash(&folder.0).unwrap();
        let text = std::fs::read_to_string(told).unwrap();
        assert!(
            text.contains("thread scan:") && text.contains("on purpose"),
            "{text}"
        );
    }

    #[test]
    fn the_package_holds_the_log_and_not_the_name_of_the_user() {
        let folder = Folder::new();
        std::fs::write(folder.0.join(LOG), "read /Users/jan/plik\n").unwrap();
        std::fs::write(folder.0.join("private.plcproj"), "{}").unwrap();
        let home = Path::new("/Users/jan");
        let data = packed(Some(&folder.0), "{\"folder\":\"/Users/jan/x\"}", Some(home)).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
        let mut all: Vec<String> = (0..zip.len())
            .map(|n| zip.by_index(n).unwrap().name().unwrap().to_string())
            .collect();
        all.sort();
        assert_eq!(all, ["information.json", "log-of-this-run.txt", LOG]);
        for name in all {
            let mut text = String::new();
            zip.by_name(&name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            assert!(!text.contains("jan"), "{name}: {text}");
        }
        let windows = without_home(
            r#"C:\Users\jan\a "C:\\Users\\jan\\b""#,
            Some(Path::new(r"C:\Users\jan")),
            &[],
        );
        assert_eq!(windows, r#"~\a "~\\b""#);
    }
}
