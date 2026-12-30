//! The seal of the end of the log: number and hash of its last entry, signed (HMAC-SHA256)
//! with a key that is not in the data folder. With it the next start finds that the end was cut
//! off, or that somebody has made a whole new file.
//!
//! It is a little behind the log, because it is written after a pause. So it proves that an
//! entry was there, and says nothing about later ones. Whoever can use the key, which every
//! program of the same user can, is not stopped by it.

use super::*;
use hmac::{Hmac, KeyInit, Mac};

const SEAL_FILE: &str = "audit_trail.seal.json";
/// How long the log is quiet before its end is sealed.
pub(super) const SEAL_PAUSE: Duration = Duration::from_secs(5);

/// The key of this user on this computer.
pub struct Key {
    pub secret: String,
    /// Made just now, so there can be no seal of it.
    pub fresh: bool,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Sealed {
    sequence: u64,
    head: String,
    /// Start of the digest of the key: tells another computer from a change.
    key: String,
    mac: String,
}

#[derive(Default)]
pub(super) struct Seal {
    key: Option<Key>,
    /// What the last session has left, and whether its entry is in the log.
    old: Option<Result<(Sealed, bool), String>>,
    /// Number and hash of the last entry in the file.
    pub(super) end: Option<(u64, String)>,
    /// The end that the file of the seal says.
    written: Option<(u64, String)>,
}

fn name_of(key: &str) -> String {
    let mut name = hex::encode(Sha256::digest(key.as_bytes()));
    name.truncate(16);
    name
}

fn mac(key: &str, sequence: u64, head: &str) -> Option<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).ok()?;
    mac.update(b"plc-ladder-sim audit seal");
    mac.update(&sequence.to_be_bytes());
    mac.update(head.as_bytes());
    Some(mac)
}

impl LogFile {
    fn seal_path(&self) -> Option<PathBuf> {
        self.path.as_ref().map(|p| p.with_file_name(SEAL_FILE))
    }

    /// Reads the seal while the entries of the last session are at hand.
    pub(super) fn read_seal(&mut self, entries: &[AuditEntry]) {
        self.seal.end = entries.last().map(|e| (e.sequence, e.entry_hash.clone()));
        let Some(text) = self.seal_path().map(std::fs::read_to_string) else {
            return;
        };
        self.seal.old = match text {
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => Some(Err(e.to_string())),
            Ok(text) => Some(
                serde_json::from_str::<Sealed>(&text)
                    .map_err(|e| e.to_string())
                    .map(|s| {
                        let same =
                            |e: &AuditEntry| e.sequence == s.sequence && e.entry_hash == s.head;
                        let there = entries.iter().rev().any(same);
                        (s, there)
                    }),
            ),
        };
    }

    /// Takes the key and says what is wrong with the seal of the last session.
    pub(super) fn begin_seal(&mut self, key: Option<Key>) -> Option<String> {
        // A log that is not written is not sealed either.
        let key = key.filter(|_| self.usage != FileUse::Never)?;
        let secret = key.secret.clone();
        let problem = match (self.seal.old.take(), key.fresh) {
            (None, true) => None,
            (None, false) => Some("the seal of the audit log is gone, so its end is not proven".into()),
            (Some(Err(e)), _) => Some(format!("the seal of the audit log is damaged: {e}")),
            (Some(Ok((sealed, _))), _) if sealed.key != name_of(&secret) => Some(
                "the seal of the audit log was made on another computer or by another user, so its end is not proven".into(),
            ),
            (Some(Ok((sealed, there))), _) => {
                let mac = mac(&secret, sealed.sequence, &sealed.head);
                let given = hex::decode(&sealed.mac).unwrap_or_default();
                let real = mac.is_some_and(|m| m.verify_slice(&given).is_ok());
                match (real, there) {
                    (true, true) => None,
                    (true, false) => Some(format!(
                        "the audit log does not hold its entry {} any more: its end was cut off or the file was replaced",
                        sealed.sequence
                    )),
                    (false, _) => Some("the seal of the audit log was changed".into()),
                }
            }
        };
        self.seal.key = Some(key);
        self.seal_end();
        problem
    }

    /// Seals the end of the file, if it is another one than before.
    pub(super) fn seal_end(&mut self) {
        let (Some(key), Some(path)) = (&self.seal.key, self.seal_path()) else {
            return;
        };
        let Some((sequence, head)) = self
            .seal
            .end
            .clone()
            .filter(|_| self.seal.end != self.seal.written)
        else {
            return;
        };
        let Some(mac) = mac(&key.secret, sequence, &head) else {
            return;
        };
        let sealed = Sealed {
            sequence,
            head: head.clone(),
            key: name_of(&key.secret),
            mac: hex::encode(mac.finalize().into_bytes()),
        };
        let text = serde_json::to_vec(&sealed).unwrap_or_default();
        match crate::storage::replace(&path, &text, false) {
            Ok(()) => self.seal.written = Some((sequence, head)),
            Err(e) => warn!(error = %e, "the end of the audit log was not sealed"),
        }
    }
}
