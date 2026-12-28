//! Start values of data blocks, changed by the name of the variable. The result is built
//! and read back, so that a value either arrives in the simulated CPU or is refused.

use super::mirror::{Draft, Item, Member, Mirror};
use crate::s7::build::build;
use crate::s7::exec::Cpu;
use crate::s7::find;
use crate::s7::ir::Program;
use crate::s7::scl::{Ex, Parser, Path, Root, Seg};
use crate::s7::types::Ty;
use crate::s7::value;
use serde::Serialize;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub name: String,
    pub before: String,
    pub after: String,
}

fn index_of(all: &[Ex]) -> Option<String> {
    let one = |e: &Ex| match e {
        Ex::Lit(text) => Some(text.clone()),
        _ => None,
    };
    Some(all.iter().map(one).collect::<Option<Vec<_>>>()?.join(","))
}

/// Puts the value where TIA Portal keeps it: at the member, or in the list of elements of
/// the array that it is in. `kind` tells the type of a place along the way.
fn put(
    members: &mut Vec<Member>,
    segs: &[Seg],
    depth: usize,
    kind: &dyn Fn(usize) -> Option<String>,
    text: &str,
) -> Option<()> {
    let Some(Seg::Field(name)) = segs.get(depth) else {
        return None;
    };
    let found = members
        .iter()
        .position(|m| m.name.eq_ignore_ascii_case(name));
    let at = match found {
        Some(at) => at,
        // Of a data type only the members with values of their own are listed.
        None if depth > 0 => {
            members.push(Member {
                name: name.clone(),
                r#type: kind(depth + 1)?,
                ..Member::default()
            });
            members.len() - 1
        }
        None => return None,
    };
    let member = members.get_mut(at)?;
    match segs.get(depth + 1) {
        None => member.start = text.to_string(),
        Some(Seg::Field(_)) => put(&mut member.members, segs, depth + 1, kind, text)?,
        Some(Seg::Index(index)) => {
            let mut path = index_of(index)?;
            for seg in segs.get(depth + 2..)? {
                let Seg::Field(name) = seg else { return None };
                path = format!("{path}.{name}");
            }
            match member.elements.iter_mut().find(|(p, _)| *p == path) {
                Some((_, old)) => *old = text.to_string(),
                None => member.elements.push((path, text.to_string())),
            }
        }
        Some(Seg::Slice(..)) => return None,
    }
    Some(())
}

/// The value in the form of TIA Portal.
fn written(prog: &Program, path: &Path, text: &str) -> Option<String> {
    let at = find::locate_path(prog, path)?;
    match prog.types.info(at.ty).ty {
        Ty::El(e) => Some(value::show(&find::typed(text, e)?, Some(e))),
        Ty::Text { .. } => {
            let bare = text.trim();
            let bare = bare
                .strip_prefix('\'')
                .and_then(|t| t.strip_suffix('\''))
                .unwrap_or(bare);
            Some(format!("'{bare}'"))
        }
        _ => None,
    }
}

/// The type of a place as TIA Portal writes it, for example `"Motor"` with its quotes.
fn declared(items: &[Item], block: &Item, segs: &[Seg]) -> Option<String> {
    let sections = |item: &Item| -> Vec<Member> {
        let all = item.body.iter().flat_map(|b| &b.sections);
        all.flat_map(|s| s.members.iter().cloned()).collect()
    };
    let mut members = sections(block);
    let mut kind = String::new();
    for seg in segs {
        match seg {
            Seg::Field(name) => {
                // What a block lists of a data type is only a part of it.
                let of = kind.trim().trim_matches('"').to_string();
                let same = |i: &&Item| i.kind == "type" && i.name.eq_ignore_ascii_case(&of);
                if let Some(known) = items.iter().find(same).filter(|_| !of.is_empty()) {
                    members = sections(known);
                }
                let found = members
                    .iter()
                    .find(|m| m.name.eq_ignore_ascii_case(name))?
                    .clone();
                (kind, members) = (found.r#type, found.members);
            }
            Seg::Index(_) => kind = kind.split_once(" of ")?.1.to_string(),
            Seg::Slice(..) => return None,
        }
    }
    Some(kind)
}

fn block_of(items: &[Item], name: &str) -> Option<usize> {
    let known = |i: &Item| {
        i.kind == "block" && i.class.ends_with("DB") && i.name.eq_ignore_ascii_case(name)
    };
    items.iter().position(known)
}

/// Changes all of them, or nothing.
pub fn set(
    mirror: &mut Mirror,
    cpu: usize,
    values: &[(String, String)],
) -> Result<Vec<Changed>, String> {
    let source = mirror
        .cpus
        .get(cpu)
        .ok_or("S7_NO_CPU: there is no such CPU")?;
    let program = Arc::new(build(mirror, source));
    let before = Cpu::new(Arc::clone(&program), 0, 0);
    let mut paths = Vec::new();
    for (name, text) in values {
        let unknown = || format!("S7_NO_VARIABLE: {name}");
        let Ok(Ex::Var(path)) = Parser::operand(name) else {
            return Err(unknown());
        };
        let Root::Global(block) = &path.root else {
            return Err(unknown());
        };
        let items = &mirror.cpus.get(cpu).ok_or_else(unknown)?.items;
        let item = block_of(items, block)
            .and_then(|i| items.get(i))
            .ok_or_else(|| format!("NO_BLOCK: {name} is not in a data block"))?;
        let at = find::locate_path(&program, &path).ok_or_else(unknown)?;
        let text = written(&program, &path, text).ok_or_else(|| format!("S7_BAD_VALUE: {name}"))?;
        let mut body = item.body.clone().unwrap_or_default();
        let kind = |depth: usize| {
            let segs = path.segs.get(..depth)?;
            declared(items, item, segs).or_else(|| {
                let short = Path {
                    segs: segs.to_vec(),
                    ..path.clone()
                };
                let at = find::locate_path(&program, &short)?;
                Some(program.types.info(at.ty).name.clone())
            })
        };
        let placed = body
            .sections
            .iter_mut()
            .find_map(|s| put(&mut s.members, &path.segs, 0, &kind, &text));
        let arrays = path.segs.iter().filter(|s| matches!(s, Seg::Index(_)));
        let refused = || match arrays.count() {
            0 | 1 => format!(
                "NOT_POSSIBLE: {name} has no start value of its own in this data block; an \
                 instance takes it from its function block"
            ),
            _ => format!(
                "NOT_POSSIBLE: {name} is in an array inside an array; change its start value \
                 in TIA Portal"
            ),
        };
        placed.ok_or_else(refused)?;
        mirror.edit(Draft {
            id: Some(item.id),
            body,
            name: item.name.clone(),
            number: item.number,
            ..Draft::default()
        })?;
        paths.push((name, find::read(&before, at).unwrap_or_default(), text));
    }
    let source = mirror
        .cpus
        .get(cpu)
        .ok_or("S7_NO_CPU: there is no such CPU")?;
    let after = Cpu::new(Arc::new(build(mirror, source)), 0, 0);
    paths
        .into_iter()
        .map(|(name, before, text)| {
            let at = find::locate(&after.program, name);
            match at.and_then(|at| find::agrees(&after, at, &text)) {
                Some(true) => Ok(Changed {
                    name: name.clone(),
                    before,
                    after: text,
                }),
                _ => Err(format!("NOT_POSSIBLE: the start value of {name}")),
            }
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::json;

    fn project() -> Mirror {
        serde_json::from_value(json!({"format": 1, "cpus": [{"name": "PLC", "items": [
            {"id": 1, "kind": "type", "name": "Naped", "body": {"sections": [{"name": "None", "members": [
                {"name": "speed", "type": "Real", "start": "1.5"}, {"name": "on", "type": "Bool"},
                {"name": "inner", "type": "Struct", "members": [{"name": "time", "type": "Time"}]}]}]}},
            {"id": 2, "kind": "block", "class": "GlobalDB", "number": 7, "name": "Dane", "language": "DB",
                "body": {"sections": [{"name": "Static", "members": [
                    {"name": "count", "type": "Int", "start": "3"},
                    {"name": "text", "type": "String[10]"},
                    {"name": "drive", "type": "\"Naped\""},
                    {"name": "list", "type": "Array[1..3] of Int"},
                    {"name": "all", "type": "Array[0..1] of \"Naped\""},
                    {"name": "part", "type": "Struct", "members": [{"name": "word", "type": "Word"}]}]}]}},
            {"id": 3, "kind": "block", "class": "FB", "number": 1, "name": "Silnik", "language": "SCL",
                "body": {"sections": [{"name": "Static", "members": [{"name": "n", "type": "Int"}]}]}},
            {"id": 4, "kind": "block", "class": "InstanceDB", "number": 8, "name": "Silnik_DB",
                "body": {"facts": {"InstanceOfName": "Silnik"}}},
        ]}]}))
        .unwrap()
    }

    fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn a_start_value_reaches_the_cpu_from_every_kind_of_place() {
        let mut mirror = project();
        let values = pairs(&[
            ("\"Dane\".count", "42"),
            ("\"Dane\".text", "Start"),
            ("\"Dane\".drive.speed", "2,5"),
            ("\"Dane\".drive.inner.time", "3s"),
            ("\"Dane\".list[2]", "9"),
            ("\"Dane\".all[1].on", "true"),
            ("\"Dane\".part.word", "16#00FF"),
        ]);
        let done = set(&mut mirror, 0, &values).unwrap();
        assert_eq!((&*done[0].before, &*done[0].after), ("3", "42"));
        let item = &mirror.cpus[0].items[1];
        assert!(item.edited && item.original.is_some());
        assert_eq!(item.number, 7);
        let members = &item.body.as_ref().unwrap().sections[0].members;
        assert_eq!(members[2].members[0].r#type, "Real");
        assert_eq!(members[3].elements, pairs(&[("2", "9")]));
        assert_eq!(members[4].elements, pairs(&[("1.on", "TRUE")]));
        let cpu = Cpu::new(Arc::new(build(&mirror, &mirror.cpus[0])), 0, 0);
        for (name, value) in &values {
            let at = find::locate(&cpu.program, name).unwrap();
            assert_eq!(find::agrees(&cpu, at, value), Some(true), "{name}");
        }
        // What nobody has named keeps the value of its data type.
        let at = find::locate(&cpu.program, "\"Dane\".all[1].speed").unwrap();
        assert_eq!(find::read(&cpu, at).unwrap(), "1.5");
    }

    #[test]
    fn what_cannot_be_set_is_refused() {
        for (name, value, code) in [
            ("\"Dane\".nothing", "1", "S7_NO_VARIABLE"),
            ("\"Dane\".count", "much", "S7_BAD_VALUE"),
            ("\"Dane\".count", "70000", "S7_BAD_VALUE"),
            ("\"Dane\".drive", "1", "S7_BAD_VALUE"),
            ("\"Dane\".list[4]", "1", "S7_NO_VARIABLE"),
            ("%MW10", "1", "S7_NO_VARIABLE"),
            ("\"Silnik_DB\".n", "1", "NOT_POSSIBLE"),
        ] {
            let e = set(&mut project(), 0, &pairs(&[(name, value)])).unwrap_err();
            assert!(e.starts_with(code), "{name}: {e}");
        }
    }
}
