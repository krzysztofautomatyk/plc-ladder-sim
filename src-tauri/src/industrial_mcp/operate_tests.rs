//! Tests of the tools for a Siemens project and for the simulation: what an engineer can
//! read and try out, that only an operator changes anything, and that it is recorded.

mod lab;
mod ladder;
mod operating;
mod scenes;

use super::contract::TOOLS;
use super::tests::{assert_conforms, tag, Lab, ENGINEER, OPERATOR, VIEWER};
use super::tools::OPERATING;
use crate::plc::compiler::{compile, demo_program, LadderProgram, MemArea};
use crate::plc::memory::PlcRunState;
use crate::plc::symbols::DataType;
use crate::tia::mirror::Mirror;
use crate::tia::model::{Project, Unit};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

const DB: &str = "\"Dane\".count";

fn with_asset(mut arguments: Value) -> Value {
    arguments["assetId"] = json!("plc-sim");
    arguments
}

/// A server with an open import, as after the import of a project in the window.
struct Bench {
    lab: Lab,
    folder: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.lab.workshop.s7.unload();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn project(id: &str) -> Project {
    let mut program: LadderProgram = demo_program();
    program.metadata = [("tia:mirror".to_string(), id.to_string())].into();
    let unit = json!({"id": "main", "name": "Main", "kind": "main", "program": program});
    Project {
        name: "Test".into(),
        programs: vec![serde_json::from_value::<Unit>(unit).unwrap()],
        ..Project::default()
    }
}
impl Bench {
    async fn empty() -> Self {
        let lab = Lab::new().await;
        let folder = std::env::temp_dir().join(format!("plc-s7-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        lab.workshop.tia.open(folder.clone());
        Self { lab, folder }
    }

    /// Counts up in every scan while `run` is on.
    async fn new() -> Self {
        let bench = Self::empty().await;
        let mirror: Mirror = serde_json::from_value(json!({
            "format": crate::tia::mirror::FORMAT, "name": "Linia", "languages": ["pl-PL"],
            "devices": [{"name": "PLC", "type": "S7-1500"}],
            "cpus": [{"name": "PLC", "type": "CPU 1516F", "items": [
                {"id": 1, "kind": "block", "class": "OB", "number": 1, "name": "Main", "language": "SCL",
                    "body": {"facts": {"SecondaryType": "ProgramCycle"}, "networks": [{"language": "SCL",
                    "text": "IF \"Dane\".run THEN\n  \"Dane\".count := \"Dane\".count + 1;\nEND_IF;\n\"Lampa\" := \"Dane\".count > 15;"}]}},
                {"id": 2, "kind": "block", "class": "GlobalDB", "number": 2, "name": "Dane", "language": "DB",
                    "body": {"sections": [{"name": "Static", "members": [
                        {"name": "run", "type": "Bool", "start": "FALSE", "comment": "Zezwolenie"},
                        {"name": "count", "type": "Int", "start": "10"},
                        {"name": "list", "type": "Array[1..2] of Real"}]}]}},
                {"id": 3, "kind": "tags", "name": "Tagi", "body": {"tags": [
                    {"name": "Lampa", "type": "Bool", "address": "%Q0.1"}]}},
            ]}],
        }))
        .unwrap();
        let id = bench.lab.workshop.tia.keep(mirror).unwrap().id;
        bench.lab.workshop.tia.set_project(Some(project(&id)));
        bench
    }

    /// The answer of a tool, which has to fit its schema.
    async fn call(&self, token: &str, tool: &str, arguments: Value) -> Value {
        let reply = self.lab.call(token, tool, with_asset(arguments)).await;
        let data = reply.data().clone();
        assert_conforms(tool, &data);
        data
    }

    async fn done(&self, tool: &str, arguments: Value) -> Value {
        let data = self.call(OPERATOR, tool, arguments).await;
        assert_eq!(data["error"], json!(null), "{tool}");
        data
    }

    async fn value(&self, name: &str) -> String {
        let read = self
            .call(ENGINEER, "s7_read_values", json!({"names": [name]}))
            .await;
        read["values"][0]["value"].as_str().unwrap_or("?").into()
    }

    fn told(&self, action: &str) -> Vec<String> {
        let all = self.lab.entries().into_iter();
        let own = all.filter(|(actor, a, _)| actor == "mcp:operator" && a == action);
        own.map(|(_, _, detail)| detail).collect()
    }
}
