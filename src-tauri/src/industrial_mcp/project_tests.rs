//! Tests of the engineering tools: what a project check finds, what a test run
//! gives, and that nothing of it reaches the simulator before the user agrees.

use super::contract::GUIDE;
use super::project::{
    check, run_scenario, Checked, Decision, Finding, ProjectSpec, Scenario, Workshop,
};
use super::tests::{assert_conforms, fingerprint, Lab, ENGINEER, LIMITED, VIEWER};
use crate::plc::compiler::{compile, demo_program, LadderProgram};
use crate::plc::engine::PlcEngine;
use crate::plc::memconfig::{MemoryConfig, MemoryConfigStore};
use crate::plc::memory::PlcMemory;
use crate::plc::modbus_map::{ModbusMap, ModbusMapSnapshot};
use crate::plc::symbols::SymbolTable;
use serde_json::{json, Value};
use std::sync::Arc;

/// A workshop on parts of its own.
pub fn workshop(memory: &Arc<PlcMemory>, symbols: &Arc<SymbolTable>) -> Arc<Workshop> {
    Workshop::new(
        PlcEngine::new(Arc::clone(memory)),
        Arc::clone(symbols),
        ModbusMap::new(),
        MemoryConfigStore::new(),
        Arc::clone(memory),
    )
}

fn checked(project: Value) -> Checked {
    let spec: ProjectSpec = serde_json::from_value(project).unwrap();
    let table = SymbolTable::new().list();
    check(&spec, &table, &MemoryConfig::default())
}

fn networks(logic: &[&str]) -> Value {
    let networks: Vec<Value> = logic.iter().map(|l| json!({"logic": l})).collect();
    json!({"name": "Test", "networks": networks})
}

fn program(logic: &[&str]) -> Value {
    json!({"program": networks(logic)})
}

fn text(findings: &[Finding]) -> String {
    let lines: Vec<String> = findings
        .iter()
        .map(|f| format!("{}: {}", f.at, f.message))
        .collect();
    lines.join("\n")
}

/// Motor with start, a normally closed stop and a limit in a register.
fn motor() -> Value {
    json!({
        "program": {"name": "Motor", "networks": [
            {"comment": "Seal-in", "logic": "(Start_PB | Motor) & Stop_PB & !Hot -> Motor"},
            {"comment": "Limit", "logic": "Temp > Temp_Max -> Hot"},
        ]},
        "tags": [
            {"name": "Start_PB", "address": "I0"},
            {"name": "Stop_PB", "address": "I1", "comment": "NC"},
            {"name": "Motor", "address": "Q0", "type": "bool"},
            {"name": "Hot", "address": "M0"},
            {"name": "Temp", "address": "R10", "type": "int"},
            {"name": "Temp_Max", "address": "R11"},
        ],
        "initialValues": {"Temp_Max": 80, "Temp": 20, "Stop_PB": true},
        "modbusMap": {"entries": [
            {"plc": "Q0", "table": "holding", "address": 0, "comment": "Outputs"},
            {"plc": "Temp", "address": 10, "count": 2},
            {"plc": "MR0", "address": 20, "writable": true},
        ]},
    })
}

// ---------------------------------------------------------------------------
// Check
// ---------------------------------------------------------------------------

#[test]
fn check_turns_a_project_into_what_the_application_loads() {
    let done = checked(motor());
    assert_eq!(text(&done.errors), "");
    assert_eq!(text(&done.warnings), "");
    let report = done.report();
    assert_eq!(
        report["networks"],
        json!(["(I0 | Q0) & I1 & !M0 -> Q0", "R10 > R11 -> M0"])
    );
    let row = |i: usize| {
        let row = &report["modbusTable"][i];
        let field = |name: &str| row[name].as_str().unwrap_or_default().to_string();
        (
            field("reference"),
            field("plc"),
            field("tag"),
            row["writable"] == true,
        )
    };
    let is = |a: &str, b: &str, c: &str, w| (a.to_string(), b.to_string(), c.to_string(), w);
    assert_eq!(row(0), is("40001", "Q0..Q15", "Motor", false));
    assert_eq!(row(1), is("40011", "R10", "Temp", false));
    assert_eq!(row(2), is("40012", "R11", "Temp_Max", false));
    assert_eq!(row(3), is("40021", "MR0", "", true));
    assert_eq!(done.tags.unwrap().len(), 6);
    assert_eq!(done.seeds.len(), 3);
    // The commands of the window take exactly this.
    let program = serde_json::to_string(&done.program).unwrap();
    let program: LadderProgram = serde_json::from_str(&program).unwrap();
    compile(program).unwrap();
    ModbusMap::new().set_all(done.map.unwrap()).unwrap();
}

#[test]
fn check_names_every_error_and_its_place() {
    let mut project = motor();
    project["program"]["networks"][0]["logic"] = json!("(Start_PB | Motr) -> Motor");
    project["program"]["networks"][1]["logic"] = json!("Temp > 80000 -> Hot");
    let found = text(&checked(project).errors);
    assert!(
        found.contains("networks[0]: character 13: `Motr` is neither"),
        "{found}"
    );
    assert!(
        found.contains("networks[1]: character 8: a constant is at most"),
        "{found}"
    );

    for (path, value, expected) in [
        ("/tags/0/name", json!("I0"), "tags[0]: a name has"),
        (
            "/tags/0/name",
            json!("Motor"),
            "tags[2]: the name Motor is used twice",
        ),
        (
            "/tags/0/address",
            json!("X1"),
            "tags[0]: expected an address",
        ),
        (
            "/tags/0/address",
            json!("I128"),
            "I128 is outside the allocated memory (I0 to I127)",
        ),
        (
            "/tags/0/type",
            json!("word"),
            "tags[0]: I, Q and M are bool",
        ),
        ("/program/name", json!(" "), "program.name"),
        ("/program/networks", json!([]), "networks: 1 to 200"),
        (
            "/program/networks/0/logic",
            json!("I0 & TON(T64, 1s) -> Q0"),
            "T64: only 64 are allocated",
        ),
        (
            "/program/networks/0/logic",
            json!("C70 -> Q0"),
            "C70: only 64 counters",
        ),
        (
            "/program/networks/0/logic",
            json!("I0 -> R1024.1"),
            "R1024.1 is outside",
        ),
        ("/initialValues/Temp", json!(70000), "0 to 65535"),
        ("/initialValues/Temp", json!(-1), "whole number"),
        ("/initialValues/Stop_PB", json!(2), "a bit takes 0 or 1"),
        ("/modbusMap/entries/0/address", json!(10), "overlapping"),
        ("/modbusMap/entries/1/count", json!(0), "count must be"),
        ("/modbusMap/entries/1/count", json!(1001), "count must be"),
        (
            "/modbusMap/entries/1/plc",
            json!("R3.1"),
            "give the whole word",
        ),
        (
            "/modbusMap/entries/1/plc",
            json!("R4095"),
            "behind the PLC memory",
        ),
        (
            "/modbusMap/entries/1/address",
            json!(65535),
            "behind Modbus address",
        ),
    ] {
        let mut project = motor();
        let (parent, field) = path.rsplit_once('/').unwrap();
        project.pointer_mut(parent).unwrap()[field] = value;
        let found = text(&checked(project).errors);
        assert!(found.contains(expected), "{path}: {found}");
    }
    let twice = program(&["I0 & TON(T0, 1s) -> Q0", "I1 & TOF(T0, 1s) -> Q1"]);
    assert!(text(&checked(twice).errors).contains("timer T0 used twice"));
    let read_only = json!({"modbusMap": {"entries": [
        {"plc": "I0", "address": 0, "writable": true}]}});
    assert!(text(&checked(read_only).errors).contains("can only read"));
    assert!(text(&checked(json!({})).errors).contains("give a program"));
}

#[test]
fn check_warns_about_mistakes_that_compile() {
    for (logic, expected) in [
        (
            &["I0 -> Q0", "I1 -> Q0"][..],
            "networks[1]: Q0 already has a coil in networks[0]",
        ),
        (&["R1 > R2 -> Q0"], "R2 is read, but nothing writes it"),
        (&["I0 -> DIV(R1, R2, R3)"], "dividing by it stops the PLC"),
        (&["T5 -> Q0"], "no block has the number T5"),
        (&["I0 -> I5"], "I5 is an input, and the program writes it"),
        (&["I0 -> MOVE(R1, R2048)"], "belongs to the controller"),
    ] {
        let done = checked(program(logic));
        let found = text(&done.warnings) + &text(&done.errors);
        assert!(found.contains(expected), "{logic:?}: {found}");
    }
    let mut fought = motor();
    fought["modbusMap"]["entries"][0] = json!({"plc": "Q0", "address": 0, "writable": true});
    let found = text(&checked(fought).warnings);
    assert!(found.contains("clients may write Q0"), "{found}");
    // A register that a client may write is not forgotten.
    let command = json!({"program": networks(&["M5 -> Q0"]),
        "modbusMap": {"entries": [{"plc": "M0", "count": 8, "address": 0, "writable": true}]}});
    assert_eq!(text(&checked(command).warnings), "");
}

/// A map that a client asks for costs the server a bounded amount of work, also
/// when each address grows into sixteen.
#[test]
fn check_bounds_a_huge_map() {
    for table in ["holding", "coil"] {
        let entries: Vec<Value> = (0..300)
            .map(|i| json!({"plc": "R0", "table": table, "address": i, "count": 1000}))
            .collect();
        let done = checked(json!({"modbusMap": {"entries": entries}}));
        let found = text(&done.errors);
        assert!(found.contains("at most 20000"), "{table}: {found}");
        assert!(done.map.is_none());
    }
}

#[test]
fn check_puts_the_worst_warning_first() {
    let mut logic: Vec<String> = (0..120).map(|i| format!("M{i} -> Q{i}")).collect();
    logic.push("I0 -> DIV(R1, R2, R3)".into());
    let logic: Vec<&str> = logic.iter().map(String::as_str).collect();
    let report = checked(program(&logic)).report();
    let warnings = report["warnings"].as_array().unwrap();
    assert!(warnings[0]["message"]
        .as_str()
        .unwrap()
        .contains("dividing"));
    assert_eq!(warnings[50]["message"], "and 72 more");
}

#[test]
fn check_keeps_a_network_that_is_switched_off() {
    let done = checked(json!({"program": {"name": "x", "networks": [
        {"logic": "I0 -> Q0"}, {"logic": "I1 -> Q0", "enabled": false}]}}));
    assert_eq!(text(&done.warnings), "");
    let rungs = done.program.unwrap().rungs;
    assert_eq!((rungs[0].enabled, rungs[1].enabled), (true, false));
}

/// The answers repeat names, so a name must not be long.
#[test]
fn check_refuses_an_address_with_endless_zeros() {
    let long = format!("R{}1", "0".repeat(5000));
    let done = checked(json!({"modbusMap": {"entries": [{"plc": long, "address": 0}]}}));
    let found = text(&done.errors);
    assert!(!found.is_empty() && found.len() < 300, "{found}");
}

#[test]
fn proposal_that_is_being_applied_is_not_replaced() {
    let memory = PlcMemory::new().into_arc();
    let shop = workshop(&memory, &SymbolTable::new());
    let first = shop.submit("claude", "one", "s", checked(motor()));
    shop.decide(&first, Decision::Claim, "").unwrap();
    let before = shop.revision();
    let second = shop.submit("claude", "two", "s", checked(motor()));
    assert!(shop.revision() > before);
    // Loading failed once, then it worked.
    shop.decide(&first, Decision::Release, "").unwrap();
    shop.decide(&first, Decision::Claim, "").unwrap();
    assert!(shop.decide(&first, Decision::Reject, "").is_err());
    let detail = shop.decide(&first, Decision::Applied, "").unwrap();
    assert_eq!(
        detail.unwrap(),
        "P1 client=claude networks=2 tags=6 modbus=3"
    );
    let left = shop.proposals();
    assert_eq!(left[0].id, second);
    assert_eq!(shop.waiting(), 1);
    // What is decided takes no room any more.
    assert!(left[1].program.is_none() && left[1].networks.is_empty());
}

// ---------------------------------------------------------------------------
// Test run
// ---------------------------------------------------------------------------

fn run(project: Value, scenario: Value) -> Result<Value, Finding> {
    let done = checked(project);
    assert_eq!(text(&done.errors), "");
    let scenario: Scenario = serde_json::from_value(scenario).unwrap();
    run_scenario(&done, &scenario)
}

#[test]
fn run_follows_the_scenario() {
    let steps = json!([
        {"runMs": 100, "expect": {"Motor": 0}},
        {"set": {"Start_PB": 1}, "runMs": 20, "expect": {"Motor": true}},
        {"set": {"Start_PB": 0}, "runMs": 1000, "expect": {"Motor": 1, "Temp_Max": 80}},
        {"set": {"Temp": 81}, "runMs": 40, "expect": {"Motor": 0, "Hot": 1}},
        {"set": {"Temp": 20}, "runMs": 40, "expect": {"Motor": 1}},
    ]);
    let result = run(motor(), json!({"steps": steps, "watch": ["Motor", "Temp"]})).unwrap();
    assert_eq!(result["passed"], false);
    let passed: Vec<bool> = (0..5)
        .map(|i| result["steps"][i]["passed"] == true)
        .collect();
    assert_eq!(passed, [true, true, true, true, false]);
    assert_eq!(
        result["steps"][4]["failed"],
        json!([{"name": "Motor", "expected": 1, "actual": 0}])
    );
    assert_eq!(result["steps"][3]["watch"], json!({"Motor": 0, "Temp": 81}));
    assert_eq!(
        result["changes"],
        json!([
            {"atMs": 120, "name": "Motor", "value": 1},
            {"atMs": 1160, "name": "Motor", "value": 0},
        ])
    );
}

#[test]
fn run_counts_time_and_tells_of_a_fault() {
    let timer = program(&["I0 & TON(T0, 2s) -> Q0"]);
    let steps = json!([
        {"set": {"I0": 1}, "runMs": 1980, "expect": {"Q0": 0, "TV0": 1980}},
        {"runMs": 20, "expect": {"Q0": 1, "T0": 1}},
    ]);
    let result = run(timer, json!({"steps": steps})).unwrap();
    assert_eq!(result["passed"], true, "{result}");

    let steps = json!([{"runMs": 100}, {"set": {"I0": 1}, "runMs": 100}]);
    for (logic, reason) in [
        ("I0 -> DIV(R1, R2, R3)", "divide by zero"),
        ("I0 -> SUB(R1, R4, R3)", "below 0"),
    ] {
        let mut project = program(&[logic]);
        project["initialValues"] = json!({"R4": 1});
        let result = run(project, json!({"steps": steps})).unwrap();
        assert_eq!(result["passed"], false);
        assert_eq!(
            (&result["fault"]["step"], &result["fault"]["atMs"]),
            (&json!(1), &json!(120))
        );
        assert!(result["fault"]["reason"].as_str().unwrap().contains(reason));
    }
}

#[test]
fn run_refuses_what_it_cannot_do() {
    let endless = json!([{"runMs": 600_000}, {"runMs": 600_000}]);
    for (scenario, at) in [
        (json!({"steps": []}), "steps"),
        (json!({"cycleMs": 1, "steps": [{"runMs": 1}]}), "cycleMs"),
        (json!({"steps": endless}), "steps"),
        (
            json!({"steps": [{"runMs": 1, "expect": {"Nope": 1}}]}),
            "steps[0].expect",
        ),
        (
            json!({"steps": [{"runMs": 1, "set": {"Motor": 5}}]}),
            "steps[0].set",
        ),
        (
            json!({"steps": [{"runMs": 1}], "watch": ["R9999"]}),
            "watch",
        ),
        (json!({"steps": [{"runMs": 1}], "watch": ["R1.2"]}), "watch"),
    ] {
        assert_eq!(run(motor(), scenario).unwrap_err().at, at);
    }
}

/// The longest run of a real program stays far from the time limit, so that the
/// limit is there for slow computers only.
#[test]
fn run_of_the_longest_test_is_quick() {
    let tank = include_str!("../../../programs/water_tank_dual_pump.json");
    let tank: LadderProgram = serde_json::from_str(tank).unwrap();
    let logic: Vec<String> = tank
        .rungs
        .iter()
        .map(|r| crate::plc::notation::format_rung(r, &|_| None))
        .collect();
    let logic: Vec<&str> = logic.iter().map(String::as_str).collect();
    let mut project = program(&logic);
    // As the application seeds this program.
    project["initialValues"] = json!({"R100": 500, "R101": 150, "R102": 10, "R105": 200,
        "R106": 700, "R107": 800, "R108": 100, "R110": 1000, "R115": 1, "R116": 60, "I0": 1});
    let started = std::time::Instant::now();
    let result = run(project, json!({"steps": [{"runMs": 600_000}]})).unwrap();
    assert_eq!(result["fault"], Value::Null);
    assert_eq!(result["steps"][0]["atMs"], 600_000);
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_secs(4), "{took:?}");
}

// ---------------------------------------------------------------------------
// The guide
// ---------------------------------------------------------------------------

/// The examples under `## Patterns`: title and networks.
fn patterns() -> Vec<(String, Vec<String>)> {
    let part = GUIDE.split("## Patterns").nth(1).unwrap();
    let part = part.split("\n## ").next().unwrap();
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    let mut fresh = true;
    for line in part.lines() {
        let Some(line) = line.strip_prefix("    ") else {
            fresh = true;
            continue;
        };
        if fresh {
            found.push((line.to_string(), Vec::new()));
            fresh = false;
        } else {
            found.last_mut().unwrap().1.push(line.to_string());
        }
    }
    found
}

/// A pattern as a project; its tags get addresses by how they are used.
fn pattern(title: &str) -> Value {
    let (_, logic) = patterns()
        .into_iter()
        .find(|p| p.0.contains(title))
        .unwrap();
    let words = ["Level", "Level_Start", "Level_Stop"];
    let mut names = std::collections::BTreeSet::new();
    for word in logic
        .join(" ")
        .split(|c: char| !c.is_alphanumeric() && c != '_')
    {
        if crate::plc::notation::is_tag_name(word) && word != "reset" {
            names.insert(word.to_string());
        }
    }
    let tags: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let area = if words.contains(&name.as_str()) {
                "R"
            } else {
                "M"
            };
            json!({"name": name, "address": format!("{area}{}", 100 + i)})
        })
        .collect();
    let logic: Vec<&str> = logic.iter().map(String::as_str).collect();
    json!({"program": networks(&logic), "tags": tags})
}

fn passes(title: &str, steps: Value) {
    let result = run(pattern(title), json!({"steps": steps})).unwrap();
    assert_eq!(result["passed"], true, "{title}: {result:#}");
}

#[test]
fn guide_patterns_do_what_they_say() {
    assert_eq!(patterns().len(), 6);
    passes(
        "Seal-in",
        json!([
            {"set": {"Stop_PB": 1, "Overload_OK": 1}, "runMs": 40, "expect": {"Motor_Run": 0}},
            {"set": {"Start_PB": 1}, "runMs": 40, "expect": {"Motor_Run": 1}},
            {"set": {"Start_PB": 0}, "runMs": 40, "expect": {"Motor_Run": 1}},
            {"set": {"Stop_PB": 0}, "runMs": 40, "expect": {"Motor_Run": 0}},
            {"set": {"Stop_PB": 1}, "runMs": 40, "expect": {"Motor_Run": 0}},
        ]),
    );
    passes(
        "Blinker",
        json!([
            {"runMs": 900, "expect": {"M10": 0}},
            {"runMs": 200, "expect": {"M10": 1}},
            {"runMs": 800, "expect": {"M10": 1}},
            {"runMs": 200, "expect": {"M10": 0}},
            {"runMs": 1000, "expect": {"M10": 1}},
        ]),
    );
    passes(
        "Hysteresis",
        json!([
            {"set": {"Level_Start": 80, "Level_Stop": 20, "Level": 50}, "runMs": 40, "expect": {"Pump_Request": 0}},
            {"set": {"Level": 80}, "runMs": 40, "expect": {"Pump_Request": 1}},
            {"set": {"Level": 50}, "runMs": 40, "expect": {"Pump_Request": 1}},
            {"set": {"Level": 20}, "runMs": 40, "expect": {"Pump_Request": 0}},
            {"set": {"Level": 50}, "runMs": 40, "expect": {"Pump_Request": 0}},
        ]),
    );
    passes(
        "Take turns",
        json!([
            {"set": {"Pump_Request": 1}, "runMs": 100, "expect": {"Pump2_Next": 0}},
            {"set": {"Pump_Request": 0}, "runMs": 100, "expect": {"Pump2_Next": 1}},
            {"set": {"Pump_Request": 1}, "runMs": 100, "expect": {"Pump2_Next": 1}},
            {"set": {"Pump_Request": 0}, "runMs": 100, "expect": {"Pump2_Next": 0}},
        ]),
    );
    passes(
        "Latched alarm",
        json!([
            {"set": {"Motor_Run": 1}, "runMs": 2900, "expect": {"Alarm": 0}},
            {"runMs": 200, "expect": {"Alarm": 1}},
            {"set": {"Ack_PB": 1}, "runMs": 40, "expect": {"Alarm": 1}},
            {"set": {"Ack_PB": 0, "Feedback": 1}, "runMs": 40, "expect": {"Alarm": 1}},
            {"set": {"Ack_PB": 1}, "runMs": 40, "expect": {"Alarm": 0}},
        ]),
    );
    let mut steps = Vec::new();
    for count in 1..=10 {
        steps.push(
            json!({"set": {"Part_Sensor": 1}, "runMs": 40, "expect": {"Batch_Done": count / 10}}),
        );
        steps.push(json!({"set": {"Part_Sensor": 0}, "runMs": 40, "expect": {"CV0": count}}));
    }
    steps.push(json!({"set": {"Reset_PB": 1}, "runMs": 40, "expect": {"Batch_Done": 0, "CV0": 0}}));
    passes("Count parts", json!(steps));
}

/// Every word of the notation that the guide shows in its tables is one.
#[test]
fn guide_examples_parse() {
    for example in [
        "(Start_PB | Motor_Run) & Stop_PB & !Fault -> Motor_Run",
        "TOF(T1, 500ms)",
        "RTO(T2, 10s, reset=M1)",
        "CTU(C0, 5, reset=I3)",
        "CTD(C1, 5, load=I4)",
    ] {
        assert!(GUIDE.contains(example), "{example}");
        let any = |_: &str| crate::plc::notation::parse_address("M1");
        crate::plc::notation::parse(example, "n", &any).unwrap();
    }
    assert!(GUIDE.contains("R2048 to R3583"));
    assert!(GUIDE.len() < 20_000);
}

// ---------------------------------------------------------------------------
// Over the socket
// ---------------------------------------------------------------------------

fn with(asset: Value, project: Value) -> Value {
    let mut arguments = json!({"assetId": "plc-sim", "project": project});
    for (name, value) in asset.as_object().unwrap() {
        arguments[name] = value.clone();
    }
    arguments
}

#[tokio::test]
async fn tools_take_a_project_from_the_guide_to_the_user() {
    let lab = Lab::new().await;
    lab.engine.load_program(compile(demo_program()).unwrap());
    lab.scanned();
    let before = fingerprint(&lab);
    let call = |tool: &'static str, arguments: Value| lab.call(ENGINEER, tool, arguments);
    let asset = json!({"assetId": "plc-sim"});

    let guide = call("get_engineering_guide", json!({})).await;
    assert_conforms("get_engineering_guide", guide.data());
    let project = call("get_project", asset.clone()).await;
    assert_conforms("get_project", project.data());
    let first = &project.data()["program"]["networks"][0]["logic"];
    assert!(first.as_str().unwrap().contains(" -> "), "{first}");

    let good = call("check_project", with(json!({}), motor())).await;
    assert_conforms("check_project", good.data());
    assert_eq!(good.data()["ok"], true);
    let scenario = json!({"steps": [{"set": {"Start_PB": 1}, "runMs": 40, "expect": {"Motor": 1}}],
        "watch": ["Motor"]});
    let tested = call("test_program", with(json!({"scenario": scenario}), motor())).await;
    assert_conforms("test_program", tested.data());
    assert_eq!(tested.data()["passed"], true);

    let words = json!({"title": "Motor", "summary": "Pierwsza linia\nDruga"});
    let sent = call("submit_proposal", with(words.clone(), motor())).await;
    assert_conforms("submit_proposal", sent.data());
    assert_eq!(sent.data()["accepted"], true);
    let id = sent.data()["proposalId"].clone();
    let ask = json!({"assetId": "plc-sim", "proposalId": id});
    let state = call("get_proposal", ask.clone()).await;
    assert_conforms("get_proposal", state.data());
    assert_eq!(state.data()["state"], "pending");
    // Whatever the client did, the simulator is as it was.
    assert_eq!(fingerprint(&lab), before);

    let waiting = lab.workshop.proposals().remove(0);
    assert_eq!(waiting.client, "engineer");
    assert_eq!(waiting.summary, "Pierwsza linia\nDruga");
    assert_eq!(
        waiting.networks[0],
        "(Start_PB | Motor) & Stop_PB & !Hot -> Motor"
    );
    lab.workshop
        .decide(&waiting.id, Decision::Reject, "za mało\r\nsieci")
        .unwrap();
    let state = call("get_proposal", ask.clone()).await;
    assert_eq!(state.data()["state"], "rejected");
    assert_eq!(state.data()["note"], "za mało  sieci");
    assert!(lab
        .workshop
        .decide(&waiting.id, Decision::Claim, "")
        .is_err());

    // A newer proposal takes the place of the one that waits.
    call("submit_proposal", with(words.clone(), motor()))
        .await
        .data();
    call("submit_proposal", with(words, motor())).await.data();
    assert_eq!(lab.workshop.waiting(), 1);
}

#[tokio::test]
async fn tools_say_what_to_mend() {
    let lab = Lab::new().await;
    let call = |tool: &'static str, arguments: Value| lab.call(ENGINEER, tool, arguments);
    let misspelt =
        json!({"program": {"name": "x", "networks": [{"logic": "I0 -> Q0", "coment": ""}]}});
    let wrong = program(&["I0 -> Q0 Q1"]);
    let steps = json!({"steps": [{"runMs": 1}]});
    let words = json!({"title": "t", "summary": "s"});
    for (project, part) in [(misspelt, "coment"), (wrong, "end of the network")] {
        let check = call("check_project", with(json!({}), project.clone())).await;
        assert_conforms("check_project", check.data());
        assert_eq!(check.data()["ok"], false);
        let test = json!({"scenario": steps});
        let test = call("test_program", with(test, project.clone())).await;
        assert_conforms("test_program", test.data());
        assert_eq!(test.data()["ran"], false);
        let sent = call("submit_proposal", with(words.clone(), project)).await;
        assert_conforms("submit_proposal", sent.data());
        assert_eq!(sent.data()["accepted"], false);
        for reply in [check, test, sent] {
            let message = reply.data()["errors"][0]["message"].as_str().unwrap();
            assert!(message.contains(part), "{message}");
        }
    }
    assert!(lab.workshop.proposals().is_empty());
}

#[tokio::test]
async fn tools_of_an_engineer_are_hidden_from_the_others() {
    let lab = Lab::new().await;
    for token in [VIEWER, LIMITED] {
        for tool in [
            "get_engineering_guide",
            "get_project",
            "check_project",
            "test_program",
            "submit_proposal",
            "get_proposal",
            "tia_status",
            "tia_preview_transfer",
            "tia_read_program",
            "tia_request_transfer",
            "tia_get_transfer",
        ] {
            let reply = lab.call(token, tool, with(json!({}), motor())).await;
            assert_eq!(reply.body["error"]["code"], -32602, "{tool}");
        }
    }
    let list = lab.rpc(ENGINEER, "tools/list", json!({})).await;
    let tools = list.body["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 15);
    let writes: Vec<&str> = tools
        .iter()
        .filter(|t| t["annotations"]["readOnlyHint"] != true)
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(writes, ["submit_proposal", "tia_request_transfer"]);
    // A proposal belongs to the client that sent it.
    let foreign = checked(motor());
    let id = lab.workshop.submit("somebody", "t", "s", foreign);
    let ask = json!({"assetId": "plc-sim", "proposalId": id});
    assert_eq!(
        lab.call(ENGINEER, "get_proposal", ask).await.error(),
        "ACCESS_DENIED"
    );
}

/// What `get_project` gives can be sent back as it is.
#[test]
fn current_project_can_be_sent_back() {
    let memory = PlcMemory::new().into_arc();
    let symbols = SymbolTable::new();
    let engine = PlcEngine::new(Arc::clone(&memory));
    let tank = include_str!("../../../programs/water_tank_dual_pump.json");
    engine.load_program(compile(serde_json::from_str(tank).unwrap()).unwrap());
    let map = ModbusMap::new();
    let tank_map = include_str!("../../../programs/water_tank_modbus_map.json");
    let tank_map: ModbusMapSnapshot = serde_json::from_str(tank_map).unwrap();
    let addresses = |map: &ModbusMapSnapshot| -> usize {
        map.entries.iter().map(|e| usize::from(e.length)).sum()
    };
    let count = addresses(&tank_map);
    map.set_all(tank_map).unwrap();
    let workshop = Workshop::new(engine, symbols, map, MemoryConfigStore::new(), memory);
    let current = workshop.current();
    let project = json!({"program": current["program"], "modbusMap": current["modbusMap"]});
    let spec: ProjectSpec = serde_json::from_value(project).unwrap();
    let done = workshop.check(&spec);
    assert_eq!(text(&done.errors), "");
    assert_eq!(done.program.unwrap().rungs.len(), 50);
    assert_eq!(addresses(&done.map.unwrap()), count);
}

/// A client only asks for a transfer; the user decides.
#[tokio::test]
async fn a_transfer_to_tia_portal_waits_for_the_user() {
    let lab = Lab::new().await;
    let target = json!({"processId": 4, "version": 19, "cpu": "PLC_1"});
    let ask = json!({
        "assetId": "plc-sim", "direction": "to_tia", "target": target, "title": "t", "summary": "s",
    });
    let sent = lab
        .call(ENGINEER, "tia_request_transfer", ask.clone())
        .await;
    assert_conforms("tia_request_transfer", sent.data());
    let id = sent.data()["transferId"].as_str().unwrap().to_string();
    let state = json!({"assetId": "plc-sim", "transferId": id});
    let reply = lab.call(ENGINEER, "tia_get_transfer", state.clone()).await;
    assert_conforms("tia_get_transfer", reply.data());
    assert_eq!(reply.data()["state"], "pending");
    // A newer request takes back the older one, which nobody can start any more.
    lab.call(ENGINEER, "tia_request_transfer", ask).await;
    assert!(lab.workshop.tia.decide(&id, true, "").is_err());
    let reply = lab.call(ENGINEER, "tia_get_transfer", state).await;
    assert_eq!(reply.data()["state"], "superseded");
    assert!(lab.workshop.tia.decide("T2", false, "nie teraz").is_ok());
    // Without a project for Siemens there is nothing to show.
    let look = json!({"assetId": "plc-sim", "target": target});
    let reply = lab.call(ENGINEER, "tia_preview_transfer", look).await;
    assert_conforms("tia_preview_transfer", reply.data());
    assert!(reply.data()["error"]
        .as_str()
        .unwrap()
        .starts_with("NOT_SIEMENS"));
}

#[tokio::test]
async fn a_project_for_siemens_is_shown_in_its_notation() {
    let lab = Lab::new().await;
    lab.workshop
        .tia
        .set_project(Some(crate::tia::model::Project::default()));
    let asset = json!({"assetId": "plc-sim"});
    let project = lab.call(ENGINEER, "get_project", asset).await;
    assert_conforms("get_project", project.data());
    assert_eq!(project.data()["controller"], "siemens");
    let logic = json!({"program": {"name": "S", "networks": [
        {"logic": "%I0.0 & %MW10 > 100 -> MOVE(5, %MW12), %Q0.1"},
    ]}});
    let checked = checked(logic);
    assert!(checked.errors.is_empty(), "{:?}", checked.errors);
}
