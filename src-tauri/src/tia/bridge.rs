//! Runs the program of `tia-bridge/`, the worker that talks to TIA Portal.
//!
//! The source is a part of the application. It is compiled here, with the compiler
//! of Windows and against the Openness of the installed TIA Portal, because the
//! libraries of Siemens may not be passed on. The worker takes one request on its
//! standard input, answers on its output and ends; it opens no port.

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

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
        // V21 has other libraries, and the worker has not been tried with it.
        .filter(|(portal, ..)| (17..=20).contains(portal))
        .map(|(version, _, library)| Installation { version, library })
        .collect()
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// A program of Windows by its full path, never one from the current folder.
    pub fn system(path: &str) -> PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(root).join(path)
    }

    pub fn installations() -> Vec<Installation> {
        let output = Command::new(system(r"System32\reg.exe"))
            .args(["query", r"HKLM\SOFTWARE\Siemens\Automation\Openness", "/s"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let text = output.map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        let mut found = read_registry(&text.unwrap_or_default());
        found.retain(|i| i.library.is_file());
        found
    }

    /// The worker for this installation, compiled if it is not there yet.
    fn worker(tia: &Installation, folder: &Path) -> Result<PathBuf, TiaError> {
        let failed = |e: std::io::Error| TiaError::new("BRIDGE_BUILD_FAILED", e.to_string());
        let mut hash = Sha256::new();
        hash.update(SOURCE);
        hash.update(tia.library.as_os_str().as_encoded_bytes());
        let hash = hex::encode(hash.finalize());
        let name = format!("v{}-{}", tia.version, hash.get(..16).unwrap_or_default());
        let folder = folder.join(name);
        let program = folder.join("TiaBridge.exe");
        if program.is_file() {
            return Ok(program);
        }
        std::fs::create_dir_all(&folder).map_err(failed)?;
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
            .args(["/nologo", "/platform:x64", "/target:exe", "/optimize+"])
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
        std::fs::rename(&fresh, &program).map_err(failed)?;
        Ok(program)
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
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(lost)?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(request.to_string().as_bytes())
                .map_err(lost)?;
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
        let mut last = String::new();
        loop {
            // Counted from the last sign of life: a large project takes long.
            match lines.recv_timeout(LIMIT) {
                Ok(line) => match line.strip_prefix('#') {
                    Some(text) => stage(text),
                    None if !line.trim().is_empty() => last = line,
                    None => {}
                },
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(TiaError::new("RESULT_UNKNOWN", "TIA Portal did not answer"));
                }
            }
        }
        let _ = child.wait();
        let answer: Value = serde_json::from_str(&last)
            .map_err(|_| TiaError::new("RESULT_UNKNOWN", "the worker ended without an answer"))?;
        let text = |key: &str| answer.get(key).and_then(Value::as_str).unwrap_or_default();
        if answer.get("ok") == Some(&Value::Bool(true)) {
            return Ok(answer.get("data").cloned().unwrap_or_default());
        }
        Err(TiaError::new(text("code"), text("error")))
    }
}

#[cfg(windows)]
pub use windows::{call, installations, system};

#[cfg(not(windows))]
pub fn installations() -> Vec<Installation> {
    let _ = (read_registry, SOURCE, LIMIT, Sha256::new);
    Vec::new()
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
mod tests {
    use super::*;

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
    }
}
