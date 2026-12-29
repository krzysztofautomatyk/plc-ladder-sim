//! The steps of a transfer, before it happens.

use super::*;
use crate::plc::compiler::NumType;

// ---------------------------------------------------------------------------
// The plan
// ---------------------------------------------------------------------------

pub(super) fn step(block: &Block, action: Action, detail: &str) -> Step {
    let kind = serde_json::to_value(block.kind).unwrap_or_default();
    Step {
        name: block.name.clone(),
        kind: kind.as_str().unwrap_or_default().to_string(),
        action,
        detail: detail.to_string(),
    }
}

pub(super) fn plan(
    project: &Project,
    cpu: &CpuRef,
    found: &Inspection,
    old: &Inventory,
    current: Option<&Imported>,
) -> Prepared {
    let mut project = project.clone();
    // OB1 can have any name in TIA Portal.
    let main = old.blocks.iter().find(|b| b.kind == "OB" && b.number == 1);
    if let Some(name) = main.map(|b| b.name.clone()) {
        let mut units = project.programs.iter_mut();
        if let Some(unit) = units.find(|u| u.kind == UnitKind::Main) {
            unit.name = name;
        }
    }
    let class = |kind: &str| match kind {
        "FC" => Some("FC"),
        kind if kind.ends_with("DB") => Some("DB"),
        _ => None,
    };
    let numbers = old.blocks.iter();
    let target = Target {
        version: cpu.version,
        culture: match found.culture.as_str() {
            "" => "en-US".into(),
            culture => culture.into(),
        },
        numbers: numbers
            .filter_map(|b| Some((class(&b.kind)?, b.number, b.name.clone())))
            .collect(),
    };
    let mut package = export(&project, &target);
    if let Some(current) = current {
        sync::keep_values(&mut package, current);
    }
    let same_there = current.map(|c| sync::already_there(&project, &package, c));
    let same_there = same_there.unwrap_or_default();
    let mut steps = Vec::new();
    for block in &package.blocks {
        let there = old.blocks.iter().find(|b| same(&b.name, &block.name));
        let expected = match block.kind {
            BlockKind::Ob => "OB",
            BlockKind::Fc => "FC",
            BlockKind::Db => "GlobalDB",
            BlockKind::Instance => "InstanceDB",
        };
        let action = match there {
            None => Action::Create,
            Some(_) if block.kind == BlockKind::Instance => Action::Keep,
            Some(_) if same_there.contains(&block.name.to_lowercase()) => Action::Keep,
            Some(_) => Action::Replace,
        };
        if let Some(there) = there {
            if there.kind != expected {
                let message = format!("is a {} in TIA Portal, not a {expected}", there.kind);
                package.findings.add(Level::Error, &block.name, message);
            }
            if there.protected {
                let message = "is protected in TIA Portal and cannot be replaced";
                package.findings.add(Level::Error, &block.name, message);
            }
        }
        steps.push(step(block, action, ""));
    }
    for tag in &package.tags {
        steps.push(tag_step(tag, old));
    }
    let mut findings = std::mem::take(&mut package.findings.0);
    findings.sort_by_key(|f| f.level);
    let mut hash = Sha256::new();
    hash.update(format!(
        "{cpu:?}{}{steps:?}{:?}",
        found.project, package.tags
    ));
    for block in &package.blocks {
        hash.update(&block.xml);
    }
    let tia = current.map(|c| sync::fingerprint(&c.project));
    let tia = tia.unwrap_or_default();
    hash.update(&tia);
    Prepared {
        preview: Preview {
            hash: hex::encode(hash.finalize()),
            project: found.project.clone(),
            tia,
            steps,
            ready: !findings.iter().any(|f| f.level == Level::Error),
            findings,
        },
        package,
        culture: target.culture,
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn tag_step(tag: &TagOut, old: &Inventory) -> Step {
    let there = old.tables.iter().flat_map(|t| &t.tags);
    let there = there.into_iter().find(|t| same(&t.name, &tag.name));
    let (action, detail) = match there {
        None => (Action::Create, tag.address.clone()),
        Some(t)
            if same(&t.address, &tag.address)
                && same(&t.r#type, tag.r#type)
                && (t.accessible, t.writable, t.visible)
                    == (tag.accessible, tag.writable, tag.visible) =>
        {
            (Action::Keep, tag.address.clone())
        }
        Some(t) => (
            Action::Replace,
            format!(
                "{} {} → {} {}",
                t.address, t.r#type, tag.address, tag.r#type
            ),
        ),
    };
    Step {
        name: tag.name.clone(),
        kind: "tag".into(),
        action,
        detail,
    }
}

// ---------------------------------------------------------------------------
// Reading back
// ---------------------------------------------------------------------------

/// The networks of a program as text, with every address in one notation. The `Q`
/// output of a block is a coil behind it, as TIA Portal has it.
pub fn networks(unit: &Unit) -> Vec<String> {
    fn plain(list: &[LadderElement]) -> Vec<LadderElement> {
        use LadderElement as E;
        let mut out = Vec::new();
        for e in list {
            let mut e = e.clone();
            let done = match &mut e {
                E::Ton { done_address, .. }
                | E::Tof { done_address, .. }
                | E::Tp { done_address, .. }
                | E::Rto { done_address, .. }
                | E::Ctud { done_address, .. }
                | E::Ctu { done_address, .. }
                | E::Ctd { done_address, .. } => done_address.take(),
                // The type of a box follows the tags on both sides; a program from
                // before the editor had INT must not look different for it.
                E::Math { data_type, .. }
                | E::Move { data_type, .. }
                | E::Compare { data_type, .. }
                    if *data_type == NumType::Int =>
                {
                    *data_type = NumType::Word;
                    None
                }
                E::ParallelGroup { branches, .. } => {
                    branches.iter_mut().for_each(|b| *b = plain(b));
                    None
                }
                E::Wire { .. } => continue,
                _ => None,
            };
            out.push(e);
            out.extend(done.map(|address| E::Coil {
                id: String::new(),
                address,
            }));
        }
        out
    }
    let name = |a: &Address| Some(format_siemens(a));
    let kept = |rung: &&Rung| {
        let key = format!("{}{}", keys::NETWORK, rung.id);
        rung.enabled || unit.program.metadata.contains_key(&key)
    };
    let rungs = unit.program.rungs.iter().filter(kept);
    rungs
        .map(|rung| {
            if !rung.enabled {
                return "(kept from TIA Portal)".to_string();
            }
            let mut rung = rung.clone();
            rung.elements = plain(&rung.elements);
            rung.or_branches = rung.or_branches.iter().map(|b| plain(b)).collect();
            if rung.or_branches.len() == 1 {
                // One branch is no group.
                rung.elements.splice(0..0, rung.or_branches.remove(0));
            }
            format_rung(&rung, &name)
        })
        .collect()
}

/// Whether TIA Portal now has the networks that were sent. Members of data blocks
/// may come back at other addresses, so names are compared where there is one.
pub fn compare(sent: &Project, back: &Project) -> Value {
    let named = |project: &Project, unit: &Unit| -> Vec<String> {
        let names: BTreeMap<String, String> = project
            .tags
            .iter()
            .map(|t| {
                let a = Address {
                    area: t.area,
                    index: t.index,
                    bit: None,
                    high: None,
                };
                (format_siemens(&a), t.name.to_lowercase())
            })
            .collect();
        let replace = |word: &str| names.get(word).cloned().unwrap_or_else(|| word.to_string());
        let end = |c: char| c == ' ' || c == ',' || c == ')' || c == '(' || c == '!';
        let all = networks(unit).into_iter();
        all.map(|text| {
            let parts = text.split_inclusive(end).map(|part| {
                let word = part.trim_end_matches(end);
                part.replacen(word, &replace(word), usize::from(!word.is_empty()))
            });
            parts.collect()
        })
        .collect()
    };
    let (mut equal, mut different) = (0, Vec::new());
    for unit in &sent.programs {
        let other = back.programs.iter().find(|u| {
            (u.kind == UnitKind::Main && unit.kind == UnitKind::Main) || same(&u.name, &unit.name)
        });
        let ours = named(sent, unit);
        let theirs = other.map(|u| named(back, u)).unwrap_or_default();
        for i in 0..ours.len().max(theirs.len()) {
            if ours.get(i) == theirs.get(i) {
                equal += 1;
            } else {
                different.push(format!("{}, network {}", unit.name, i + 1));
            }
        }
    }
    json!({"equal": equal, "different": different})
}
