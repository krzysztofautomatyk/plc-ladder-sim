//! What the administrator of the computer has switched off for everyone who uses it.
//! The file is read once, at the start, and the window has no way to change it. No file means
//! no restriction; a file that cannot be read switches everything in it off, because somebody
//! wanted a restriction there.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use once_cell::sync::Lazy;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    /// Asking GitHub for a new version, downloading and installing it.
    pub updates: bool,
    /// The MCP server for AI clients.
    pub mcp: bool,
    /// Projects on GitHub.
    pub github: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            updates: true,
            mcp: true,
            github: true,
        }
    }
}

const NOTHING: Policy = Policy {
    updates: false,
    mcp: false,
    github: false,
};

/// Only an administrator can write there.
pub fn path() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
        PathBuf::from(base).join("PLC Ladder Simulator Pro\\policy.json")
    } else if cfg!(target_os = "macos") {
        "/Library/Application Support/PLC Ladder Simulator Pro/policy.json".into()
    } else {
        "/etc/plc-ladder-simulator-pro/policy.json".into()
    }
}

fn from_file(read: std::io::Result<String>) -> Policy {
    match read {
        // Notepad puts a mark at the start of the file.
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(NOTHING),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Policy::default(),
        Err(_) => NOTHING,
    }
}

pub fn current() -> Policy {
    static POLICY: Lazy<Policy> = Lazy::new(|| from_file(std::fs::read_to_string(path())));
    *POLICY
}

/// `Err` with the words for the user when the administrator has switched it off.
pub fn allow(what: impl FnOnce(&Policy) -> bool) -> Result<(), String> {
    if what(&current()) {
        return Ok(());
    }
    Err("switched off by the administrator of this computer".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_switches_off_only_what_it_names() {
        let read = |text: &str| from_file(Ok(text.to_string()));
        assert_eq!(read("{}"), Policy::default());
        let no_updates = read("\u{feff}{\"updates\": false}");
        assert!(!no_updates.updates && no_updates.mcp && no_updates.github);
    }

    #[test]
    fn no_file_is_no_restriction_and_a_damaged_one_restricts_all() {
        let missing = std::io::ErrorKind::NotFound.into();
        assert_eq!(from_file(Err(missing)), Policy::default());
        let refused = std::io::ErrorKind::PermissionDenied.into();
        assert_eq!(from_file(Err(refused)), NOTHING);
        for text in ["", "{", "{\"update\": false}", "{\"updates\": 0}"] {
            assert_eq!(from_file(Ok(text.into())), NOTHING, "{text}");
        }
    }
}
