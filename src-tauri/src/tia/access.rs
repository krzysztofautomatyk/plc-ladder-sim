//! May this user reach TIA Portal at all? Windows decides it by a group, and counts a
//! new member only after the next sign-in.

use super::bridge::TiaError;
use serde::{Deserialize, Serialize};

pub const GROUP: &str = "Siemens TIA Openness";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    /// `COMPUTER\name`.
    pub user: String,
    /// The setup of TIA Portal makes the group.
    pub group_exists: bool,
    pub member: bool,
    /// The group counts for this sign-in, so TIA Portal lets the user in.
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leave {
    Restart,
    SignOut,
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::windows::program as system;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Output};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// By their numbers (SID): names differ between languages and may hold any letter.
    const LOOK: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
$me = [Security.Principal.WindowsIdentity]::GetCurrent()
$answer = @{ user = $me.Name; group_exists = $false; member = $false; active = $false }
function Sid($entry) { (New-Object Security.Principal.SecurityIdentifier($entry.objectSid[0], 0)).Value }
try { $group = [ADSI]'WinNT://./GROUP,group'; $sid = Sid $group; $answer.group_exists = $true } catch { $group = $null }
if ($group) {
  foreach ($m in @($group.psbase.Invoke('Members'))) {
    try { if ((Sid ([ADSI]$m)) -eq $me.User.Value) { $answer.member = $true } } catch { }
  }
  $answer.active = @($me.Groups | ForEach-Object { $_.Value }) -contains $sid
}
$answer | ConvertTo-Json -Compress
"#;

    /// The inner script runs as administrator, after Windows has asked the user. It gets
    /// nothing from outside but the number of the user, which is digits and dashes.
    const ADD: &str = r#"
$ErrorActionPreference = 'Stop'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$inner = "try { ([ADSI]'WinNT://./GROUP,group').Add('WinNT://$sid'); exit 0 } catch { exit 1 }"
$code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($inner))
$shell = Join-Path $PSHOME 'powershell.exe'
try { $p = Start-Process $shell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-NonInteractive', '-EncodedCommand', $code }
catch { exit 5 }
exit $p.ExitCode
"#;

    fn powershell(script: &str) -> std::io::Result<Output> {
        Command::new(system(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(script.replace("GROUP", GROUP))
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    }

    fn failed(message: impl ToString) -> TiaError {
        TiaError::new("ACCESS_UNKNOWN", message.to_string())
    }

    pub fn look() -> Result<Access, TiaError> {
        let output = powershell(LOOK).map_err(failed)?;
        let text = String::from_utf8_lossy(&output.stdout);
        serde_json::from_str(text.trim()).map_err(|e| {
            let errors = String::from_utf8_lossy(&output.stderr);
            failed(format!("{e} {}", errors.trim()))
        })
    }

    pub fn add() -> Result<Access, TiaError> {
        let before = look()?;
        if !before.group_exists {
            let message = "the group does not exist: install TIA Portal Openness first";
            return Err(TiaError::new("NO_GROUP", message));
        }
        if before.member {
            return Ok(before);
        }
        let output = powershell(ADD).map_err(failed)?;
        // The group itself is the proof, not the end of a script.
        let after = look()?;
        if after.member {
            return Ok(after);
        }
        Err(match output.status.code() {
            Some(5) => TiaError::new("ACCESS_REFUSED", "the question of Windows was not accepted"),
            _ => TiaError::new("ACCESS_FAILED", "Windows did not add the user"),
        })
    }

    pub fn leave(how: Leave) -> Result<(), String> {
        // Without a delay and without force, so that a program with unsaved work can
        // still stop it.
        let args: &[&str] = match how {
            Leave::Restart => &["/r", "/t", "0"],
            Leave::SignOut => &["/l"],
        };
        let output = Command::new(system(r"System32\shutdown.exe"))
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        match output.status.success() {
            true => Ok(()),
            false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
        }
    }
}

#[cfg(windows)]
pub use windows::{add, leave, look};

#[cfg(not(windows))]
fn elsewhere() -> TiaError {
    TiaError::new("BRIDGE_NOT_INSTALLED", "TIA Portal runs on Windows only")
}

#[cfg(not(windows))]
pub fn look() -> Result<Access, TiaError> {
    let _ = GROUP;
    Err(elsewhere())
}

#[cfg(not(windows))]
pub fn add() -> Result<Access, TiaError> {
    Err(elsewhere())
}

#[cfg(not(windows))]
pub fn leave(_how: Leave) -> Result<(), String> {
    Err(elsewhere().message)
}

#[cfg(all(test, windows))]
#[allow(clippy::unwrap_used)]
mod tests {
    /// Reads only. Whether the user is a member depends on the computer.
    #[test]
    fn the_user_and_the_group_are_read() {
        let access = super::look().unwrap();
        let name = std::env::var("USERNAME").unwrap().to_lowercase();
        assert!(access.user.to_lowercase().ends_with(&name), "{access:?}");
        assert!(access.group_exists || !(access.member || access.active));
    }
}
