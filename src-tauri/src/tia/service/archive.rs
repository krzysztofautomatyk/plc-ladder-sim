//! Imports that are kept when a new one comes.

use super::*;

/// A mirror that was read, and the name of its file.
#[derive(Debug, Clone, Serialize)]
pub struct Archived {
    pub id: String,
    pub mirror: Mirror,
    /// What is different from the import before.
    pub changes: Option<Changes>,
}

/// Limit of an archive that is unpacked: a file must not fill the memory.
pub(super) const MAX_ARCHIVE: u64 = 1024 * 1024 * 1024;

/// The import that has taken the place of others. The window takes it up when it has one
/// of them open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Successor {
    pub from: Vec<String>,
    pub to: String,
}
