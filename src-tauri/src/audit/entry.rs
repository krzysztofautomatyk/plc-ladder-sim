//! One entry and the hash of it.

use super::*;

/// The form of the entries that are made now.
const NEWEST: u8 = 2;

fn first() -> u8 {
    1
}

fn is_first(form: &u8) -> bool {
    *form == 1
}

/// A field that is not known makes a line unreadable: no hash would cover it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditEntry {
    /// How the hash is made. Entries up to version 1.16.0 have no such field and the form 1.
    #[serde(default = "first", skip_serializing_if = "is_first")]
    pub form: u8,
    pub id: String,
    pub sequence: u64,
    pub timestamp: Stamp,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub program_hash: String,
    pub prev_hash: String,
    pub entry_hash: String,
}

impl AuditEntry {
    /// The entry that follows on `last`.
    pub(super) fn after(
        last: Option<&Self>,
        actor: String,
        action: String,
        detail: String,
        program_hash: String,
    ) -> Self {
        let mut entry = Self {
            form: NEWEST,
            id: Uuid::new_v4().to_string(),
            // Not the number of entries: of a damaged file some could not be read.
            sequence: last.map_or(1, |e| e.sequence.saturating_add(1)),
            timestamp: Stamp::now(),
            actor,
            action,
            detail,
            program_hash,
            prev_hash: last.map_or_else(|| GENESIS_HASH.to_string(), |e| e.entry_hash.clone()),
            entry_hash: String::new(),
        };
        entry.entry_hash = entry.computed_hash().unwrap_or_default();
        entry
    }

    /// `None` for a form that this version does not know.
    pub(super) fn computed_hash(&self) -> Option<String> {
        let time = self.timestamp.to_rfc3339();
        let mut hasher = Sha256::new();
        match self.form {
            1 => {
                let sequence = self.sequence.to_string();
                let fields = [
                    &self.prev_hash,
                    &time,
                    &self.actor,
                    &self.action,
                    &self.detail,
                    &self.program_hash,
                    &sequence,
                ];
                for (n, field) in fields.into_iter().enumerate() {
                    if n > 0 {
                        hasher.update(b"|");
                    }
                    hasher.update(field.as_bytes());
                }
            }
            2 => {
                hasher.update(b"plc-ladder-sim audit 2");
                hasher.update(self.sequence.to_be_bytes());
                // Each with its length, so that nothing can move from one field to the next.
                for field in [
                    &self.prev_hash,
                    &self.id,
                    &time,
                    &self.actor,
                    &self.action,
                    &self.detail,
                    &self.program_hash,
                ] {
                    hasher.update((field.len() as u64).to_be_bytes());
                    hasher.update(field.as_bytes());
                }
            }
            _ => return None,
        }
        Some(hex::encode(hasher.finalize()))
    }
}
