//! Folders of Windows and values of the registry that only an administrator can change.
//! Environment variables belong to the user: a program that is looked for through one of them
//! can be a program of anybody.

#![cfg(windows)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::path::PathBuf;
use windows_registry::LOCAL_MACHINE;

/// `None` without the value, or when it is not a whole path on a drive.
fn folder(key: &str, value: &str) -> Option<PathBuf> {
    let path = LOCAL_MACHINE.open(key).ok()?.get_string(value).ok()?;
    let path = PathBuf::from(path.trim_end_matches('\0'));
    let on_drive = matches!(
        path.components().next(),
        Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_))
    );
    (path.is_absolute() && on_drive).then_some(path)
}

/// A program of Windows by its whole path: a bare name would first be looked for beside this
/// application.
pub fn program(path: &str) -> PathBuf {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let root = folder(key, "SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    root.join(path)
}

/// The data that belongs to all users.
pub fn program_data() -> PathBuf {
    let key = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";
    folder(key, "Common AppData").unwrap_or_else(|| r"C:\ProgramData".into())
}

/// The switches of a key of `HKLM`: `None` when there is no such key, `Err` when it cannot be
/// read or holds something that is no number.
pub fn switches(key: &str) -> Result<Option<Vec<(String, bool)>>, String> {
    const MISSING: i32 = 0x8007_0002_u32 as i32;
    let key = match LOCAL_MACHINE.open(key) {
        Ok(key) => key,
        Err(e) if e.code().0 == MISSING => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut found = Vec::new();
    for (name, _) in key.values().map_err(|e| e.to_string())? {
        let number = key.get_u32(&name).map_err(|e| format!("{name}: {e}"))?;
        found.push((name, number != 0));
    }
    Ok(Some(found))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn programs_and_folders_of_windows_are_found() {
        assert!(program(r"System32\reg.exe").is_file());
        assert!(program_data().is_dir());
        assert_eq!(folder(r"SOFTWARE\Microsoft", "none"), None);
    }

    #[test]
    fn a_missing_key_is_told_from_one_with_other_values() {
        assert_eq!(switches(r"SOFTWARE\PLC Ladder none"), Ok(None));
        // It holds texts.
        assert!(switches(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").is_err());
    }
}
