//! Differences of both sides and bringing them together.

use super::*;

impl TiaService {
    // -- both ways ---------------------------------------------------------------

    /// What the project here and the program of the CPU do not have in common.
    pub fn differences(
        &self,
        project: &Project,
        target: &CpuRef,
        compile: bool,
        stage: &dyn Fn(&str),
    ) -> Outcome<Differences> {
        let back = self.pull(target, compile, stage)?;
        Ok(Differences {
            rows: sync::differences(project, &back.project),
            tia: sync::fingerprint(&back.project),
            findings: back.findings.0,
            uncompiled: back.uncompiled,
        })
    }

    /// One program out of both. `tia` is what `differences` has shown.
    pub fn merge(
        &self,
        project: &Project,
        target: &CpuRef,
        tia: &str,
        choices: &BTreeMap<String, Side>,
        stage: &dyn Fn(&str),
    ) -> Outcome<Project> {
        let back = self.pull(target, false, stage)?;
        if back.uncompiled || sync::fingerprint(&back.project) != tia {
            let message = "the program in TIA Portal has changed since the comparison";
            return Err(TiaError::new("STALE_PLAN", message));
        }
        let stamp = format!("{:x}", Utc::now().timestamp_millis());
        sync::merge(project, &back.project, choices, &stamp)
            .map_err(|e| TiaError::new("NOT_READY", e))
    }

    // -- from TIA Portal -------------------------------------------------------

    /// With `compile` TIA Portal compiles the program first, which changes its project:
    /// it hands out compiled blocks only.
    pub fn pull(&self, target: &CpuRef, compile: bool, stage: &dyn Fn(&str)) -> Outcome<Imported> {
        let folder = work_folder()?;
        let request = json!({
            "command": "export", "processId": target.process_id, "cpu": target.cpu,
            "folder": folder, "compile": compile,
        });
        let answer = self.call(target.version, request, stage);
        let (mut files, mut findings) = (Vec::new(), Findings::default());
        let list = answer
            .as_ref()
            .ok()
            .and_then(|a| a.get("files")?.as_array());
        for file in list.into_iter().flatten() {
            let text = |key: &str| file.get(key).and_then(Value::as_str).unwrap_or_default();
            if !text("error").is_empty() {
                // Protected or not compiled.
                findings.add(
                    Level::Warning,
                    text("name"),
                    format!("stays in TIA Portal: {}", text("error")),
                );
                continue;
            }
            // Only names that the worker makes: digits and `.xml`.
            let name = text("file");
            if !name
                .trim_end_matches(".xml")
                .bytes()
                .all(|b| b.is_ascii_digit())
            {
                continue;
            }
            match std::fs::read_to_string(folder.join(name)) {
                Ok(content) => files.push((text("name").to_string(), content)),
                Err(e) => findings.add(Level::Warning, text("name"), e.to_string()),
            }
        }
        let _ = std::fs::remove_dir_all(&folder);
        let tree = tree_of(answer.as_ref().ok());
        let uncompiled = answer?.get("uncompiled") == Some(&Value::Bool(true));
        let mut imported = import(&target.cpu, &files, &tree);
        findings.0.append(&mut imported.findings.0);
        imported.findings = findings;
        imported.uncompiled = uncompiled;
        Ok(imported)
    }
}
