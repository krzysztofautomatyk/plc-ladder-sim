mod change;
mod errors;
mod example;
mod lab;
mod languages;
mod plants;
mod scenes;
mod sequences;
mod system;
mod values;
mod window;

use super::build::build;
use super::exec::Cpu;
use super::find;
use crate::tia::mirror::Mirror;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

fn member(name: &str, kind: &str) -> Value {
    json!({"name": name, "type": kind})
}

/// `a Int; b Bool` as the members of a section.
fn section(name: &str, text: &str) -> Value {
    let members: Vec<Value> = text
        .split(';')
        .filter_map(|m| m.trim().split_once(' '))
        .map(|(name, kind)| match kind.split_once(":=") {
            Some((kind, start)) => {
                json!({"name": name, "type": kind.trim(), "start": start.trim()})
            }
            None => member(name, kind),
        })
        .collect();
    json!({"name": name, "members": members})
}

struct Made {
    items: Vec<Value>,
    devices: Value,
}
impl Made {
    fn new() -> Self {
        Self {
            items: vec![],
            devices: json!([]),
        }
    }

    fn item(mut self, mut item: Value) -> Self {
        let id = self.items.len() + 1;
        item["id"] = json!(id);
        item["group"] = json!("");
        if item["number"].is_null() {
            item["number"] = json!(id);
        }
        self.items.push(item);
        self
    }

    fn db(self, name: &str, members: &str) -> Self {
        self.item(
            json!({"kind": "block", "class": "GlobalDB", "language": "DB", "name": name,
            "body": {"sections": [section("Static", members)]}}),
        )
    }

    fn instance(self, name: &str, of: &str) -> Self {
        self.item(
            json!({"kind": "block", "class": "InstanceDB", "language": "DB", "name": name,
            "body": {"facts": {"InstanceOfName": of}}}),
        )
    }

    fn udt(self, name: &str, members: &str) -> Self {
        self.item(
            json!({"kind": "type", "name": name, "body": {"sections": [section("None", members)]}}),
        )
    }

    fn code(self, class: &str, name: &str, face: &[(&str, &str)], nets: Value) -> Self {
        let sections: Vec<Value> = face.iter().map(|(n, m)| section(n, m)).collect();
        let facts = if class == "OB" {
            json!({"SecondaryType": "ProgramCycle"})
        } else {
            json!({})
        };
        let number = if class == "OB" { json!(1) } else { Value::Null };
        self.item(json!({"kind": "block", "class": class, "language": "SCL", "name": name, "number": number,
            "body": {"sections": sections, "networks": nets, "facts": facts}}))
    }

    fn scl(self, class: &str, name: &str, face: &[(&str, &str)], text: &str) -> Self {
        self.code(
            class,
            name,
            face,
            json!([{"language": "SCL", "text": text}]),
        )
    }

    fn main(self, text: &str) -> Self {
        self.scl("OB", "Main", &[("Temp", "t Int")], text)
    }

    fn mirror(self) -> Mirror {
        serde_json::from_value(json!({
            "format": 1, "devices": self.devices, "cpus": [{"name": "PLC", "items": self.items}]
        }))
        .unwrap()
    }

    fn cpu(self) -> Cpu {
        let mirror = self.mirror();
        let program = build(&mirror, &mirror.cpus[0]);
        assert_eq!(program.notes, vec![], "everything is understood");
        Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0)
    }
}

fn get(cpu: &Cpu, name: &str) -> String {
    let at = find::locate(&cpu.program, name).unwrap_or_else(|| panic!("no {name}"));
    find::read(cpu, at).unwrap_or_else(|| panic!("no value of {name}"))
}

fn set(cpu: &mut Cpu, name: &str, text: &str) {
    let at = find::locate(&cpu.program, name).unwrap();
    assert!(find::write(cpu, at, text), "{name} := {text}");
}

fn scans(cpu: &mut Cpu, n: usize) {
    for _ in 0..n {
        assert!(cpu.scan(), "{:?}", cpu.events);
    }
}

/// Runs `main` once and compares variables of `D`.
fn check(members: &str, main: &str, wanted: &[(&str, &str)]) {
    let mut cpu = Made::new().db("D", members).main(main).cpu();
    scans(&mut cpu, 1);
    for (name, value) in wanted {
        assert_eq!(get(&cpu, &format!("\"D\".{name}")), *value, "{name}");
    }
}

/// A box of a graph: name, pins that read, pins that write.
fn part(id: u32, name: &str, reads: Value, writes: Value) -> Value {
    json!({"id": id, "name": name, "reads": reads, "writes": writes})
}

fn fbd(parts: Value, wires: Value) -> Value {
    json!([{"language": "FBD", "graph": {"parts": parts, "wires": wires}}])
}

/// A program with an emergency stop that opens, and a start button.
fn signals() -> Made {
    Made::new()
        .db("D", "stop Bool; start Bool; run Bool; speed Int; left Bool")
        .main("\"D\".run := (\"D\".start OR \"D\".run) AND \"D\".stop;")
}
