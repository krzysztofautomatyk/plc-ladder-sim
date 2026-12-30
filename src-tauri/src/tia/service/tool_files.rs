//! Files that the tools of TIA Portal make.

use super::*;

/// A file that the worker has left in its folder.
#[derive(Debug, Deserialize)]
pub(super) struct ToolFile {
    pub(super) what: String,
    #[serde(default)]
    pub(super) cpu: String,
    pub(super) file: String,
}
impl ToolFile {
    /// With the time, so that nothing that is there already is overwritten.
    pub(super) fn name(&self, project: &str, time: &impl std::fmt::Display) -> String {
        let good = |text: &str| -> String {
            let one = |c: char| match c {
                c if c.is_alphanumeric() || "-_ .".contains(c) => c,
                _ => '_',
            };
            text.chars().map(one).take(60).collect()
        };
        let ending = Path::new(&self.file).extension().unwrap_or_default();
        let about = match self.cpu.as_str() {
            "" => self.what.clone(),
            cpu => format!("{} {}", self.what, good(cpu)),
        };
        let ending = ending.to_string_lossy();
        format!("{} {about} {time}.{ending}", good(project))
    }
}

/// The first sheet with content of a workbook that TIA Portal has written.
pub(super) fn workbook(path: &Path, key: &str, now: &str) -> Result<Table, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let sheets = crate::xlsx::read(&data)?;
    let mut table = Table {
        key: key.into(),
        made_at: now.into(),
        ..Table::default()
    };
    for sheet in sheets {
        let mut rows = sheet.rows.into_iter().filter(|r| !r.is_empty());
        let Some(head) = rows.next() else { continue };
        if table.head.is_empty() {
            table.head = head;
        } else if table.head != head {
            continue;
        }
        table.rows.extend(rows);
    }
    // One column for each language and extra text, most of them empty in every project.
    let used = |c: &usize| {
        let mut cells = table.rows.iter().filter_map(|r| r.get(*c));
        cells.any(|t| !t.trim().is_empty())
    };
    let columns: Vec<usize> = (0..table.head.len()).filter(used).collect();
    if !table.rows.is_empty() {
        for row in std::iter::once(&mut table.head).chain(&mut table.rows) {
            let cell = |c: &usize| row.get(*c).cloned().unwrap_or_default();
            *row = columns.iter().map(cell).collect();
        }
    }
    Ok(table)
}

/// Alarms came from a file of the user and not from TIA Portal, so a new reading keeps them.
pub(super) fn keep_alarms(before: &Mirror, found: &mut Mirror) {
    let mut next = found.items().map(|i| i.id).max().unwrap_or_default() + 1;
    for panel in &mut found.panels {
        let old = before.panels.iter().find(|p| p.name == panel.name);
        let alarms = old.into_iter().flat_map(|p| &p.items);
        for item in alarms.filter(|i| i.kind == "alarms") {
            if !panel.items.iter().any(|i| i.kind == "alarms") {
                panel.items.push(Item {
                    id: next,
                    ..item.clone()
                });
                next += 1;
            }
        }
    }
}

/// The GSD files that the devices need, from the project or from the installed ones.
pub(super) fn gsd_files(mirror: &Mirror) -> Vec<Gsd> {
    let names = pictures::used(&mirror.devices);
    // The path can come from a project file of somebody else. Looking at a share would sign the
    // user in there.
    let project = Path::new(&mirror.path);
    let project = project.parent().filter(|p| crate::files::on_a_drive(p));
    let mut folders = Vec::new();
    for tia in bridge::installations() {
        let data = bridge::data_of_all();
        let own = data.map(|d| {
            d.join(r"Siemens\Automation")
                .join(format!("Portal V{}", tia.version))
                .join("data")
        });
        let portal = tia.portal().map(|p| p.join("Data"));
        let both = own.into_iter().chain(portal);
        folders.extend(both.map(|d| d.join("XDD").join("GSD")));
    }
    pictures::collect(&names, project, &folders)
}

/// The version of TIA Portal that a project file belongs to: `.ap19` or `.ap15_1`.
pub(super) fn version_of(path: &Path) -> Outcome<u32> {
    let bad = || {
        TiaError::new(
            "BAD_REQUEST",
            "this is no project file of TIA Portal (.apNN)",
        )
    };
    let ending = path.extension().ok_or_else(bad)?.to_string_lossy();
    let ending = ending.to_lowercase();
    let digits: String = ending
        .strip_prefix("ap")
        .ok_or_else(bad)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let version = digits.parse().map_err(|_| bad())?;
    match path.is_file() {
        true => Ok(version),
        false => Err(TiaError::new("PROJECT_CLOSED", "there is no such file")),
    }
}

/// A new folder for the files of one transfer. In the temporary files of the user and
/// not beside the data of the application: Windows can hide those from TIA Portal when
/// the application runs in a package.
/// A file of the worker in its folder.
pub(super) fn read_file(folder: &Path, file: &str) -> Result<String, String> {
    // Only names that the worker makes: digits and `.xml`.
    let digits = file.trim_end_matches(".xml");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("a strange name of a file".into());
    }
    std::fs::read_to_string(folder.join(file)).map_err(|e| e.to_string())
}

pub(super) fn work_folder() -> Outcome<PathBuf> {
    let name = format!("plc-ladder-sim-tia-{}", uuid::Uuid::new_v4());
    let folder = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&folder).map_err(on_disk)?;
    Ok(folder)
}
