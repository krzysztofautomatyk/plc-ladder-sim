//! Preview, transfer and a new project.

use super::*;

impl TiaService {
    /// Project and CPUs of a running portal, which may ask the user for access.
    pub fn inspect(&self, process: u32, version: u32, stage: &dyn Fn(&str)) -> Outcome<Value> {
        let request = json!({"command": "inspect", "processId": process});
        self.call(version, request, stage)
    }

    fn inventory(&self, target: &CpuRef, stage: &dyn Fn(&str)) -> Outcome<(Inspection, Inventory)> {
        let request = json!({
            "command": "inspect", "processId": target.process_id, "cpu": target.cpu,
        });
        let found = self.call(target.version, request, stage)?;
        let found: Inspection = serde_json::from_value(found).map_err(strange)?;
        let cpu = found.cpus.iter().find_map(|c| c.get("inventory"));
        let inventory = cpu.ok_or_else(|| {
            let message = format!("there is no CPU {} in the project", target.cpu);
            TiaError::new("TARGET_AMBIGUOUS", message)
        })?;
        let inventory = serde_json::from_value(inventory.clone()).map_err(strange)?;
        Ok((found, inventory))
    }

    // -- to TIA Portal ---------------------------------------------------------

    fn prepare(
        &self,
        project: &Project,
        target: &CpuRef,
        stage: &dyn Fn(&str),
    ) -> Outcome<Prepared> {
        let (found, old) = self.inventory(target, stage)?;
        // Without it the plan only knows less: everything is replaced.
        let current = self.pull(target, false, stage).ok();
        Ok(plan(project, target, &found, &old, current.as_ref()))
    }

    pub fn preview(
        &self,
        project: &Project,
        target: &CpuRef,
        stage: &dyn Fn(&str),
    ) -> Outcome<Preview> {
        Ok(self.prepare(project, target, stage)?.preview)
    }

    /// Checks a project without TIA Portal.
    pub fn check(&self, project: &Project) -> Vec<Finding> {
        export(project, &Target::default()).findings.0
    }

    fn write_files(
        &self,
        package: &Package,
        steps: &[Step],
    ) -> Outcome<(PathBuf, Vec<Value>, Vec<Value>)> {
        let folder = work_folder()?;
        let step = |name: &str, tag: bool| {
            let mut all = steps.iter();
            all.find(|s| s.name == name && (s.kind == "tag") == tag)
                .map_or(Action::Create, |s| s.action)
        };
        let mut files = Vec::new();
        for (i, block) in package.blocks.iter().enumerate() {
            let action = step(&block.name, false);
            if action == Action::Keep {
                continue;
            }
            let file = format!("{:04}.xml", i + 1);
            std::fs::write(folder.join(&file), &block.xml).map_err(on_disk)?;
            files.push(json!({
                "name": block.name, "file": file, "replace": action == Action::Replace,
                "group": block.group,
            }));
        }
        let tags = package.tags.iter().map(|t| {
            json!({
                "name": t.name, "type": t.r#type, "address": t.address, "comment": t.comment,
                "accessible": t.accessible, "writable": t.writable, "visible": t.visible,
                "table": t.table, "replace": step(&t.name, true) == Action::Replace,
            })
        });
        Ok((folder, files, tags.collect()))
    }

    /// Does what `preview` said, if nothing has changed since then. Without `keep_old` the
    /// replaced blocks are gone: TIA Portal does not hand out a block that has errors.
    pub fn apply(
        &self,
        project: &Project,
        target: &CpuRef,
        hash: &str,
        save: bool,
        keep_old: bool,
        stage: &dyn Fn(&str),
    ) -> Outcome<Value> {
        let _turn = self.turn()?;
        let prepared = self.prepare(project, target, stage)?;
        if prepared.preview.hash != hash {
            let message = "the project or TIA Portal has changed since the preview";
            return Err(TiaError::new("STALE_PLAN", message));
        }
        if !prepared.preview.ready {
            return Err(TiaError::new("NOT_READY", "the project has errors"));
        }
        let (folder, files, tags) = self.write_files(&prepared.package, &prepared.preview.steps)?;
        let backup = format!("tia-backup/{}", Utc::now().format("%Y%m%d-%H%M%S-%3f"));
        let backup = self.folder(&backup)?;
        let request = json!({
            "command": "import", "processId": target.process_id, "cpu": target.cpu,
            "folder": folder, "backup": keep_old.then_some(&backup), "files": files, "tags": tags, "groups": groups_of(project),
            "culture": prepared.culture, "save": save,
        });
        let result = self.call(target.version, request, stage);
        let _ = std::fs::remove_dir_all(&folder);
        // An empty folder is no backup.
        let kept = std::fs::remove_dir(&backup).is_err();
        let mut result = result?;
        stage("verify");
        let verified = match self.pull(target, false, stage) {
            Ok(back) => compare(project, &back.project),
            Err(e) => json!({"error": e.message}),
        };
        if let Some(fields) = result.as_object_mut() {
            fields.insert("verified".into(), verified);
            fields.insert("backup".into(), json!(kept.then_some(backup)));
        }
        Ok(result)
    }

    /// Makes a project of TIA Portal with this program. It works without a window.
    pub fn create(
        &self,
        project: &Project,
        new: &NewTiaProject,
        stage: &dyn Fn(&str),
    ) -> Outcome<Value> {
        let _turn = self.turn()?;
        let name = new.name.trim();
        let bad = |c: char| c.is_control() || r#"\/:*?"<>|."#.contains(c);
        if name.is_empty() || name.chars().any(bad) || new.folder.trim().is_empty() {
            return Err(TiaError::new(
                "BAD_REQUEST",
                "give a folder and a name of a project",
            ));
        }
        let target = Target {
            version: new.version,
            ..Target::default()
        };
        let package = export(project, &target);
        if package.findings.failed() {
            return Err(TiaError::new("NOT_READY", "the project has errors"));
        }
        let parent = std::path::Path::new(new.folder.trim());
        // A second attempt must not end at the folder of the first one.
        let name = std::iter::once(name.to_string())
            .chain((2..1000).map(|n| format!("{name}_{n}")))
            .find(|name| !parent.join(name).exists())
            .ok_or_else(|| TiaError::new("CONFLICT", "the folder has too many such projects"))?;
        // A new CPU has an empty OB1.
        let main = package.blocks.iter().filter(|b| b.kind == BlockKind::Ob);
        let steps: Vec<Step> = main.map(|b| step(b, Action::Replace, "")).collect();
        let (folder, files, tags) = self.write_files(&package, &steps)?;
        let request = json!({
            "command": "create", "parent": new.folder.trim(), "name": name, "cpu": new.cpu,
            "order": new.order, "folder": folder, "files": files, "tags": tags, "groups": groups_of(project),
            "culture": target.culture,
        });
        let result = self.call(new.version, request, stage);
        let _ = std::fs::remove_dir_all(&folder);
        let path = result.as_ref().ok().and_then(|r| r.get("path")?.as_str());
        *self.created.lock() = path.map(PathBuf::from);
        result
    }

    /// The file of the project that `create` has made. The window never names a path.
    pub fn created(&self) -> Result<PathBuf, String> {
        let path = self.created.lock().clone();
        let path = path.ok_or("no project has been created yet")?;
        let known = path.extension().is_some_and(|e| {
            let e = e.to_string_lossy().to_lowercase();
            e.strip_prefix("ap")
                .is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '_'))
        });
        match known && path.is_file() {
            true => Ok(path),
            false => Err(format!("{} is gone", path.display())),
        }
    }

    /// Puts the window of a TIA Portal into a rectangle: that of a running one, or of
    /// the project that `create` has made, which is then waited for.
    pub fn arrange(
        &self,
        session: Option<(u32, u32)>,
        place: [i32; 4],
        stage: &dyn Fn(&str),
    ) -> Outcome<()> {
        let [x, y, width, height] = place;
        let mut request = json!({
            "command": "arrange", "x": x, "y": y, "width": width, "height": height,
        });
        let (key, value, version) = match session {
            Some((process, version)) => ("processId", json!(process), version),
            None => {
                let path = self.created().map_err(|e| TiaError::new("NO_WINDOW", e))?;
                let ending = path.extension().unwrap_or_default().to_string_lossy();
                let version: String = ending
                    .chars()
                    .filter(char::is_ascii_digit)
                    .take(2)
                    .collect();
                ("project", json!(path), version.parse().unwrap_or_default())
            }
        };
        if let Some(fields) = request.as_object_mut() {
            fields.insert(key.into(), value);
        }
        self.call(version, request, stage).map(drop)
    }
}
