//! Tests of the tools for a Siemens project and for the simulation: what an engineer can
//! read and try out, that only an operator changes anything, and that it is recorded.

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

#[tokio::test]
async fn only_an_operator_has_the_tools_that_change_something() {
    let bench = Bench::new().await;
    let lab = &bench.lab;
    let list = |token: &'static str| async move {
        let list = lab.rpc(token, "tools/list", json!({})).await;
        let tools = list.body["result"]["tools"].as_array().unwrap().clone();
        let names = tools
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string());
        names.collect::<Vec<_>>()
    };
    let (viewer, engineer, operator) = (
        list(VIEWER).await,
        list(ENGINEER).await,
        list(OPERATOR).await,
    );
    assert_eq!(operator.len(), TOOLS.len());
    assert_eq!(engineer.len() + OPERATING.len(), operator.len());
    for name in OPERATING {
        assert!(!viewer.contains(&name.to_string()) && !engineer.contains(&name.to_string()));
        for token in [VIEWER, ENGINEER] {
            let reply = bench.lab.call(token, name, with_asset(json!({}))).await;
            assert_eq!(reply.body["error"]["code"], -32602, "{name}");
        }
        let tool = TOOLS.iter().find(|t| t.name == name).unwrap();
        assert_eq!(
            tool.annotations.as_ref().unwrap().read_only_hint,
            Some(false)
        );
        // The operator is asked for the simulator by name as well.
        let other = json!({"assetId": "plc-real", "action": "run", "values": {"I0": true}});
        let refused = bench.lab.call(OPERATOR, name, other).await;
        assert!(["ACCESS_DENIED", "INVALID_ARGUMENT"].contains(&&*refused.error()));
    }
    assert!(!viewer
        .iter()
        .any(|n| n.starts_with("s7_") || n == "get_app_state"));
    assert_eq!(bench.lab.workshop.s7.status().blocks, 0);
}

#[tokio::test]
async fn an_engineer_reads_the_whole_project() {
    let bench = Bench::new().await;
    let list = bench
        .call(ENGINEER, "s7_list_items", json!({"limit": 2}))
        .await;
    assert_eq!(
        (&list["total"], &list["nextOffset"]),
        (&json!(3), &json!(2))
    );
    assert_eq!(list["cpus"][0]["name"], "PLC");
    let blocks = json!({"kind": "block", "query": "dan"});
    let list = bench.call(ENGINEER, "s7_list_items", blocks).await;
    assert_eq!(list["items"][0]["label"], "DB2 \"Dane\"");

    let item = bench
        .call(ENGINEER, "s7_read_item", json!({"name": "\"dane\""}))
        .await;
    let text = item["text"].as_str().unwrap();
    assert!(
        text.contains("count : Int := 10") && text.contains("Zezwolenie"),
        "{text}"
    );
    let item = bench.call(ENGINEER, "s7_read_item", json!({"id": 1})).await;
    assert!(item["text"]
        .as_str()
        .unwrap()
        .contains("  \"Dane\".count := "));
    let part = bench
        .call(ENGINEER, "s7_read_item", json!({"part": "hardware"}))
        .await;
    assert!(part["text"].as_str().unwrap().contains("S7-1500"));
    let none = bench
        .call(ENGINEER, "s7_read_item", json!({"id": 99}))
        .await;
    assert!(none["error"].as_str().unwrap().starts_with("NO_BLOCK"));

    for (what, query, kind) in [
        ("text", "count", "text"),
        ("uses", DB, "use"),
        ("problems", "", ""),
    ] {
        let arguments = json!({"what": what, "query": query});
        let found = bench.call(ENGINEER, "s7_find", arguments).await;
        assert_eq!(found["error"], json!(null));
        let hits = found["hits"].as_array().unwrap();
        assert!(
            kind.is_empty() || hits.iter().any(|h| h["kind"] == kind),
            "{found}"
        );
    }
    let calls = json!({"what": "calls", "query": "Main"});
    assert_eq!(bench.call(ENGINEER, "s7_find", calls).await["total"], 0);
}

#[tokio::test]
async fn without_a_project_the_tools_say_so() {
    let bench = Bench::empty().await;
    for (tool, arguments) in [
        ("s7_list_items", json!({})),
        ("s7_read_item", json!({"id": 1})),
        ("s7_find", json!({"what": "problems"})),
        ("s7_test_program", json!({"steps": [{"runMs": 1}]})),
        ("s7_control", json!({"action": "load"})),
        ("s7_set_start_values", json!({"values": {DB: 1}})),
    ] {
        let data = bench.call(OPERATOR, tool, arguments).await;
        assert!(
            data["error"].as_str().unwrap().starts_with("NO_PROJECT"),
            "{tool}"
        );
    }
    for (tool, arguments) in [
        ("s7_read_values", json!({"names": [DB]})),
        ("s7_control", json!({"action": "run"})),
        ("s7_control", json!({"action": "settings", "speed": 2})),
        ("s7_write_values", json!({"values": {DB: 1}})),
        ("s7_force_values", json!({"values": {DB: 1}})),
    ] {
        let data = bench.call(OPERATOR, tool, arguments).await;
        assert!(
            data["error"].as_str().unwrap().starts_with("S7_NOT_LOADED"),
            "{tool}"
        );
    }
    bench.call(ENGINEER, "s7_get_status", json!({})).await;
    assert!(bench
        .lab
        .entries()
        .iter()
        .all(|(_, action, _)| action.starts_with("MCP_")));
}

#[tokio::test]
async fn an_operator_runs_writes_and_forces_and_all_of_it_is_recorded() {
    let bench = Bench::new().await;
    let loaded = bench
        .done("s7_control", json!({"action": "load", "cycleMs": 5}))
        .await;
    assert_eq!(loaded["status"]["openProject"], json!(true));
    assert_eq!(loaded["status"]["cycleMs"], 5);
    let all = json!({"names": ["\"Dane\"", "\"Lampa\"", "\"Nic\""]});
    let read = bench.call(ENGINEER, "s7_read_values", all).await;
    assert_eq!(read["values"].as_array().unwrap().len(), 5, "{read}");
    assert_eq!(read["unknown"], json!(["\"Nic\""]));

    let written = bench
        .done(
            "s7_write_values",
            json!({"values": {"\"Dane\".run": true, "\"Dane\".list[2]": 2.5}}),
        )
        .await;
    assert_eq!(written["written"].as_array().unwrap().len(), 2);
    bench
        .done("s7_control", json!({"action": "step", "scans": 7}))
        .await;
    assert_eq!(bench.value(DB).await, "17");
    assert_eq!(bench.value("\"Lampa\"").await, "TRUE");

    bench
        .done("s7_force_values", json!({"values": {DB: 3}}))
        .await;
    bench
        .done("s7_control", json!({"action": "step", "scans": 2}))
        .await;
    let status = bench.call(ENGINEER, "s7_get_status", json!({})).await;
    assert_eq!(status["forced"], json!([{"name": DB, "value": "3"}]));
    assert_eq!(bench.value("\"Lampa\"").await, "FALSE");
    bench
        .done("s7_force_values", json!({"values": {DB: null}}))
        .await;
    bench
        .done("s7_force_values", json!({"values": {DB: 4}}))
        .await;
    bench
        .done("s7_force_values", json!({"releaseAll": true}))
        .await;
    assert!(bench.lab.workshop.s7.status().forces.is_empty());

    // One wrong value stops all of them.
    for tool in ["s7_write_values", "s7_force_values"] {
        let wrong = json!({"values": {DB: 5, "\"Dane\".run": "maybe"}});
        let refused = bench.call(OPERATOR, tool, wrong).await;
        assert!(refused["error"]
            .as_str()
            .unwrap()
            .starts_with("S7_BAD_VALUE"));
        assert_ne!(bench.value(DB).await, "5");
    }
    bench.done("s7_control", json!({"action": "run"})).await;
    bench.done("s7_control", json!({"action": "stop"})).await;
    assert_eq!(bench.told("S7_LOAD").len(), 1);
    assert_eq!(
        bench.told("S7_CONTROL"),
        ["Step scans=7", "Step scans=2", "Run", "Stop"]
    );
    assert_eq!(bench.told("S7_WRITE").len(), 1);
    assert_eq!(bench.told("S7_FORCE").len(), 4);
    let refused = bench
        .call(OPERATOR, "s7_plant", json!({"action": "launch"}))
        .await;
    assert!(refused["error"]
        .as_str()
        .unwrap()
        .starts_with("S7_NO_PLACE"));
}

#[tokio::test]
async fn a_new_start_value_reaches_the_simulation_and_the_window() {
    let bench = Bench::new().await;
    let tia = &bench.lab.workshop.tia;
    let old = tia.current().unwrap();
    let start = |value: i32| json!({"values": {DB: value}});
    // Without a simulation only the project changes.
    let done = bench.done("s7_set_start_values", start(20)).await;
    assert_eq!(
        done["changed"],
        json!([{"name": DB, "before": "10", "after": "20"}])
    );
    assert_eq!(done["restarted"], json!(false));
    bench
        .done(
            "s7_control",
            json!({"action": "load", "cycleMs": 7, "speed": 2}),
        )
        .await;
    bench
        .done(
            "s7_force_values",
            json!({"values": {"\"Dane\".run": false}}),
        )
        .await;
    bench.done("s7_control", json!({"action": "run"})).await;
    let done = bench.done("s7_set_start_values", start(30)).await;
    assert_eq!(done["restarted"], json!(true));
    let status = bench.lab.workshop.s7.status();
    assert_eq!(
        (status.cycle_ms, status.speed, status.forces.len()),
        (7, 2.0, 1)
    );
    assert_eq!(serde_json::to_value(status.state).unwrap(), "run");
    assert_eq!(bench.value(DB).await, "30");
    assert_eq!(bench.told("S7_START_VALUES")[1], format!("{DB}: 20 -> 30"));

    // The window has the old import open until it takes the new one up.
    let next = tia.successor().unwrap();
    assert!(next.from.contains(&old) && next.to == tia.current().unwrap());
    tia.set_project(Some(project(&old)));
    assert_eq!(tia.current().unwrap(), next.to);
    tia.set_project(Some(project(&next.to)));
    assert_eq!(
        (tia.successor(), tia.current()),
        (None, Some(next.to.clone()))
    );

    // Back to what it was: no circle.
    bench.done("s7_set_start_values", start(20)).await;
    bench.done("s7_set_start_values", start(30)).await;
    let last = tia.successor();
    assert!(last.is_none_or(|s| !s.from.contains(&s.to)));

    let now = tia.current();
    let wrong = json!({"values": {DB: 1, "\"Dane\".run": "x"}});
    let refused = bench.call(OPERATOR, "s7_set_start_values", wrong).await;
    assert!(
        refused["error"].as_str().unwrap().contains("S7_BAD_VALUE"),
        "{refused}"
    );
    assert_eq!(tia.current(), now);
}

#[tokio::test]
async fn a_change_of_the_window_goes_on_top_of_one_that_it_has_not_seen() {
    let bench = Bench::new().await;
    let tia = &bench.lab.workshop.tia;
    let old = tia.current().unwrap();
    bench
        .done("s7_set_start_values", json!({"values": {DB: 77}}))
        .await;
    let main = tia.mirror_item(&old, 1).unwrap();
    let draft = crate::tia::mirror::Draft {
        id: Some(1),
        name: main.name,
        body: main.body.unwrap(),
        ..Default::default()
    };
    let (kept, _) = tia.edit(&old, draft).unwrap();
    let data = tia.mirror_item(&kept.id, 2).unwrap().body.unwrap();
    assert_eq!(data.sections[0].members[1].start, "77");
}

#[tokio::test]
async fn a_test_runs_on_a_copy() {
    let bench = Bench::new().await;
    let steps = json!({"cycleMs": 10, "watch": [DB, "\"Lampa\""], "steps": [
        {"set": {"\"Dane\".run": true}, "runMs": 50, "expect": {DB: 15, "\"Lampa\"": false}},
        {"runMs": 10, "expect": {"\"Lampa\"": true, "\"Dane\".list[1]": 0}},
        {"force": {DB: 1}, "runMs": 30, "expect": {"\"Lampa\"": false}},
        {"force": {DB: null}, "runMs": 10, "expect": {DB: 99}},
    ]});
    let run = bench.call(ENGINEER, "s7_test_program", steps.clone()).await;
    assert_eq!(run["error"], json!(null));
    let passed: Vec<&Value> = run["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["passed"])
        .collect();
    assert_eq!(
        passed,
        [&json!(true), &json!(true), &json!(true), &json!(false)]
    );
    assert_eq!(run["steps"][3]["failed"][0]["actual"], "2");
    assert_eq!(
        run["changes"][0],
        json!({"atMs": 60, "name": "\"Lampa\"", "value": "TRUE"})
    );
    // The same again gives the same.
    assert_eq!(
        bench.call(ENGINEER, "s7_test_program", steps.clone()).await,
        run
    );
    assert_eq!(bench.lab.workshop.s7.status().blocks, 0);

    bench.done("s7_control", json!({"action": "load"})).await;
    bench
        .done("s7_write_values", json!({"values": {DB: 40}}))
        .await;
    let present = json!({"from": "present", "steps": [
        {"set": {"\"Dane\".run": true}, "runMs": 20, "expect": {DB: 42}}]});
    let run = bench.call(ENGINEER, "s7_test_program", present).await;
    assert_eq!(run["passed"], json!(true), "{run}");
    let again = bench.call(ENGINEER, "s7_test_program", steps).await;
    assert_eq!(again["steps"][0]["passed"], json!(true));
    let status = bench.lab.workshop.s7.status();
    assert_eq!(
        (
            bench.value(DB).await.as_str(),
            status.scans,
            status.forces.len()
        ),
        ("40", 0, 0)
    );

    for (steps, code) in [
        (json!([]), "BAD_TEST"),
        (json!([{"runMs": 3_600_001}]), "BAD_TEST"),
        (
            json!([{"runMs": 1, "expect": {"\"Nic\"": 1}}]),
            "S7_NO_VARIABLE",
        ),
        (
            json!([{"runMs": 1, "set": {DB: "x"}}]),
            "steps[0]: S7_BAD_VALUE",
        ),
    ] {
        let run = bench
            .call(ENGINEER, "s7_test_program", json!({"steps": steps}))
            .await;
        assert!(run["error"].as_str().unwrap().starts_with(code), "{run}");
        assert_eq!(run["passed"], json!(false));
    }
}

#[tokio::test]
async fn an_operator_controls_the_ladder_simulation() {
    let bench = Bench::empty().await;
    let lab = &bench.lab;
    let none = bench
        .call(OPERATOR, "control_simulation", json!({"action": "run"}))
        .await;
    assert!(none["error"].as_str().unwrap().starts_with("NO_PROGRAM"));
    lab.engine.load_program(compile(demo_program()).unwrap());
    lab.workshop_symbols(vec![tag("s1", MemArea::Holding, 7, DataType::Word)]);
    let values = json!({"values": {"I3": true, "M2": 1, "name of s1": 1234, "MR1": 5, "IW2": 6}});
    let written = bench.done("write_values", values).await;
    assert_eq!(written["values"].as_array().unwrap().len(), 5);
    let names = json!({"names": ["R7", "I3"]});
    let state = bench.call(ENGINEER, "get_app_state", names).await;
    assert_eq!(state["values"][0]["value"], 1234);
    assert_eq!(state["values"][1]["value"], 1);
    assert_eq!(state["modbus"]["running"], json!(false));

    for wrong in [
        json!({"I3": 0, "R9": 70_000}),
        json!({"I3": 0, "Nic": 1}),
        json!({"I3": 0, "Q0": 2}),
        json!({}),
    ] {
        for tool in ["write_values", "force_values"] {
            let data = bench.call(OPERATOR, tool, json!({"values": wrong})).await;
            assert!(
                data["error"].as_str().unwrap().starts_with("BAD_VALUES"),
                "{data}"
            );
        }
    }
    let state = bench
        .call(ENGINEER, "get_app_state", json!({"names": ["I3"]}))
        .await;
    assert_eq!(
        (&state["values"][0]["value"], &state["values"][0]["forced"]),
        (&json!(1), &json!(false))
    );

    let forced = bench
        .done("force_values", json!({"values": {"I0": true, "R7": 9}}))
        .await;
    assert_eq!(forced["values"][0]["forced"], json!(true));
    bench
        .done("force_values", json!({"values": {"R7": null}}))
        .await;
    bench
        .done("force_values", json!({"releaseAll": true}))
        .await;
    let state = bench.call(ENGINEER, "get_app_state", json!({})).await;
    assert_eq!(state["ladder"]["forces"], json!([]));
    assert_eq!(state["audit"][0]["action"], "RELEASE_ALL_FORCES");

    let ran = bench
        .done(
            "control_simulation",
            json!({"action": "run", "cycleMs": 10}),
        )
        .await;
    assert_eq!(
        (&ran["state"], &ran["cycleMs"]),
        (&json!("run"), &json!(10))
    );
    let busy = bench
        .call(OPERATOR, "control_simulation", json!({"action": "reset"}))
        .await;
    assert!(busy["error"].as_str().unwrap().starts_with("RUNNING"));
    tokio::time::sleep(Duration::from_millis(60)).await;
    bench
        .done("control_simulation", json!({"action": "stop"}))
        .await;
    assert!(
        bench.call(ENGINEER, "get_app_state", json!({})).await["ladder"]["scans"].as_u64()
            > Some(0)
    );
    bench
        .done("control_simulation", json!({"action": "reset"}))
        .await;
    let state = bench
        .call(ENGINEER, "get_app_state", json!({"names": ["R7"]}))
        .await;
    assert_eq!(state["values"][0]["value"], 0);
    let actions = [
        "WRITE_VALUES",
        "SET_FORCE",
        "RELEASE_FORCE",
        "RELEASE_ALL_FORCES",
        "SET_CYCLE_MS",
        "START_SIMULATION",
        "STOP_SIMULATION",
        "RESET_MEMORY",
    ];
    for action in actions {
        assert!(!bench.told(action).is_empty(), "{action}");
    }
    assert_eq!(
        state["ladder"]["state"],
        serde_json::to_value(PlcRunState::Stop).unwrap()
    );
}

/// The tools on a real project: `PLC_LAB_PROJECT=<copy of a .plcproj>`. It prints counts
/// and times, never names.
#[tokio::test]
#[ignore = "needs a project of one's own"]
async fn lab_project() {
    use base64::prelude::{Engine, BASE64_STANDARD};
    let Ok(path) = std::env::var("PLC_LAB_PROJECT") else {
        return;
    };
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let bench = Bench::empty().await;
    let id = file["tiaImport"]["id"].as_str().unwrap();
    let data = BASE64_STANDARD
        .decode(file["tiaImport"]["data"].as_str().unwrap())
        .unwrap();
    let tia = &bench.lab.workshop.tia;
    tia.adopt(id, &data).unwrap();
    let open: Project = serde_json::from_value(file.clone()).unwrap();
    tia.set_project(Some(open.clone()));
    assert_eq!(tia.current().as_deref(), Some(id));
    let clock = std::time::Instant::now;

    // Every item can be read to its end.
    let (mut offset, mut items, begun) = (0, Vec::new(), clock());
    loop {
        let page = bench
            .call(ENGINEER, "s7_list_items", json!({"offset": offset}))
            .await;
        items.extend(page["items"].as_array().unwrap().clone());
        match page["nextOffset"].as_u64() {
            Some(next) => offset = next,
            None => break,
        }
    }
    println!("ITEMS {} in {:?}", items.len(), begun.elapsed());
    let (mut longest, mut empty, shop) = (0, 0, &bench.lab.workshop);
    for item in &items {
        let args = json!({"assetId": "plc-sim", "id": item["id"]});
        let text = shop.read_item(&serde_json::from_value(args).unwrap());
        assert_conforms("s7_read_item", &text);
        assert_eq!(text["error"], json!(null));
        longest = longest.max(text["total"].as_u64().unwrap());
        empty += usize::from(text["text"].as_str().unwrap().starts_with("// Brak"));
    }
    println!(
        "LONGEST {longest} WITHOUT CONTENTS {empty}, {:?}",
        begun.elapsed()
    );
    for part in ["hardware", "messages"] {
        let text = bench
            .call(ENGINEER, "s7_read_item", json!({"part": part}))
            .await;
        println!("PART {part} {}", text["total"]);
    }
    let found = bench
        .call(ENGINEER, "s7_find", json!({"what": "problems"}))
        .await;
    println!("PROBLEMS {}", found["total"]);

    let begun = clock();
    let loaded = bench.done("s7_control", json!({"action": "load"})).await;
    let status = bench.call(ENGINEER, "s7_get_status", json!({})).await;
    println!(
        "LOAD {:?} blocks {} notes {} cycle {} plant {}",
        begun.elapsed(),
        shop.s7.status().blocks,
        status["notesTotal"],
        loaded["status"]["cycleMs"],
        !status["plant"].is_null()
    );

    // An integer or a number in a data block, wherever it lies.
    let mut goal = None;
    let mut refused = std::collections::BTreeMap::<String, usize>::new();
    let begun = clock();
    for item in items
        .iter()
        .filter(|i| i["label"].as_str().unwrap().starts_with("DB"))
    {
        let name = format!("\"{}\"", item["name"].as_str().unwrap());
        let read = bench
            .call(ENGINEER, "s7_read_values", json!({"names": [name]}))
            .await;
        let values = read["values"].as_array().unwrap().clone();
        let fits = |v: &&Value| v["type"] == "Int" || v["type"] == "Real";
        // One of a block is enough: the others fare no better.
        let Some(value) = values.iter().find(fits) else {
            continue;
        };
        let name = value["name"].as_str().unwrap();
        let arguments = json!({"values": {name: 17}});
        let set = bench.call(OPERATOR, "s7_set_start_values", arguments).await;
        if set["error"].is_null() {
            assert_eq!(
                bench.value(name).await,
                if value["type"] == "Int" { "17" } else { "17.0" }
            );
            goal = Some(name.to_string());
            break;
        }
        if std::env::var("PLC_LAB_NAMES").is_ok() {
            println!("  {} {}", value["type"], set["error"]);
        }
        let class = item["label"].as_str().unwrap().split('"').next().unwrap();
        let code = set["error"].as_str().unwrap().split(':').next().unwrap();
        let class = class.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
        *refused.entry(format!("{class} {code}")).or_default() += 1;
    }
    let goal = goal.expect("a start value that can be changed");
    let next = tia.successor().unwrap();
    assert_ne!(next.to, id);
    println!("REFUSED {refused:?} in {:?}", begun.elapsed());
    println!(
        "START VALUE set and read back, {} imports replaced",
        next.from.len()
    );

    let begun = clock();
    let arguments = json!({"watch": [goal], "steps": [{"runMs": 5_000}]});
    let run = bench.call(ENGINEER, "s7_test_program", arguments).await;
    println!(
        "TEST 5 s of the CPU in {:?}, error {}",
        begun.elapsed(),
        run["error"].is_string()
    );
    if let Some(kind) = run["events"].get(0).map(|e| &e["kind"]) {
        println!("EVENT {kind}");
    }
    assert_eq!(shop.s7.status().scans, 0);
    bench.done("s7_control", json!({"action": "run"})).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let status = bench.call(ENGINEER, "s7_get_status", json!({})).await;
    println!(
        "RUN state {} scans {} us {}",
        status["status"]["state"], status["status"]["scans"], status["scanUs"]
    );
    bench.done("s7_control", json!({"action": "stop"})).await;

    let mirror = tia.mirrored(&tia.current().unwrap()).unwrap();
    let map = crate::plc::modbus_map::ModbusMap::new().snapshot();
    let wanted = crate::tia::document::Wanted {
        panels: true,
        ..Default::default()
    };
    let doc = crate::tia::document::write(&open, true, &map, Some(&mirror), &wanted).unwrap();
    println!(
        "EXPORT {} bytes blocks {} missing {}",
        doc.text.len(),
        doc.blocks,
        doc.missing
    );
    if let Ok(goal) = std::env::var("PLC_LAB_EXPORT") {
        std::fs::write(goal, doc.text).unwrap();
    }
}

/// The project of the window with this scene.
fn with_scene(id: &str, plant: &str, hmi: &str) -> Project {
    let mut project = project(id);
    project.id = "p1".into();
    let notes = &mut project.programs[0].program.metadata;
    notes.insert("s7:plant".into(), plant.into());
    notes.insert("s7:hmi".into(), hmi.into());
    project
}

#[tokio::test]
async fn a_scene_reaches_the_simulation_and_waits_for_the_window() {
    use crate::s7::scene::Texts;
    let bench = Bench::new().await;
    let tia = &bench.lab.workshop.tia;
    let id = tia.current().unwrap();
    tia.set_project(Some(with_scene(&id, "", "")));
    bench.done("s7_control", json!({"action": "load"})).await;
    let guide = bench.done("s7_get_scene", json!({"part": "guide"})).await;
    assert_eq!(guide["nextOffset"], json!(null), "the guide is one page");
    let read = bench
        .done("s7_get_scene", json!({"part": "overview"}))
        .await;
    let base = read["revision"].as_str().unwrap().to_string();

    let run = "\"Dane\".run";
    let plant = json!([
        {"list": "plant.start", "put": [{"to": run, "at": 100, "hold": 100_000}]},
        {"list": "plant.ready", "put": [{"label": "Praca", "when": run}]}]);
    let save = |base: &str, changes: Value| json!({"base": base, "changes": changes});
    // A test of the changes saves nothing.
    let mut tried = save(&base, plant.clone());
    tried["checkOnly"] = json!(true);
    let answer = bench.done("s7_save_scene", tried).await;
    assert_eq!(
        (&answer["saved"], &answer["revision"]),
        (&json!(false), &json!(base))
    );
    assert!(tia.waiting_scenes().is_empty());

    let one = bench.done("s7_save_scene", save(&base, plant)).await;
    let one = one["revision"].as_str().unwrap().to_string();
    assert_eq!(tia.waiting_scenes(), [("p1".to_string(), one.clone())]);
    let machines = || bench.lab.workshop.s7.machines().unwrap().0;
    assert_eq!(machines().start.len(), 1, "the simulation has it at once");
    let refused = bench
        .call(OPERATOR, "s7_save_scene", save(&base, json!([])))
        .await;
    assert!(refused["error"]
        .as_str()
        .unwrap()
        .starts_with("SCENE_CHANGED"));
    assert_eq!(refused["revision"], json!(one));

    // Before the start the line does not run, and the answer says why.
    let steps = json!([{"runMs": 50}, {"runMs": 500, "launch": true, "expect": {run: true}}]);
    let test = bench.done("s7_test_program", json!({"steps": steps})).await;
    assert_eq!(
        test["steps"][0]["notReady"][0]["missing"][0]["name"],
        json!(run)
    );
    assert_eq!(
        (&test["passed"], &test["steps"][1]["notReady"]),
        (&json!(true), &json!([]))
    );
    assert_eq!(test["lineRuns"], json!(true));
    // Nothing expected, so it passes; that says nothing about the line.
    for (steps, runs) in [
        (json!([{"runMs": 50}]), Value::Null),
        (json!([{"runMs": 50, "launch": true}]), json!(false)),
    ] {
        let test = bench.done("s7_test_program", json!({"steps": steps})).await;
        assert_eq!((&test["passed"], &test["lineRuns"]), (&json!(true), &runs));
        assert_eq!(test["steps"][0]["notReady"][0]["due"], json!(true));
    }

    // A set of values is a proposal in the simulation as well: no button writes it yet.
    let sets = json!([{"list": "plant.sets", "put": [
        {"id": "s1", "name": "Start", "values": [{"to": run, "value": "TRUE"}]}]}]);
    let set = bench.done("s7_save_scene", save(&one, sets)).await;
    let one = set["revision"].as_str().unwrap().to_string();
    assert!(machines().sets[0].proposed);

    // A second change before the window has seen the first one, with a mistake in it.
    let draw = json!([
        {"list": "hmi.screens", "put": [{"id": "s", "name": "Linia", "width": 800, "height": 400}]},
        {"list": "hmi.items", "screen": "s", "put": [
            {"id": "a", "kind": "symbol", "use": "lamp", "with": {"on": "\"Nikt\".x"}}]}]);
    let two = bench.done("s7_save_scene", save(&one, draw)).await;
    assert_eq!(two["problemsTotal"], json!(1));
    let two = two["revision"].as_str().unwrap().to_string();
    let items = json!({"part": "entries", "list": "hmi.items", "screen": "s"});
    let items = bench.done("s7_get_scene", items).await;
    assert!(items["text"].as_str().unwrap().contains("lamp"));

    // Which signals there are, and all of them on the drawing: only as a proposal.
    let asked = json!({"part": "signals", "filter": {"shape": "output"}});
    let list = bench.done("s7_get_scene", asked).await;
    let list = list["text"].as_str().unwrap().to_string();
    assert!(list.contains("\"fitting\":1") && list.contains("%Q0.1"));
    let mapped = json!({"base": two, "map": true, "checkOnly": true, "changes": [
        {"list": "hmi.items", "screen": "s", "fill": [
            {"id": "g", "x": 5, "y": 5, "from": {"query": "lampa"}}]}]});
    let mapped = bench.done("s7_save_scene", mapped).await;
    assert_eq!(mapped["signalsWithoutPlace"], json!(0));

    let offered = tia.offered_scene("p1", &Texts::default()).unwrap();
    assert!(!offered.conflict && offered.to == two);
    let mine = Texts {
        plant: "{}".into(),
        hmi: String::new(),
    };
    assert!(tia.offered_scene("p1", &mine).unwrap().conflict);
    assert!(tia.offered_scene("p2", &mine).is_none());
    // The window takes it; what it says before that is old news.
    assert!(!tia.close_scene("p1", &one, true) && tia.close_scene("p1", &two, true));
    assert!(tia.waiting_scenes().is_empty());
    tia.set_project(Some(with_scene(&id, "", "")));
    assert_eq!(tia.scene().unwrap().texts.revision(), two);
    // The user has gone on at once.
    tia.set_project(Some(with_scene(&id, "{\"name\": \"Moja\"}", "")));
    assert!(!tia.scene().unwrap().waiting);
    assert_ne!(tia.scene().unwrap().texts.revision(), two);

    assert_eq!(bench.told("S7_SCENE_SAVE").len(), 3);
    assert!(!bench.told("S7_SCENE_SAVE").concat().contains("Nikt"));
    let foreign = bench
        .lab
        .call(ENGINEER, "s7_save_scene", with_asset(save(&two, json!([]))))
        .await;
    assert!(foreign.body.to_string().contains("error"));
}
