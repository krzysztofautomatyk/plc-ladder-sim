//! Reading the lines back and checking the chain of hashes.

use super::*;

/// Position of the first entry that does not follow the one before it: another
/// `prev_hash`, a hash that is not of its fields or a number that is not its
/// position. A chain that starts anew in the middle is such a break.
pub(super) fn first_break(entries: &[AuditEntry]) -> Option<usize> {
    let mut expected_prev = GENESIS_HASH;
    entries.iter().zip(1u64..).position(|(e, sequence)| {
        let fits = e.prev_hash == expected_prev
            && e.entry_hash
                == compute_hash(
                    &e.prev_hash,
                    &e.timestamp,
                    &e.actor,
                    &e.action,
                    &e.detail,
                    &e.program_hash,
                    e.sequence,
                )
            && e.sequence == sequence;
        expected_prev = &e.entry_hash;
        !fits
    })
}

/// What a log file holds. Lines are numbered from 1, empty ones too, as a text
/// editor shows them.
pub(super) struct Parsed {
    pub(super) entries: Vec<AuditEntry>,
    /// The line of each entry.
    pub(super) lines: Vec<usize>,
    /// The first line with content that is not an entry.
    pub(super) unreadable: Option<usize>,
}

/// Reads the entries that can be read. Nothing is logged per line: a binary
/// file would fill the whole log buffer.
pub(super) fn parse_lines(bytes: &[u8]) -> Parsed {
    let mut parsed = Parsed {
        entries: Vec::new(),
        lines: Vec::new(),
        unreadable: None,
    };
    for (number, line) in (1..).zip(bytes.split(|byte| *byte == b'\n')) {
        let line = line.trim_ascii();
        if line.is_empty() {
            continue;
        }
        match std::str::from_utf8(line)
            .ok()
            .and_then(|text| serde_json::from_str::<AuditEntry>(text).ok())
        {
            Some(entry) => {
                parsed.entries.push(entry);
                parsed.lines.push(number);
            }
            None => {
                parsed.unreadable.get_or_insert(number);
            }
        }
    }
    parsed
}

/// What lies behind the session's own end: nothing, or a piece of `line`, as a
/// failed write leaves it. Returns the length of that piece. Anything else
/// means the file is not the one the session left.
pub(super) fn piece_after_own_end(
    file: &mut File,
    own_len: u64,
    tail: &[u8],
    line: &[u8],
) -> Result<usize, WriteFail> {
    if file.metadata().map_err(WriteFail::Io)?.len() < own_len {
        return Err(WriteFail::Changed);
    }
    let mut end = Vec::new();
    // One byte more than the longest piece, so that a longer file shows.
    let longest = (tail.len() + line.len() + 1) as u64;
    file.seek(SeekFrom::Start(own_len.saturating_sub(tail.len() as u64)))
        .and_then(|_| (&mut *file).take(longest).read_to_end(&mut end))
        .map_err(WriteFail::Io)?;
    match end.strip_prefix(tail) {
        Some(piece) if line.starts_with(piece) => Ok(piece.len()),
        _ => Err(WriteFail::Changed),
    }
}

/// The only thing that shortens the log. It removes a piece of the line being
/// written, back to the length the session left, and looks at the bytes through
/// the handle it truncates, so that a file put at the same path in between is
/// not cut on the strength of a look at another one.
///
/// The handle is a separate one because on Windows an append handle has no
/// right to change the length, which tests on macOS and Linux do not show.
pub(super) fn cut_back(
    path: &Path,
    own_len: u64,
    tail: &[u8],
    line: &[u8],
) -> Result<(), WriteFail> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(WriteFail::Io)?;
    if piece_after_own_end(&mut file, own_len, tail, line)? > 0 {
        file.set_len(own_len).map_err(WriteFail::Io)?;
    }
    Ok(())
}

pub(super) fn compute_hash(
    prev_hash: &str,
    timestamp: &DateTime<Utc>,
    actor: &str,
    action: &str,
    detail: &str,
    program_hash: &str,
    sequence: u64,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(timestamp.to_rfc3339().as_bytes());
    hasher.update(b"|");
    hasher.update(actor.as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(detail.as_bytes());
    hasher.update(b"|");
    hasher.update(program_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(sequence.to_string().as_bytes());
    hex::encode(hasher.finalize())
}
