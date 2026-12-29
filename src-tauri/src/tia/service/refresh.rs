//! Reading a whole project of TIA Portal.

use super::*;

impl TiaService {
    // -- a whole project -----------------------------------------------------------

    /// Reads devices, networks and all blocks, and keeps them in a file of their own. A
    /// project file is never saved.
    pub fn mirror(
        &self,
        origin: &Origin,
        scope: &Scope,
        stage: &dyn Fn(&str),
    ) -> Outcome<Archived> {
        let _turn = self.turn()?;
        let version = self.version(origin)?;
        let before = match scope.before.as_str() {
            "" => None,
            id => Some(self.mirrored(id)?),
        };
        let mut known = Vec::new();
        for cpu in before.iter().flat_map(|m| &m.cpus) {
            for item in cpu.items.iter().filter(|i| !i.stamp.is_empty()) {
                // One that was refused deserves another try.
                if item.body.is_some() {
                    let key = mirror::stamp_key(&cpu.name, item);
                    known.push(json!({"key": key, "stamp": item.stamp}));
                }
            }
        }
        let folder = work_folder()?;
        *self.reading.lock() = Some(folder.clone());
        let request = json!({
            "command": "everything", "processId": origin.process_id, "path": origin.path.trim(),
            "folder": folder, "compile": scope.compile, "hardware": scope.hardware,
            "drives": scope.drives, "hmi": scope.panels, "known": known,
        });
        let answer = self.call(version, request, stage);
        *self.reading.lock() = None;
        let read = |file: &str| {
            // Only names that the worker makes: digits and `.xml`.
            let digits = file.trim_end_matches(".xml");
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err("a strange name of a file".into());
            }
            std::fs::read_to_string(folder.join(file)).map_err(|e| e.to_string())
        };
        let found = answer.map(|answer| mirror::build(&answer, before.as_deref(), &read, stage));
        let _ = std::fs::remove_dir_all(&folder);
        let mut found = found?;
        found.read_at = Utc::now().to_rfc3339();
        stage("gsd");
        found.gsd = gsd_files(&found);
        if let Some(before) = &before {
            keep_alarms(before, &mut found);
        }
        stage("keep");
        let changes = before.map(|b| mirror::changes(&b, &found));
        let kept = self.keep(found)?;
        Ok(Archived { changes, ..kept })
    }

    /// A request about a project, open or in a file, with a folder for the worker.
    fn work(
        &self,
        origin: &Origin,
        mut request: Value,
        stage: &dyn Fn(&str),
        done: impl FnOnce(Value, &Path) -> Outcome<ToolsDone>,
    ) -> Outcome<ToolsDone> {
        let _turn = self.turn()?;
        let version = self.version(origin)?;
        let folder = work_folder()?;
        *self.reading.lock() = Some(folder.clone());
        if let Some(map) = request.as_object_mut() {
            map.insert("processId".into(), json!(origin.process_id));
            map.insert("path".into(), json!(origin.path.trim()));
            map.insert("folder".into(), json!(folder));
            map.insert("version".into(), json!(version));
        }
        let answer = self.call(version, request, stage);
        *self.reading.lock() = None;
        let done = answer.and_then(|answer| done(answer, &folder));
        let _ = std::fs::remove_dir_all(&folder);
        done
    }

    pub(super) fn version(&self, origin: &Origin) -> Outcome<u32> {
        match origin.path.trim() {
            "" => Ok(origin.version),
            path => version_of(Path::new(path)),
        }
    }

    /// Lets TIA Portal read or write several things at once. Tables become a part of the
    /// import `id`, files go to the folder `out`.
    pub fn tools(
        &self,
        origin: &Origin,
        id: &str,
        what: &[String],
        language: &str,
        out: Option<&Path>,
        stage: &dyn Fn(&str),
    ) -> Outcome<ToolsDone> {
        let mirror = self.mirrored(id)?;
        let request = json!({"command": "tools", "what": what, "language": language});
        self.work(origin, request, stage, |answer, folder| {
            stage("keep");
            self.done(Mirror::clone(&mirror), &answer, folder, out)
        })
    }

    /// Compares the project with the program in the PLC, which is only read.
    pub fn compare_online(
        &self,
        origin: &Origin,
        id: &str,
        way: &Interface,
        stage: &dyn Fn(&str),
    ) -> Outcome<ToolsDone> {
        let mirror = self.mirrored(id)?;
        let request = json!({
            "command": "compare", "cpu": way.cpu, "mode": way.mode, "pc": way.pc,
            "number": way.number, "target": way.target,
        });
        self.work(origin, request, stage, |answer, folder| {
            self.done(Mirror::clone(&mirror), &answer, folder, None)
        })
    }

    pub fn interfaces(&self, origin: &Origin, stage: &dyn Fn(&str)) -> Outcome<Vec<Interface>> {
        let _turn = self.turn()?;
        let request = json!({
            "command": "interfaces", "processId": origin.process_id, "path": origin.path.trim(),
        });
        let answer = self.call(self.version(origin)?, request, stage)?;
        serde_json::from_value(answer).map_err(strange)
    }

    /// Takes a file with devices or texts into the project that is open in TIA Portal.
    /// It is not saved there: the user looks first.
    pub fn take(
        &self,
        origin: &Origin,
        what: &str,
        file: &Path,
        stage: &dyn Fn(&str),
    ) -> Outcome<Value> {
        if origin.process_id == 0 {
            let message = "open the project in TIA Portal first";
            return Err(TiaError::new("PROJECT_CLOSED", message));
        }
        let _turn = self.turn()?;
        let folder = work_folder()?;
        let request = json!({
            "command": "take", "processId": origin.process_id, "folder": folder,
            "what": what, "file": file,
        });
        let answer = self.call(origin.version, request, stage);
        let _ = std::fs::remove_dir_all(&folder);
        answer
    }

    pub(super) fn done(
        &self,
        mut mirror: Mirror,
        answer: &Value,
        folder: &Path,
        out: Option<&Path>,
    ) -> Outcome<ToolsDone> {
        let list = |key: &str| answer.get(key).cloned().unwrap_or_else(|| json!([]));
        let now = Utc::now().to_rfc3339();
        let mut notes: Vec<ToolNote> = serde_json::from_value(list("notes")).map_err(strange)?;
        let tables: Vec<Table> = serde_json::from_value(list("tables")).map_err(strange)?;
        for mut table in tables {
            table.made_at.clone_from(&now);
            if let Some(equal) = answer.get("equal").and_then(Value::as_u64) {
                table.note = equal.to_string();
            }
            mirror.put(table);
        }
        let written: Vec<ToolFile> = serde_json::from_value(list("files")).map_err(strange)?;
        let mut files = Vec::new();
        for file in &written {
            let Some(name) = Path::new(&file.file).file_name() else {
                continue;
            };
            let from = folder.join(name);
            if matches!(file.what.as_str(), "alarms" | "textlists") {
                match workbook(&from, &file.what, &now) {
                    Ok(table) => mirror.put(table),
                    Err(text) => notes.push(ToolNote {
                        what: file.what.clone(),
                        text,
                    }),
                }
            }
            if let Some(out) = out {
                let to = out.join(file.name(&mirror.name, &Local::now().format("%Y%m%d-%H%M%S")));
                std::fs::copy(&from, &to).map_err(on_disk)?;
                files.push(to);
            }
        }
        let kept = self.keep(mirror)?;
        Ok(ToolsDone { kept, files, notes })
    }

    /// Changes the import, not the project in TIA Portal.
    pub(super) fn changed(
        &self,
        id: &str,
        work: impl FnOnce(&mut Mirror) -> Result<usize, String>,
    ) -> Outcome<(Archived, usize)> {
        // One change at a time, each on top of the one before it, whoever makes it.
        let mut row = self.drafts.lock();
        let id = self.newest(id);
        let before = self.mirrored(&id)?;
        let mut mirror = Mirror::clone(&before);
        let item = work(&mut mirror).map_err(|e| {
            let (code, text) = e.split_once(": ").unwrap_or(("BAD_BLOCK", &e));
            TiaError::new(code, text)
        })?;
        let kept = self.keep(mirror)?;
        if kept.id != id {
            let mut next = self.successor.lock();
            let known = next.take().filter(|s| s.to == id);
            let mut from = known.map(|s| s.from).unwrap_or_default();
            from.push(id);
            // A change that was taken back leads to an import that was there before.
            from.retain(|f| *f != kept.id);
            *next = Some(Successor {
                from,
                to: kept.id.clone(),
            });
        }
        // Of a row of changes only the last ones are kept: each has the size of the import.
        row.push_back(kept.id.clone());
        if row.len() > 20 {
            let folder = self.folder("tia-mirror")?;
            if let Some(old) = row.pop_front().filter(|old| *old != kept.id) {
                let _ = std::fs::remove_file(folder.join(format!("{old}.json.gz")));
            }
        }
        Ok((kept, item))
    }
}
