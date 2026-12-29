//! What is new, changed or gone since the import before.

use super::*;

/// What a new import has changed, by the names of the objects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Changes {
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
}

pub fn changes(before: &Mirror, after: &Mirror) -> Changes {
    let all = |m: &Mirror| -> BTreeMap<String, (String, Option<Body>)> {
        let mut out = BTreeMap::new();
        for cpu in &m.cpus {
            for item in cpu.items.iter().filter(|i| i.kind != "system") {
                let label = match item.number {
                    0 => item.name.clone(),
                    n => format!("{} [{}{n}]", item.name, short(&item.class)),
                };
                out.insert(stamp_key(&cpu.name, item), (label, item.body.clone()));
            }
        }
        out
    };
    let (old, new) = (all(before), all(after));
    let mut out = Changes::default();
    for (key, (label, body)) in &new {
        match old.get(key) {
            None => out.added.push(label.clone()),
            Some((_, was)) if was != body => out.changed.push(label.clone()),
            Some(_) => {}
        }
    }
    let gone = old.iter().filter(|(key, _)| !new.contains_key(*key));
    out.removed = gone.map(|(_, (label, _))| label.clone()).collect();
    out
}

/// `DB` for every kind of data block.
pub fn short(class: &str) -> &str {
    if class.ends_with("DB") {
        "DB"
    } else {
        class
    }
}
