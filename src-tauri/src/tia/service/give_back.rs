//! The way back of an import: blocks that were changed here go into the open project of
//! TIA Portal. Each one is written on top of what TIA Portal has at that moment, and the
//! same steps as in a transfer apply: look, preview, consent, import, read back.

use super::*;
use crate::tia::write::{self, Around, Samples};
use std::cell::RefCell;
use std::collections::HashMap;

/// What TIA Portal has now of the chosen blocks.
pub(super) struct Live {
    pub(super) mirror: Mirror,
    pub(super) culture: String,
    /// The files by kind and name.
    pub(super) files: HashMap<(String, String), String>,
}

/// A block on its way.
pub(super) struct Sent {
    pub(super) item: Item,
    pub(super) action: Action,
    pub(super) xml: String,
}

pub(super) struct Draught {
    pub(super) preview: Preview,
    pub(super) blocks: Vec<Sent>,
}

#[derive(Debug, Serialize)]
pub struct GivenBack {
    pub result: Value,
    pub archived: Archived,
}

fn key_of(kind: &str, name: &str) -> (String, String) {
    (kind.to_string(), name.to_lowercase())
}

/// The answer of the worker with its files, which are gone when the folder is.
pub(super) fn live_of(answer: &Value, read: &dyn Fn(&str) -> Result<String, String>) -> Live {
    let texts: RefCell<HashMap<String, String>> = RefCell::default();
    let keep = |file: &str| {
        let text = read(file)?;
        texts.borrow_mut().insert(file.into(), text.clone());
        Ok(text)
    };
    let mirror = mirror::build(answer, None, &keep, &|_| {});
    let mut texts = texts.into_inner();
    let mut files = HashMap::new();
    let list = |v: &Value, key: &str| -> Vec<Value> {
        let list = v.get(key).and_then(Value::as_array);
        list.cloned().unwrap_or_default()
    };
    for cpu in list(answer, "cpus") {
        let owner = cpu.get("name").and_then(Value::as_str).unwrap_or_default();
        for entry in list(&cpu, "entries") {
            let text = |key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default();
            if let Some(xml) = texts.remove(text("file")) {
                let kind = format!("{owner}|{}", text("kind"));
                files.insert(key_of(&kind, text("name")), xml);
            }
        }
    }
    let culture = answer.get("culture").and_then(Value::as_str);
    Live {
        culture: culture.filter(|c| !c.is_empty()).unwrap_or("en-US").into(),
        mirror,
        files,
    }
}

/// The networks that are different, for the plan.
fn changed_networks(new: &Item, old: &Item) -> String {
    let nets = |i: &Item| {
        let body = i.body.as_ref();
        body.map(|b| b.networks.clone()).unwrap_or_default()
    };
    let (new, old) = (nets(new), nets(old));
    let count = new.len().max(old.len());
    let list = (0..count).filter(|i| new.get(*i) != old.get(*i));
    let list: Vec<String> = list.map(|i| (i + 1).to_string()).collect();
    match list.is_empty() {
        true => String::new(),
        false => format!("Network {}", list.join(", ")),
    }
}

/// Called blocks, their instances and data types first.
fn in_order(blocks: Vec<Sent>) -> Vec<Sent> {
    fn visit(at: usize, needs: &[Vec<usize>], seen: &mut Vec<usize>, out: &mut Vec<usize>) {
        if seen.contains(&at) {
            return;
        }
        seen.push(at);
        for need in needs.get(at).into_iter().flatten() {
            visit(*need, needs, seen, out);
        }
        out.push(at);
    }
    let needs: Vec<Vec<usize>> = blocks
        .iter()
        .map(|b| {
            let others = blocks.iter().enumerate();
            let used = others.filter(|(_, o)| o.item.name != b.item.name && uses(&b.xml, &o.item));
            used.map(|(i, _)| i).collect()
        })
        .collect();
    let (mut seen, mut order) = (Vec::new(), Vec::new());
    (0..blocks.len()).for_each(|i| visit(i, &needs, &mut seen, &mut order));
    let mut blocks: Vec<Option<Sent>> = blocks.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|i| blocks.get_mut(i)?.take())
        .collect()
}

/// Whether the file of a block names another object.
fn uses(xml: &str, item: &Item) -> bool {
    let name = crate::tia::xml::escape(&item.name);
    [
        format!("<CallInfo Name=\"{name}\""),
        format!("Scope=\"GlobalVariable\"><Symbol><Component Name=\"{name}\""),
        format!("<Component Name=\"{name}\""),
        format!("&quot;{name}&quot;"),
        format!("<InstanceOfName>{name}</InstanceOfName>"),
    ]
    .iter()
    .any(|sign| xml.contains(sign))
}

/// The patterns that the blocks of this CPU give, always in the same order.
fn samples_of(target: &CpuRef, live: &Live) -> Samples {
    let owner = format!("{}|", target.cpu);
    let files = live.files.iter();
    let mut own: Vec<_> = files
        .filter(|((kind, _), _)| kind.starts_with(&owner))
        .collect();
    own.sort();
    Samples::of(own.into_iter().map(|(_, xml)| xml.as_str()))
}

/// What would happen with the chosen blocks. Nothing is asked of TIA Portal here.
pub(super) fn draught(
    here: &Mirror,
    chosen: &[usize],
    target: &CpuRef,
    live: &Live,
) -> Outcome<Draught> {
    let missing = |side: &str| {
        let message = format!("{side} has no CPU {}", target.cpu);
        TiaError::new("TARGET_AMBIGUOUS", message)
    };
    let own = here.cpus.iter().find(|c| c.name == target.cpu);
    let own = own.ok_or_else(|| missing("the import"))?;
    let there = live.mirror.cpus.iter().find(|c| c.name == target.cpu);
    let there = there.ok_or_else(|| missing("the project in TIA Portal"))?;
    let samples = samples_of(target, live);
    let around = Around {
        version: target.version,
        culture: &live.culture,
        items: &own.items,
        samples: &samples,
    };
    let mut findings = Findings::default();
    if here.name != live.mirror.name {
        let message = format!(
            "the import came from the project „{}”; make sure that this is a copy of it",
            here.name
        );
        findings.add(Level::Warning, &live.mirror.name, message);
    }
    let mut hash = Sha256::new();
    hash.update(format!("{target:?}{}", live.mirror.name));
    let mut blocks = Vec::new();
    let mut steps: Vec<(String, Step)> = Vec::new();
    for item in own.items.iter().filter(|i| chosen.contains(&i.id)) {
        let mut wrong = |message: &str| findings.add(Level::Error, &item.name, message);
        if !item.edited {
            continue;
        }
        let named = |i: &&Item| i.name.eq_ignore_ascii_case(&item.name);
        // Blocks and data types share their names.
        let kinds = ["block", "system", "type"];
        let now = there
            .items
            .iter()
            .filter(|i| kinds.contains(&i.kind.as_str()))
            .find(named);
        let body = item.body.clone().unwrap_or_default();
        let same = now.and_then(|n| n.body.as_ref());
        let same = same.is_some_and(|b| write::same(&body, b, &around));
        match (now, &item.original) {
            (Some(now), _) if (&now.kind, &now.class) != (&item.kind, &item.class) => {
                wrong("in TIA Portal this name belongs to another kind of object");
                continue;
            }
            (Some(now), _) if now.protected => {
                wrong("is protected in TIA Portal and cannot be replaced");
                continue;
            }
            (Some(now), _) if now.body.is_none() => {
                let why = match now.error.as_str() {
                    "" => "no reason was given",
                    why => why,
                };
                wrong(&format!(
                    "TIA Portal does not hand this block out; compile it there first ({why})"
                ));
                continue;
            }
            (Some(_), None) if !same => {
                wrong("a block with this name was made in TIA Portal in the meantime; rename one");
                continue;
            }
            (None, Some(_)) => {
                wrong("was deleted in TIA Portal after the import");
                continue;
            }
            (Some(now), Some(old)) if !same && now.stamp != item.stamp => {
                let there = now.body.as_ref();
                if there.is_some_and(|b| !write::same(old, b, &around)) {
                    findings.add(
                        Level::Warning,
                        &item.name,
                        "was changed in TIA Portal after the import; that change is replaced and \
                         stays only in the backup",
                    );
                }
            }
            _ => {}
        }
        let kind = format!("{}|{}", target.cpu, item.kind);
        let old = live.files.get(&key_of(&kind, &item.name));
        let action = match now {
            _ if same => Action::Keep,
            Some(_) => Action::Replace,
            None => Action::Create,
        };
        let xml = if same {
            String::new()
        } else {
            match write::block(item, old.map(String::as_str), &around) {
                Ok(xml) => xml,
                Err(all) => {
                    all.into_iter()
                        .for_each(|e| findings.add(Level::Error, &item.name, e));
                    continue;
                }
            }
        };
        let states = json!([item.name, action, body, now.map(|n| (&n.stamp, &n.body))]);
        hash.update(states.to_string());
        let detail = now.map(|now| changed_networks(item, now));
        let step = Step {
            name: item.name.clone(),
            kind: mirror::short(&item.class).to_string(),
            action,
            detail: detail.filter(|_| !same).unwrap_or_default(),
        };
        steps.push((item.name.clone(), step));
        blocks.push(Sent {
            item: item.clone(),
            action,
            xml,
        });
    }
    // What was made here and is needed has to come along.
    for item in own.items.iter().filter(|i| i.edited) {
        let coming = blocks.iter().any(|b| b.item.id == item.id);
        let known = item.original.is_some() || coming;
        for block in blocks.iter().filter(|b| !known && uses(&b.xml, item)) {
            let message = match item.kind.as_str() {
                "type" => format!(
                    "uses the data type {}, which TIA Portal does not have; take it there first \
                     with „Source for TIA”",
                    item.name
                ),
                _ => format!("uses {}, which was made here; choose it as well", item.name),
            };
            findings.add(Level::Error, &block.item.name, message);
        }
    }
    let blocks = in_order(blocks);
    let steps = blocks.iter().filter_map(|b| {
        let found = steps.iter().find(|(name, _)| *name == b.item.name);
        found.map(|(_, step)| step.clone())
    });
    let steps = steps.collect();
    findings.0.sort_by_key(|f| f.level);
    Ok(Draught {
        preview: Preview {
            hash: hex::encode(hash.finalize()),
            project: live.mirror.name.clone(),
            tia: String::new(),
            steps,
            ready: !findings.failed(),
            findings: findings.0,
        },
        blocks,
    })
}

/// Takes over what TIA Portal has after the import, and says what is not as it was sent.
pub(super) fn settle(here: &mut Mirror, target: &CpuRef, sent: &[Sent], live: &Live) -> Value {
    let there = live.mirror.cpus.iter().find(|c| c.name == target.cpu);
    let Some(own) = here.cpus.iter_mut().find(|c| c.name == target.cpu) else {
        return json!({"error": "the CPU is gone"});
    };
    let all = own.items.clone();
    let around = Around {
        version: target.version,
        culture: &live.culture,
        items: &all,
        samples: &Samples::default(),
    };
    let (mut equal, mut different) = (0, Vec::new());
    for block in sent {
        let there = there.into_iter().flat_map(|c| &c.items);
        let now = there
            .into_iter()
            .find(|i| i.kind == block.item.kind && i.name.eq_ignore_ascii_case(&block.item.name));
        let body = block.item.body.clone().unwrap_or_default();
        let back = now.and_then(|n| n.body.as_ref());
        match back {
            Some(back) if write::same(&body, back, &around) => equal += body.networks.len().max(1),
            _ => different.push(block.item.name.clone()),
        }
        let (Some(now), Some(item)) = (now, own.items.iter_mut().find(|i| i.id == block.item.id))
        else {
            continue;
        };
        item.stamp.clone_from(&now.stamp);
        item.number = now.number;
        item.group.clone_from(&now.group);
        // A block with errors is there, but TIA Portal does not hand it out.
        let back = back.cloned().unwrap_or(body);
        // What was changed here during the transfer has not been sent.
        if item.body == block.item.body {
            item.body = Some(back);
            item.edited = false;
            item.original = None;
        } else {
            item.original = Some(Box::new(back));
        }
    }
    json!({"equal": equal, "different": different})
}

impl TiaService {
    /// Reads the chosen blocks from TIA Portal, and the others only when they have changed.
    fn live(
        &self,
        here: &Mirror,
        chosen: &[usize],
        target: &CpuRef,
        stage: &dyn Fn(&str),
    ) -> Outcome<Live> {
        let mut known = Vec::new();
        for cpu in &here.cpus {
            for item in &cpu.items {
                if !item.stamp.is_empty() && !chosen.contains(&item.id) {
                    let key = mirror::stamp_key(&cpu.name, item);
                    known.push(json!({"key": key, "stamp": item.stamp}));
                }
            }
        }
        let folder = work_folder()?;
        *self.reading.lock() = Some(folder.clone());
        let request = json!({
            "command": "everything", "processId": target.process_id, "path": "", "folder": folder,
            "compile": false, "hardware": false, "drives": false, "hmi": false, "known": known,
        });
        let answer = self.call(target.version, request, stage);
        *self.reading.lock() = None;
        let read = |file: &str| read_file(&folder, file);
        let live = answer.map(|answer| live_of(&answer, &read));
        let _ = std::fs::remove_dir_all(&folder);
        live
    }

    /// What would happen with these blocks of an import. Changes nothing.
    pub fn plan_blocks(
        &self,
        id: &str,
        chosen: &[usize],
        target: &CpuRef,
        stage: &dyn Fn(&str),
    ) -> Outcome<Preview> {
        let _turn = self.turn()?;
        let here = self.mirrored(&self.newest(id))?;
        let live = self.live(&here, chosen, target, stage)?;
        Ok(draught(&here, chosen, target, &live)?.preview)
    }

    /// Does what `plan_blocks` said, if nothing has changed since then.
    #[allow(clippy::too_many_arguments)]
    pub fn send_blocks(
        &self,
        id: &str,
        chosen: &[usize],
        target: &CpuRef,
        hash: &str,
        save: bool,
        keep_old: bool,
        stage: &dyn Fn(&str),
    ) -> Outcome<GivenBack> {
        let _turn = self.turn()?;
        self.nothing_offered(id)?;
        let id = self.newest(id);
        let here = self.mirrored(&id)?;
        let live = self.live(&here, chosen, target, stage)?;
        let plan = draught(&here, chosen, target, &live)?;
        if plan.preview.hash != hash {
            let message = "the blocks or TIA Portal have changed since the preview";
            return Err(TiaError::new("STALE_PLAN", message));
        }
        let Some(first) = plan.blocks.first().filter(|_| plan.preview.ready) else {
            return Err(TiaError::new("NOT_READY", "the blocks have errors"));
        };
        let first = first.item.id;
        let folder = work_folder()?;
        let mut files = Vec::new();
        for (i, block) in plan.blocks.iter().enumerate() {
            if block.action == Action::Keep {
                continue;
            }
            let file = format!("{:04}.xml", i + 1);
            std::fs::write(folder.join(&file), &block.xml).map_err(on_disk)?;
            files.push(json!({
                "name": block.item.name, "file": file, "group": block.item.group,
                "replace": block.action == Action::Replace,
            }));
        }
        let mut result = json!({
            "objects": [], "errors": 0, "warnings": 0, "messages": [], "saved": false,
            "project": plan.preview.project, "cpu": target.cpu,
        });
        let mut backup = None;
        if !files.is_empty() {
            let name = format!("tia-backup/{}", Stamp::now().utc("%Y%m%d-%H%M%S-%3f"));
            let place = self.folder(&name)?;
            let request = json!({
                "command": "import", "processId": target.process_id, "cpu": target.cpu,
                "folder": folder, "backup": keep_old.then_some(&place), "files": files,
                "tags": [], "groups": [], "culture": live.culture, "save": save,
            });
            let answer = self.call(target.version, request, stage);
            // An empty folder is no backup.
            backup = std::fs::remove_dir(&place).is_err().then_some(place);
            let _ = std::fs::remove_dir_all(&folder);
            result = answer?;
        }
        let _ = std::fs::remove_dir_all(&folder);
        stage("verify");
        let mut verified = json!({});
        // The import has happened: from here on nothing may hide that behind an error.
        let back = self.live(&here, chosen, target, stage);
        let (archived, _) = self.changed(&id, false, |m| {
            verified = match &back {
                Ok(back) => settle(m, target, &plan.blocks, back),
                Err(e) => json!({"error": e.message}),
            };
            Ok(first)
        })?;
        if let Some(fields) = result.as_object_mut() {
            fields.insert("verified".into(), verified);
            fields.insert("backup".into(), json!(backup));
        }
        Ok(GivenBack { result, archived })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
