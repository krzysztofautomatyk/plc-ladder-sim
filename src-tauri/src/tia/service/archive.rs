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

/// Limit of an import that is unpacked: a file must not fill the memory. TIA Portal gives an
/// answer of this size at most (`bridge::call`).
const MAX_ARCHIVE: u64 = 256 * 1024 * 1024;

/// The text of an import on its way to the parser, with its digest. It is never whole in the
/// memory beside what is made of it.
struct Counted<R> {
    inner: std::io::Take<R>,
    digest: Sha256,
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let size = self.inner.read(out)?;
        self.digest.update(out.get(..size).unwrap_or_default());
        Ok(size)
    }
}

/// Unpacks an import. The other value is the digest of its text.
pub(super) fn unpack(packed: impl Read) -> Result<(Mirror, String), String> {
    let mut text = std::io::BufReader::with_capacity(
        64 * 1024,
        Counted {
            inner: flate2::read::GzDecoder::new(packed).take(MAX_ARCHIVE),
            digest: Sha256::new(),
        },
    );
    let mirror = serde_json::from_reader(&mut text).map_err(|e| {
        let full = text.get_ref().inner.limit() == 0;
        match full {
            true => "it is larger than 256 MB".to_string(),
            false => e.to_string(),
        }
    })?;
    Ok((mirror, hex::encode(text.into_inner().digest.finalize())))
}

/// A packed import on its own, for a comparison; it is not kept.
pub(crate) fn read_archive(packed: &[u8]) -> Option<Mirror> {
    unpack(packed).ok().map(|(mirror, _)| mirror)
}

/// Refuses what `unpack` could not read again.
pub(super) fn check_size(text: &[u8]) -> Outcome<()> {
    match text.len() as u64 >= MAX_ARCHIVE {
        true => Err(TiaError::new("DISK", "the import is larger than 256 MB")),
        false => Ok(()),
    }
}

/// The import that has taken the place of others. The window takes it up when it has one
/// of them open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Successor {
    pub from: Vec<String>,
    pub to: String,
    /// A client has made it, so the user is asked before the window takes it up.
    pub offered: bool,
}
