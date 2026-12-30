//! What the administrator of the computer has switched off for everyone who uses it.
//! The file is read once, at the start, and the window has no way to change it. No file means
//! no restriction; a file that cannot be read switches everything off, because somebody
//! wanted a restriction there. On Windows the registry counts as well, and what one of the two
//! switches off is off: users may make folders in ProgramData, but not keys under `Policies`.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use once_cell::sync::Lazy;
use serde::Deserialize;
use std::path::PathBuf;

/// `true` means that it may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    /// Asking GitHub for a new version, downloading and installing it.
    pub updates: bool,
    /// The MCP server for AI clients.
    pub mcp: bool,
    /// AI clients that operate the simulation. Without it they may do what an engineer may.
    pub mcp_operator: bool,
    /// Projects on GitHub.
    pub github: bool,
    /// The Modbus TCP server.
    pub modbus: bool,
    /// Writes of Modbus clients.
    pub modbus_writes: bool,
    /// Everything that talks to TIA Portal.
    pub tia: bool,
}

const ALL: Policy = Policy {
    updates: true,
    mcp: true,
    mcp_operator: true,
    github: true,
    modbus: true,
    modbus_writes: true,
    tia: true,
};

const NOTHING: Policy = Policy {
    updates: false,
    mcp: false,
    mcp_operator: false,
    github: false,
    modbus: false,
    modbus_writes: false,
    tia: false,
};

impl Default for Policy {
    fn default() -> Self {
        ALL
    }
}

impl Policy {
    /// What both allow.
    fn and(self, other: Self) -> Self {
        Self {
            updates: self.updates && other.updates,
            mcp: self.mcp && other.mcp,
            mcp_operator: self.mcp_operator && other.mcp_operator,
            github: self.github && other.github,
            modbus: self.modbus && other.modbus,
            modbus_writes: self.modbus_writes && other.modbus_writes,
            tia: self.tia && other.tia,
        }
    }
}

pub fn path() -> PathBuf {
    #[cfg(windows)]
    let path = crate::windows::program_data().join(r"PLC Ladder Simulator Pro\policy.json");
    #[cfg(target_os = "macos")]
    let path = "/Library/Application Support/PLC Ladder Simulator Pro/policy.json".into();
    #[cfg(not(any(windows, target_os = "macos")))]
    let path = "/etc/plc-ladder-simulator-pro/policy.json".into();
    path
}

fn from_file(read: std::io::Result<String>) -> Policy {
    match read {
        // Notepad puts a mark at the start of the file.
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(NOTHING),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ALL,
        Err(_) => NOTHING,
    }
}

/// The values of the key of the registry have the names of the fields; 0 switches off.
#[cfg(any(windows, test))]
fn from_registry(read: Result<Option<Vec<(String, bool)>>, String>) -> Policy {
    let values = match read {
        Ok(Some(values)) => values,
        Ok(None) => return ALL,
        Err(_) => return NOTHING,
    };
    let values = values.into_iter().map(|(name, on)| (name, on.into()));
    serde_json::from_value(serde_json::Value::Object(values.collect())).unwrap_or(NOTHING)
}

fn read() -> Policy {
    let file = from_file(std::fs::read_to_string(path()));
    #[cfg(windows)]
    let file = file.and(from_registry(crate::windows::switches(
        r"SOFTWARE\Policies\PLC Ladder Simulator Pro",
    )));
    // Nothing else reads it there.
    #[cfg(not(windows))]
    let file = file.and(ALL);
    file
}

pub fn current() -> Policy {
    static POLICY: Lazy<Policy> = Lazy::new(read);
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
    fn the_registry_and_the_file_both_restrict() {
        assert_eq!(from_registry(Ok(None)), ALL);
        assert_eq!(from_registry(Ok(Some(vec![]))), ALL);
        assert_eq!(from_registry(Err("refused".into())), NOTHING);
        assert_eq!(
            from_registry(Ok(Some(vec![("typo".into(), true)]))),
            NOTHING
        );
        let registry = from_registry(Ok(Some(vec![("modbus_writes".into(), false)])));
        let both = registry.and(from_file(Ok("{\"tia\": false}".into())));
        assert_eq!(
            both,
            Policy {
                modbus_writes: false,
                tia: false,
                ..ALL
            }
        );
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
