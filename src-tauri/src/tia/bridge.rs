//! Runs the program of `tia-bridge/`, the worker that talks to TIA Portal.
//!
//! The source is a part of the application. It is compiled here, with the compiler
//! of Windows and against the Openness of the installed TIA Portal, because the
//! libraries of Siemens may not be passed on. The worker takes one request on its
//! standard input, answers on its output and ends; it opens no port.

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// One C# file for the compiler, cut into parts in the repository. Joined, they have to stay
/// the same bytes: the worker is rebuilt, and TIA Portal asks again, when they change.
const SOURCE: &str = concat!(
    include_str!("../../tia-bridge/10-program.cs"),
    include_str!("../../tia-bridge/20-sessions.cs"),
    include_str!("../../tia-bridge/30-inventory.cs"),
    include_str!("../../tia-bridge/40-whole-project.cs"),
    include_str!("../../tia-bridge/50-devices.cs"),
    include_str!("../../tia-bridge/60-tools.cs"),
    include_str!("../../tia-bridge/70-online.cs"),
    include_str!("../../tia-bridge/80-import.cs"),
    include_str!("../../tia-bridge/90-new-project.cs"),
);
/// Longer than any project should need; TIA Portal may also wait for the user.
const LIMIT: Duration = Duration::from_secs(15 * 60);

/// Those that the worker is made for. V21 has other libraries, and it has not been tried with them.
const KNOWN_VERSIONS: std::ops::RangeInclusive<u32> = 17..=20;

/// Versions of TIA Portal in the answer of `reg query /s` that the worker is not made for.
fn read_unknown(text: &str) -> Vec<u32> {
    let below = |line: &str| -> Option<u32> {
        let (_, rest) = line.trim().split_once(r"\Automation\Openness\")?;
        rest.split(['\\', '.']).next()?.parse().ok()
    };
    let keys = text.lines().filter(|l| l.starts_with("HKEY_"));
    let mut found: Vec<u32> = keys.filter_map(below).collect();
    found.retain(|v| !KNOWN_VERSIONS.contains(v));
    found.sort_unstable();
    found.dedup();
    found
}

/// A failure with a code that the window explains, for example `AUTH_DENIED`.
#[derive(Debug, Clone, Serialize)]
pub struct TiaError {
    pub code: String,
    pub message: String,
}

impl TiaError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// One installed TIA Portal with the newest Openness that it offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installation {
    /// 19 for V19.
    pub version: u32,
    #[serde(skip)]
    pub library: PathBuf,
}

impl Installation {
    /// The folder of TIA Portal, above `PublicAPI`.
    pub fn portal(&self) -> Option<PathBuf> {
        let mut above = self.library.ancestors();
        let api = above.find(|p| p.file_name().is_some_and(|n| n == "PublicAPI"))?;
        api.parent().map(Path::to_path_buf)
    }
}

/// Reads the answer of `reg query /s`: the keys `...\Openness\19.0\PublicAPI\19.0.0.0`
/// with the path of the library.
fn read_registry(text: &str) -> Vec<Installation> {
    let mut found: Vec<(u32, u32, PathBuf)> = Vec::new();
    let mut key = None;
    for line in text.lines() {
        if line.starts_with("HKEY_") {
            let mut parts = line.trim().rsplit('\\');
            let major =
                |part: Option<&str>| -> Option<u32> { part?.split('.').next()?.parse().ok() };
            let api = major(parts.next());
            let public = parts.next() == Some("PublicAPI");
            let portal = major(parts.next());
            key = api.zip(portal).filter(|_| public);
            continue;
        }
        let mut words = line.trim().splitn(3, "    ");
        let value = (words.next(), words.next(), words.next());
        if let ((Some("Siemens.Engineering"), Some("REG_SZ"), Some(path)), Some((api, portal))) =
            (value, key)
        {
            found.push((portal, api, PathBuf::from(path.trim())));
        }
    }
    found.sort_by(|a, b| b.cmp(a));
    found.dedup_by_key(|f| f.0);
    found
        .into_iter()
        .filter(|(portal, ..)| KNOWN_VERSIONS.contains(portal))
        .map(|(version, _, library)| Installation { version, library })
        .collect()
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::windows::program as system;
    use parking_lot::Mutex;
    use std::collections::BTreeMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;

    /// How often a call looks whether it should stop.
    const LOOK: Duration = Duration::from_millis(500);
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn registry() -> String {
        let output = Command::new(system(r"System32\reg.exe"))
            .args(["query", r"HKLM\SOFTWARE\Siemens\Automation\Openness", "/s"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let text = output.map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        text.unwrap_or_default()
    }

    /// Installed versions that this application does not know.
    pub fn unknown_versions() -> Vec<u32> {
        read_unknown(&registry())
    }

    pub fn installations() -> Vec<Installation> {
        let mut found = read_registry(&registry());
        found.retain(|i| i.library.is_file());
        found
    }

    /// Digests of the workers that this process has used. A file that is another one later was
    /// changed by somebody else.
    static KNOWN: Mutex<BTreeMap<PathBuf, [u8; 32]>> = Mutex::new(BTreeMap::new());

    fn digest(program: &Path) -> std::io::Result<[u8; 32]> {
        Ok(Sha256::digest(std::fs::read(program)?).into())
    }

    /// Whether the folder holds only what `build` puts there. .NET would load a library or read
    /// settings (`TiaBridge.exe.config`) that lie beside the program.
    pub(super) fn only_ours(folder: &Path) -> std::io::Result<bool> {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let build = name.starts_with("build-") && name.ends_with(".exe");
            let ours = build || matches!(name.as_str(), "TiaBridge.exe" | "TiaBridge.cs");
            if !ours || !entry.file_type()?.is_file() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The worker for this installation, compiled if it is not there yet or not the one that
    /// was made here.
    fn worker(tia: &Installation, folder: &Path) -> Result<PathBuf, TiaError> {
        let failed = |e: std::io::Error| TiaError::new("BRIDGE_BUILD_FAILED", e.to_string());
        let mut hash = Sha256::new();
        hash.update(SOURCE);
        hash.update(tia.library.as_os_str().as_encoded_bytes());
        let hash = hex::encode(hash.finalize());
        let name = format!("v{}-{}", tia.version, hash.get(..16).unwrap_or_default());
        let folder = folder.join(name);
        let program = folder.join("TiaBridge.exe");
        // Held while it compiles: two at once would write the same file.
        let mut known = KNOWN.lock();
        if program.is_file() {
            let now = digest(&program).map_err(failed)?;
            let same = known.get(&program).is_none_or(|before| *before == now);
            if same && only_ours(&folder).map_err(failed)? {
                known.insert(program.clone(), now);
                return Ok(program);
            }
            tracing::warn!(folder = %folder.display(), "the worker for TIA Portal was changed, it is made again");
        }
        if folder.exists() {
            crate::storage::remove_folder(&folder).map_err(failed)?;
        }
        build(tia, &folder, &program)?;
        known.insert(program.clone(), digest(&program).map_err(failed)?);
        Ok(program)
    }

    fn build(tia: &Installation, folder: &Path, program: &Path) -> Result<(), TiaError> {
        let failed = |e: std::io::Error| TiaError::new("BRIDGE_BUILD_FAILED", e.to_string());
        std::fs::create_dir_all(folder).map_err(failed)?;
        let source = folder.join("TiaBridge.cs");
        std::fs::write(&source, SOURCE).map_err(failed)?;
        // Under another name first: a file that is cut off must not pass for a worker.
        let fresh = folder.join(format!("build-{}.exe", std::process::id()));
        let option = |name: &str, path: &Path| {
            let mut text = std::ffi::OsString::from(name);
            text.push(path);
            text
        };
        // The panels have a library of their own, which is not there without WinCC.
        let panels = tia.library.with_file_name("Siemens.Engineering.Hmi.dll");
        let panels = panels.is_file().then(|| {
            [
                std::ffi::OsString::from("/define:HMI"),
                option("/reference:", &panels),
            ]
        });
        let output = Command::new(system(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe"))
            // Without `/utf8output` the messages come in the code page of the console.
            .args(["/nologo", "/utf8output", "/platform:x64", "/target:exe"])
            .arg("/optimize+")
            .arg(option("/out:", &fresh))
            .arg(option("/reference:", &tia.library))
            // What came with a later version is left out for the ones before.
            .args((18..=tia.version).map(|v| format!("/define:V{v}")))
            .args(panels.into_iter().flatten())
            .arg("/reference:System.Web.Extensions.dll")
            .arg(&source)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(failed)?;
        if !output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            return Err(TiaError::new("BRIDGE_BUILD_FAILED", text));
        }
        crate::storage::rename(&fresh, program).map_err(failed)
    }

    /// Ends a TIA Portal without a window that the worker had started for itself. The name is
    /// asked for as well: its number may belong to another program by now.
    fn end_portal(process: u32) {
        let ended = Command::new(system(r"System32\taskkill.exe"))
            .args(["/F", "/FI", &format!("PID eq {process}")])
            .args(["/FI", "IMAGENAME eq Siemens.Automation.Portal.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Err(e) = ended {
            tracing::warn!(error = %e, process, "TIA Portal was left running");
        }
    }

    pub fn call(
        tia: &Installation,
        folder: &Path,
        request: &Value,
        stage: &dyn Fn(&str),
    ) -> Result<Value, TiaError> {
        let program = worker(tia, folder)?;
        let lost = |e: std::io::Error| TiaError::new("BRIDGE_FAILED", e.to_string());
        let mut child = Command::new(program)
            .arg(tia.library.parent().unwrap_or(Path::new("")))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(lost)?;
        if let Some(mut stdin) = child.stdin.take() {
            // A worker that has ended already may have said why, so its answer is read anyway.
            if let Err(e) = stdin.write_all(request.to_string().as_bytes()) {
                tracing::warn!(error = %e, "the worker for TIA Portal took no request");
            }
        }
        // .NET writes there why it could not start the worker.
        let (complain, complaint) = mpsc::channel();
        if let Some(stderr) = child.stderr.take() {
            std::thread::spawn(move || {
                let mut text = Vec::new();
                let _ = stderr.take(16 * 1024).read_to_end(&mut text);
                let _ = complain.send(String::from_utf8_lossy(&text).trim().to_string());
            });
        }
        let (send, lines) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            std::thread::spawn(move || {
                // An answer has a limit, whatever a project holds.
                for line in BufReader::new(stdout.take(256 * 1024 * 1024)).lines() {
                    if line.map(|line| send.send(line)).is_err() {
                        return;
                    }
                }
            });
        }
        let stop = STOP.with_borrow(Clone::clone);
        let mut last = String::new();
        let mut portal = None;
        // Counted from the last sign of life: a large project takes long.
        let mut since = Instant::now();
        loop {
            match lines.recv_timeout(LOOK) {
                Ok(line) => {
                    since = Instant::now();
                    match line.strip_prefix('#') {
                        Some(text) => match text.strip_prefix("pid ") {
                            Some(process) => portal = process.trim().parse().ok(),
                            None => stage(text),
                        },
                        None if !line.trim().is_empty() => last = line,
                        None => {}
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let stopped = stop.as_ref().is_some_and(|s| s.load(Ordering::SeqCst));
                    if !stopped && since.elapsed() < LIMIT {
                        continue;
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(process) = portal {
                        end_portal(process);
                    }
                    return Err(TiaError::new("RESULT_UNKNOWN", "TIA Portal did not answer"));
                }
            }
        }
        let _ = child.wait();
        let answer: Value = serde_json::from_str(&last).map_err(|_| {
            let why = complaint.recv_timeout(LOOK).unwrap_or_default();
            let message = format!("the worker ended without an answer. {why}");
            TiaError::new("RESULT_UNKNOWN", message.trim())
        })?;
        let text = |key: &str| answer.get(key).and_then(Value::as_str).unwrap_or_default();
        if answer.get("ok") == Some(&Value::Bool(true)) {
            return Ok(answer.get("data").cloned().unwrap_or_default());
        }
        Err(TiaError::new(text("code"), text("error")))
    }
}

#[cfg(windows)]
pub use windows::{call, installations, unknown_versions};

/// Where programs keep what belongs to all users.
pub fn data_of_all() -> Option<PathBuf> {
    #[cfg(windows)]
    let folder = Some(crate::windows::program_data());
    #[cfg(not(windows))]
    let folder = None;
    folder
}

thread_local! {
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Does `work`; the workers that it calls on this thread end when `stop` is set.
pub fn stoppable<T>(stop: Arc<AtomicBool>, work: impl FnOnce() -> T) -> T {
    /// Takes it back also when `work` panics: the thread serves others afterwards.
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            STOP.set(None);
        }
    }
    let _reset = Reset;
    STOP.set(Some(stop));
    work()
}

#[cfg(not(windows))]
pub fn installations() -> Vec<Installation> {
    let _ = (read_registry, SOURCE, LIMIT, Sha256::new, Instant::now);
    let _ = STOP.with_borrow(|s| s.as_ref().map(|s| s.load(Ordering::SeqCst)));
    Vec::new()
}

#[cfg(not(windows))]
pub fn unknown_versions() -> Vec<u32> {
    read_unknown("")
}

#[cfg(not(windows))]
pub fn call(
    _tia: &Installation,
    _folder: &Path,
    _request: &Value,
    _stage: &dyn Fn(&str),
) -> Result<Value, TiaError> {
    let message = "TIA Portal runs on Windows only";
    Err(TiaError::new("BRIDGE_NOT_INSTALLED", message))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_foreign_file_beside_the_worker_is_noticed() {
        let folder = std::env::temp_dir().join(format!("plc-bridge-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        for ours in ["TiaBridge.exe", "TiaBridge.cs", "build-7.exe"] {
            std::fs::write(folder.join(ours), "x").unwrap();
        }
        assert!(windows::only_ours(&folder).unwrap());
        for foreign in ["TiaBridge.exe.config", "Siemens.Engineering.dll"] {
            std::fs::write(folder.join(foreign), "x").unwrap();
            assert!(!windows::only_ours(&folder).unwrap(), "{foreign}");
            std::fs::remove_file(folder.join(foreign)).unwrap();
        }
        std::fs::create_dir(folder.join("TiaBridge.exe.local")).unwrap();
        assert!(!windows::only_ours(&folder).unwrap());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_stop_counts_only_for_its_own_work() {
        let stop = Arc::new(AtomicBool::new(true));
        let seen = || STOP.with_borrow(|s| s.as_ref().is_some_and(|s| s.load(Ordering::SeqCst)));
        assert!(stoppable(stop, seen));
        assert!(!seen());
    }

    #[test]
    fn the_newest_interface_of_each_portal_is_found() {
        let text = r"
HKEY_LOCAL_MACHINE\SOFTWARE\Siemens\Automation\Openness\19.0

HKEY_LOCAL_MACHINE\SOFTWARE\Siemens\Automation\Openness\19.0\PublicAPI\18.0.0.0
    Siemens.Engineering    REG_SZ    C:\P V19\V18\Siemens.Engineering.dll

HKEY_LOCAL_MACHINE\SOFTWARE\Siemens\Automation\Openness\19.0\PublicAPI\19.0.0.0
    PublicKeyToken    REG_SZ    d29ec89bac048f84
    Siemens.Engineering    REG_SZ    C:\P V19\V19\Siemens.Engineering.dll
    Siemens.Engineering.Hmi    REG_SZ    C:\P V19\V19\Siemens.Engineering.Hmi.dll

HKEY_LOCAL_MACHINE\SOFTWARE\Siemens\Automation\Openness\17.0\PublicAPI\17.0.0.0
    Siemens.Engineering    REG_SZ    C:\P V17\V17\Siemens.Engineering.dll
";
        let found = read_registry(text);
        let found: Vec<(u32, &str)> = found
            .iter()
            .filter_map(|i| Some((i.version, i.library.to_str()?)))
            .collect();
        assert_eq!(
            found,
            [
                (19, r"C:\P V19\V19\Siemens.Engineering.dll"),
                (17, r"C:\P V17\V17\Siemens.Engineering.dll"),
            ]
        );
        assert!(read_registry("ERROR: nothing").is_empty());
        assert!(read_unknown(text).is_empty());
        let newer = text.replace(r"Openness\19.0", r"Openness\21.0");
        assert_eq!(read_unknown(&newer), [21]);
    }
}
