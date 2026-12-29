//! From the answer of the bridge to a project.

use super::*;

/// The data of the drives is read only on demand, so a reading without it keeps the old one.
pub(super) fn keep_drives(old: &Value, new: &mut Value) {
    let (Some(old), Some(new)) = (old.as_array(), new.as_array_mut()) else {
        return;
    };
    for item in new.iter_mut() {
        let same = |o: &&Value| {
            let keys = ["name", "position", "type"];
            keys.iter().all(|key| o.get(key) == item.get(key))
        };
        let Some(was) = old.iter().find(same) else {
            continue;
        };
        if let Some(inner) = was.get("items") {
            if let Some(items) = item.get_mut("items") {
                keep_drives(inner, items);
            }
        }
        if let (Some(drive), Some(item)) = (was.get("drive"), item.as_object_mut()) {
            item.entry("drive").or_insert_with(|| drive.clone());
        }
    }
}

/// The name under which the stamp of an object is told to the worker.
pub fn stamp_key(owner: &str, item: &Item) -> String {
    format!("{owner}|{}|{}", item.kind, item.name)
}

/// Builds the mirror from the answer of the worker. `read` gives the text of a file, and
/// what the worker has found unchanged comes from the import `before`.
pub fn build(
    answer: &Value,
    before: Option<&Mirror>,
    read: &dyn Fn(&str) -> Result<String, String>,
    stage: &dyn Fn(&str),
) -> Mirror {
    let culture = text_at(answer, "culture");
    let mut old: HashMap<String, &Item> = HashMap::new();
    for cpu in before.iter().flat_map(|m| &m.cpus) {
        old.extend(cpu.items.iter().map(|i| (stamp_key(&cpu.name, i), i)));
    }
    let mut id = 0;
    let mut items_of = |owner: &str, entries: Vec<Value>| -> Vec<Item> {
        let mut items = Vec::new();
        for entry in entries {
            id += 1;
            let mut item = Item {
                id,
                kind: text_at(&entry, "kind"),
                name: text_at(&entry, "name"),
                group: text_at(&entry, "group"),
                class: text_at(&entry, "class"),
                number: entry
                    .get("number")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or_default(),
                language: text_at(&entry, "language"),
                protected: entry.get("protected") == Some(&Value::Bool(true)),
                error: text_at(&entry, "error"),
                stamp: text_at(&entry, "stamp"),
                ..Item::default()
            };
            let file = text_at(&entry, "file");
            if entry.get("same") == Some(&Value::Bool(true)) {
                if let Some(known) = old.get(&stamp_key(owner, &item)) {
                    // What was changed here stays until TIA Portal has something newer.
                    item.body = known.body.clone();
                    item.original = known.original.clone();
                    item.edited = known.edited;
                    item.error = known.error.clone();
                }
            } else if !file.is_empty() {
                let found = read(&file).and_then(|xml| match item.kind.as_str() {
                    "screen" | "template" | "popup" | "hmitags" | "connection" | "textlist" => {
                        crate::tia::panel::body(&xml, &culture)
                    }
                    _ => body(&xml, &culture),
                });
                match found {
                    Ok(body) => item.body = Some(body),
                    Err(e) => item.error = e,
                }
            }
            items.push(item);
        }
        items
    };
    stage("read");
    let mut cpus = Vec::new();
    for cpu in list_at(answer, "cpus") {
        let name = text_at(&cpu, "name");
        cpus.push(MirrorCpu {
            items: items_of(&name, list_at(&cpu, "entries")),
            name,
            r#type: text_at(&cpu, "type"),
            order: text_at(&cpu, "order"),
            messages: cpu.get("messages").cloned().unwrap_or_default(),
        });
    }
    let mut panels = Vec::new();
    for panel in list_at(answer, "panels") {
        let name = text_at(&panel, "name");
        panels.push(Panel {
            items: items_of(&name, list_at(&panel, "entries")),
            name,
            device: text_at(&panel, "device"),
        });
    }
    // Blocks that were made here are known to nobody else.
    for cpu in &mut cpus {
        let old = before.and_then(|m| m.cpus.iter().find(|c| c.name == cpu.name));
        let made = old.into_iter().flat_map(|c| &c.items);
        for item in made.filter(|i| i.edited && i.original.is_none()) {
            if !cpu
                .items
                .iter()
                .any(|i| i.name.eq_ignore_ascii_case(&item.name))
            {
                id += 1;
                cpu.items.push(Item { id, ..item.clone() });
            }
        }
    }
    let mut languages = vec![culture];
    for language in list_at(answer, "languages") {
        let language = language.as_str().unwrap_or_default().to_string();
        if !language.is_empty() && !languages.contains(&language) {
            languages.push(language);
        }
    }
    // Without a new reading of the devices those from before stay.
    let hardware = answer.get("hardware") != Some(&Value::Bool(false));
    let devices = match before {
        Some(old) if !hardware => old.devices.clone(),
        old => {
            let mut devices = answer.get("devices").cloned().unwrap_or_default();
            if let Some(old) = old {
                keep_drives(&old.devices, &mut devices);
            }
            devices
        }
    };
    if let Some(old) = before.filter(|_| panels.is_empty()) {
        panels = old.panels.clone();
        for item in panels.iter_mut().flat_map(|p| &mut p.items) {
            id += 1;
            item.id = id;
        }
    }
    Mirror {
        format: FORMAT,
        name: text_at(answer, "project"),
        path: text_at(answer, "path"),
        read_at: String::new(),
        subnets: answer.get("subnets").cloned().unwrap_or_default(),
        devices,
        cpus,
        panels,
        languages,
        // They tell the state of their own time, which stands beside them.
        tables: before.map(|m| m.tables.clone()).unwrap_or_default(),
        gsd: Vec::new(),
    }
}
