//! The file of the trail: writing, waiting entries and trouble with it.

use super::*;

/// The chain in the memory, and what is known about its file.
#[derive(Default)]
pub(super) struct Inner {
    pub(super) entries: Vec<AuditEntry>,
    pub(super) path: Option<PathBuf>,
    /// How many entries, from the first one, are in the file.
    pub(super) persisted: usize,
    /// The file was read at the start.
    pub(super) checked: bool,
    pub(super) problem: Option<AuditProblem>,
    pub(super) break_line: Option<usize>,
    pub(super) outage: u32,
}

/// The file itself, for the one that writes.
#[derive(Default)]
pub(super) struct LogFile {
    pub(super) path: Option<PathBuf>,
    pub(super) usage: FileUse,
    /// The length the session left the file with, and its last bytes.
    pub(super) own_len: u64,
    pub(super) tail: Vec<u8>,
    /// A longer file is set aside.
    pub(super) full: usize,
    pub(super) seal: Seal,
    /// Written to, and the disk does not have it for certain yet.
    unsynced: Option<File>,
    /// Test only: how many bytes of a line go out before the disk is full.
    #[cfg(test)]
    pub(super) fail_after: Option<usize>,
    /// Test only: the piece of a failed write stays in the file.
    #[cfg(test)]
    pub(super) skip_cut_back: bool,
    /// Test only: bytes another program adds just before the next write.
    #[cfg(test)]
    pub(super) foreign: Option<Vec<u8>>,
}

impl LogFile {
    pub(super) fn append(&mut self, entry: &AuditEntry) -> Result<(), WriteFail> {
        let path = self.path.clone().ok_or(WriteFail::Missing)?;
        let json = serde_json::to_string(entry).map_err(|e| WriteFail::Io(e.into()))?;
        self.append_line(&path, &json)?;
        self.seal.end = Some((entry.sequence, entry.entry_hash.clone()));
        Ok(())
    }

    /// Waits until the disk has what was written.
    pub(super) fn sync(&mut self) -> Result<(), WriteFail> {
        match self.unsynced.take() {
            Some(file) => file.sync_all().map_err(WriteFail::Io),
            None => Ok(()),
        }
    }

    /// Writes one line, but only to the file as the session left it.
    fn append_line(&mut self, path: &Path, json: &str) -> Result<(), WriteFail> {
        let mut file = self.open_for_append(path)?;
        let mut line = Vec::with_capacity(json.len() + 2);
        // A loaded file may end without a newline: never join two entries.
        if self.tail.last().is_some_and(|byte| *byte != b'\n') {
            line.push(b'\n');
        }
        line.extend_from_slice(json.as_bytes());
        line.push(b'\n');

        if piece_after_own_end(&mut file, self.own_len, &self.tail, &line)? > 0 {
            cut_back(path, self.own_len, &self.tail, &line)?;
        }
        #[cfg(test)]
        if let Some(foreign) = self.foreign.take() {
            file.write_all(&foreign).map_err(WriteFail::Io)?;
        }
        if let Err(error) = self.write_line(&mut file, &line) {
            #[cfg(test)]
            if self.skip_cut_back {
                return Err(WriteFail::Io(error));
            }
            // A second copy may have written since the check above, so
            // `cut_back` looks again. When it cannot, the next attempt does.
            return Err(match cut_back(path, self.own_len, &self.tail, &line) {
                Err(WriteFail::Changed) => WriteFail::Changed,
                _ => WriteFail::Io(error),
            });
        }

        self.own_len += line.len() as u64;
        self.tail.extend_from_slice(&line);
        let excess = self.tail.len().saturating_sub(TAIL);
        self.tail.drain(..excess);
        self.unsynced = Some(file);
        Ok(())
    }

    /// Opens the log for appending, and is the one place that can create it:
    /// when it was not there at start-up and nothing has been written to it. A
    /// file that vanished is not started anew, in the middle of the chain. The
    /// data folder is created here too, so that a later entry can still do it.
    fn open_for_append(&mut self, path: &Path) -> Result<File, WriteFail> {
        let mut options = OpenOptions::new();
        options.read(true).append(true);
        if self.usage == FileUse::ToCreate {
            // Told apart from the file by the step that failed: both steps can
            // answer `AlreadyExists`.
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)
                    .map_err(|e| WriteFail::Folder(folder.to_path_buf(), e))?;
            }
        } else {
            match options.open(path) {
                Ok(file) => return Ok(file),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if self.usage != FileUse::Created || self.own_len > 0 {
                        return Err(WriteFail::Missing);
                    }
                }
                Err(e) => return Err(WriteFail::Io(e)),
            }
        }
        // One step: a check for the file before creating it would race.
        match options.create_new(true).open(path) {
            Ok(file) => {
                self.usage = FileUse::Created;
                Ok(file)
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                self.usage = FileUse::Never;
                Err(WriteFail::NotRead)
            }
            Err(e) => Err(WriteFail::Io(e)),
        }
    }

    fn write_line(&mut self, file: &mut File, line: &[u8]) -> io::Result<()> {
        #[cfg(test)]
        if let Some(bytes) = self.fail_after {
            file.write_all(line.get(..bytes).unwrap_or(line))?;
            return Err(io::ErrorKind::StorageFull.into());
        }
        file.write_all(line)
    }
}

impl Inner {
    pub(super) fn push(
        &mut self,
        actor: String,
        action: String,
        detail: String,
        program_hash: String,
    ) -> AuditEntry {
        let last = self.entries.last();
        let entry = AuditEntry::after(last, actor, action, detail, program_hash);
        self.entries.push(entry.clone());
        entry
    }

    /// A full file goes aside under another name, and a new chain begins, whose first entry
    /// names the old file and its last hash. Whether that was done; a file that cannot be
    /// renamed is used on, as long as it is.
    pub(super) fn set_aside(&mut self, file: &mut LogFile, program_hash: &str) -> bool {
        let Some(path) = file.path.clone().filter(|_| {
            // One entry alone is not set aside, however long it is.
            file.own_len > file.full as u64 && self.entries.len() != 1
        }) else {
            return false;
        };
        let name = Stamp::now().utc("audit_trail-%Y%m%d-%H%M%S%3f.jsonl");
        if let Err(e) = std::fs::rename(&path, path.with_file_name(&name)) {
            warn!(error = %e, "the full audit log could not be set aside");
            return false;
        }
        let count = self.entries.len();
        let head = self.entries.last().map_or(GENESIS_HASH, |e| &e.entry_hash);
        let state = match self.break_line {
            Some(line) => format!("chain breaks at line {line}"),
            None => "chain ok".into(),
        };
        let detail = format!("file={name} entries={count} head={head} {state}");
        self.entries.clear();
        self.persisted = 0;
        self.break_line = None;
        self.checked = false;
        file.usage = FileUse::ToCreate;
        file.own_len = 0;
        file.tail.clear();
        self.push(
            "system".into(),
            "AUDIT_LOG_SET_ASIDE".into(),
            detail,
            program_hash.into(),
        );
        true
    }

    /// Whether the entries in memory fit each other and the file they came from
    /// was read and unbroken. A failed write alone does not change the answer.
    pub(super) fn passes_check(&self) -> bool {
        self.break_line.is_none()
            && !matches!(self.problem, Some(AuditProblem::Unreadable { .. }))
            && first_break(&self.entries).is_none()
    }

    /// The one place that changes the problem. A change is logged, a repeat is
    /// not, at any level: the log buffer keeps `debug` too.
    pub(super) fn set_problem(&mut self, next: Option<AuditProblem>, written: usize) -> bool {
        if self.problem == next {
            return false;
        }
        let path = self
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        // The folder and the file are one kind of failure: writing. Its path is
        // the one the window shows, so the folder for a folder.
        let writing_fails = matches!(
            next,
            Some(AuditProblem::Folder { .. } | AuditProblem::NotSaving { .. })
        );
        if writing_fails && self.problem.is_none() {
            self.outage = self.outage.saturating_add(1);
        }
        match &next {
            Some(AuditProblem::NoFolder { error }) => {
                warn!(error = %error, "audit log has no data folder")
            }
            Some(AuditProblem::Folder { folder, error }) => {
                warn!(path = %folder, error = %error, "audit log not saved")
            }
            Some(AuditProblem::NotSaving { cause }) => {
                let error = match cause {
                    WriteCause::Io { error } => error,
                    WriteCause::Missing => MISSING_TEXT,
                    WriteCause::Changed => CHANGED_TEXT,
                };
                warn!(path = %path, error = %error, "audit log not saved");
            }
            Some(AuditProblem::Unreadable { error }) => warn!(
                path = %path,
                error = %error,
                "audit log cannot be read, this session is not written to it"
            ),
            None => info!(path = %path, entries = written, "audit log saved again"),
        }
        self.problem = next;
        true
    }
}
