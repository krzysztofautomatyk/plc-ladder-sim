//! Tests of the sets of values that a button on the drawing writes: all of them or none,
//! once and not held, and only what the user has approved.

use super::plant::{Fault, Plan, ValueSet, MAX_SETS, MAX_SET_VALUES};
use super::scene::{self, Change, Settings, Texts};
use super::sim::{Action, Applied, Simulator};
use crate::tia::mirror::Mirror;
use serde_json::{json, Value};
use std::sync::Arc;

fn mirror() -> Mirror {
    let member = |name: &str, kind: &str| json!({"name": name, "type": kind});
    let members = json!([
        member("auto", "Bool"),
        member("speed", "Int"),
        member("ratio", "Real"),
        member("wait", "Time"),
        member("text", "String"),
        member("bound", "Bool"),
        member("lost", "Bool")
    ]);
    serde_json::from_value(json!({"format": 1, "cpus": [{"name": "PLC", "items": [
        {"id": 1, "kind": "block", "class": "GlobalDB", "language": "DB", "name": "D", "number": 1,
            "body": {"sections": [{"name": "Static", "members": members}]}},
        {"id": 2, "kind": "block", "class": "OB", "number": 1, "name": "Main", "language": "SCL",
            "body": {"facts": {"SecondaryType": "ProgramCycle"},
                "networks": [{"language": "SCL", "text": "\"D\".lost := FALSE;"}]}}]}]}))
    .unwrap()
}

fn set(values: Value) -> ValueSet {
    serde_json::from_value(json!({"id": "s1", "name": "Automat", "values": values})).unwrap()
}

fn plan(set: &ValueSet) -> Plan {
    Plan {
        sets: vec![set.clone()],
        ..Plan::default()
    }
}

/// A paused CPU whose plant has this set.
fn paused(set: &ValueSet) -> Arc<Simulator> {
    let sim = Simulator::new();
    sim.load(&mirror(), "x", 0).unwrap();
    sim.plant(Some(plan(set))).unwrap();
    sim.control(Action::Step).unwrap();
    sim
}

fn read(sim: &Simulator, name: &str) -> String {
    let all = sim.read(&[format!("\"D\".{name}")]).unwrap();
    all[0].as_ref().unwrap().value.clone()
}

fn why(done: &Applied) -> Vec<(&str, &str)> {
    assert!(done.values.is_empty(), "with a refusal nothing is written");
    done.refused
        .iter()
        .map(|r| (r.to.as_str(), r.why))
        .collect()
}

#[test]
fn a_set_is_written_at_once_and_can_be_taken_back() {
    let all = set(json!([
        {"to": "\"D\".auto", "value": "TRUE"}, {"to": "\"D\".speed", "value": "120"},
        {"to": "\"D\".ratio", "value": "1,5"}, {"to": "\"D\".wait", "value": "2s"},
        {"to": "\"D\".text", "value": "ab"}]));
    let sim = paused(&all);
    sim.write("\"D\".ratio", "0.1").unwrap();
    sim.write("\"D\".text", "it's 'x'").unwrap();
    let names = ["auto", "speed", "ratio", "wait", "text"];
    let before = names.map(|n| read(&sim, n));
    let done = sim.apply_set(&all).unwrap();
    assert!(done.refused.is_empty());
    let ratio = ("\"D\".ratio".into(), "0.1".into(), "1.5".into());
    assert_eq!((done.values.len(), &done.values[2]), (5, &ratio));
    let after = names.map(|n| read(&sim, n));
    assert_eq!(after, ["TRUE", "120", "1.5", "T#2s", "'ab'"]);
    let status = sim.status();
    assert_eq!(status.set.as_deref(), Some("s1"));
    assert!(status.forces.is_empty(), "written, not held");
    // A second click changes nothing, and the way back still leads to the beginning.
    sim.apply_set(&all).unwrap();
    let (id, back) = sim.take_set_back().unwrap();
    assert_eq!((id.as_str(), back.values.len()), ("s1", 5));
    assert_eq!(names.map(|n| read(&sim, n)), before);
    assert!(sim.status().set.is_none() && sim.take_set_back().is_err());
}

#[test]
fn what_was_written_is_known_after_the_set_has_changed() {
    let all = set(json!([{"to": "\"D\".auto", "value": "TRUE", "origin": "safety"}]));
    let sim = paused(&all);
    sim.apply_set(&all).unwrap();
    sim.plant(Some(Plan::default())).unwrap();
    let status = sim.status();
    assert_eq!(
        status.written,
        [("\"D\".auto".to_string(), "safety".to_string())]
    );
    sim.take_set_back().unwrap();
    assert_eq!(read(&sim, "auto"), "FALSE");
    assert!(sim.status().written.is_empty());
}

#[test]
fn one_value_that_does_not_go_keeps_all_of_them_out() {
    let all = set(json!([
        {"to": "\"D\".speed", "value": "5"}, {"to": "\"D\".none", "value": "1"},
        {"to": "\"D\".auto", "value": "maybe"}, {"to": "\"D\".ratio", "value": "2"},
        {"to": "\"D\" . speed", "value": "6"}]));
    let sim = paused(&all);
    sim.force("\"D\".ratio", Some("9")).unwrap();
    let done = sim.apply_set(&all).unwrap();
    let told = why(&done);
    assert_eq!(told[0], ("\"D\".none", "missing"));
    assert_eq!(told[1], ("\"D\".auto", "value"));
    assert_eq!(told[2], ("\"D\".ratio", "forced"));
    assert_eq!(read(&sim, "speed"), "0");
    assert!(sim.status().set.is_none());
}

#[test]
fn what_is_held_now_is_not_written_back() {
    let all = set(json!([{"to": "\"D\".speed", "value": "5"}]));
    let sim = paused(&all);
    sim.apply_set(&all).unwrap();
    sim.force("\"D\".speed", Some("7")).unwrap();
    let (_, back) = sim.take_set_back().unwrap();
    assert_eq!(why(&back), [("\"D\".speed", "forced")]);
    sim.release_all().unwrap();
    assert!(sim.take_set_back().unwrap().1.refused.is_empty());
    assert_eq!(read(&sim, "speed"), "0");
}

#[test]
fn a_set_needs_a_working_cpu_and_the_yes_of_the_user() {
    let all = set(json!([{"to": "\"D\".auto", "value": "1"}]));
    let sim = Simulator::new();
    assert!(sim.apply_set(&all).is_err());
    sim.load(&mirror(), "x", 0).unwrap();
    sim.plant(Some(plan(&all))).unwrap();
    let told = |set: &ValueSet| sim.apply_set(set).unwrap_err();
    assert!(told(&all).starts_with("S7_NOT_RUNNING"));
    sim.control(Action::Step).unwrap();
    // The window shows another state than the CPU has.
    let mut other = all.clone();
    other.values[0].value = "0".into();
    assert!(told(&other).starts_with("S7_SET_CHANGED"));
    other.id = "s2".into();
    assert!(told(&other).starts_with("S7_NO_SET"));
    let mut offered = all.clone();
    offered.proposed = true;
    sim.plant(Some(plan(&offered))).unwrap();
    assert!(told(&offered).starts_with("S7_SET_PROPOSED"));
    assert_eq!(read(&sim, "auto"), "FALSE");
    sim.plant(Some(plan(&all))).unwrap();
    sim.apply_set(&all).unwrap();
    sim.control(Action::Stop).unwrap();
    assert!(sim.take_set_back().is_err());
    // After a restart there is no state to go back to.
    sim.control(Action::Warm).unwrap();
    assert!(sim.status().set.is_none());
}

#[test]
fn the_program_and_the_plant_may_overwrite_a_set() {
    let all = set(json!([
        {"to": "\"D\".lost", "value": "1"}, {"to": "\"D\".bound", "value": "1"},
        {"to": "\"D\".auto", "value": "1"}]));
    let mut machines = plan(&all);
    machines.links =
        serde_json::from_value(json!([{"to": "\"D\".bound", "when": "FALSE"}])).unwrap();
    let sim = Simulator::new();
    sim.load(&mirror(), "x", 0).unwrap();
    let told = sim.plant(Some(machines)).unwrap();
    let told: Vec<_> = told.iter().map(|p| (p.kind, p.place.as_str())).collect();
    assert_eq!(told, [(Fault::Driven, "s1: \"D\".bound")]);
    sim.control(Action::Step).unwrap();
    sim.apply_set(&all).unwrap();
    assert_eq!(
        (read(&sim, "lost"), read(&sim, "bound")),
        ("TRUE".into(), "TRUE".into())
    );
    sim.control(Action::Step).unwrap();
    assert_eq!(
        (read(&sim, "lost"), read(&sim, "bound")),
        ("FALSE".into(), "FALSE".into())
    );
    assert_eq!(read(&sim, "auto"), "TRUE");
}

#[test]
fn another_set_leaves_the_machines_alone() {
    let all = set(json!([{"to": "\"D\".speed", "value": "5"}]));
    let sim = paused(&all);
    sim.apply_set(&all).unwrap();
    sim.plant(Some(Plan::default())).unwrap();
    assert_eq!(read(&sim, "speed"), "5");
    let text = serde_json::to_string(&Plan::default()).unwrap();
    assert!(
        !text.contains("sets"),
        "older versions do not know the list"
    );
}

#[test]
fn a_set_has_limits() {
    let check = |sets: Value| {
        let plant = json!({ "sets": sets }).to_string();
        let hmi = String::new();
        scene::verify(&Texts { plant, hmi })
    };
    let value = |n: usize| json!({"to": format!("v{n}"), "value": "1"});
    let many = |n: usize| (0..n).map(value).collect::<Vec<_>>();
    let sets = |n: usize| -> Value { (0..n).map(|n| json!({"id": n.to_string()})).collect() };
    assert!(check(json!([{"id": "a", "values": many(MAX_SET_VALUES)}])).is_ok());
    assert!(check(json!([{"id": "a", "values": many(MAX_SET_VALUES + 1)}])).is_err());
    assert!(check(sets(MAX_SETS)).is_ok());
    assert!(check(sets(MAX_SETS + 1)).is_err());
    assert!(check(json!([{"id": "a"}, {"id": "a"}])).is_err());
    assert!(check(json!([{"id": ""}])).is_err());
    let twice = json!([{"to": "\"A\"", "value": "1"}, {"to": "\"a\"", "value": "0"}]);
    assert!(check(json!([{"id": "a", "values": twice}])).is_err());
}

#[test]
fn a_client_proposes_sets_and_leaves_approved_ones_alone() {
    let go = |old: &Texts, change: Value| {
        let mut change = change;
        change["list"] = json!("plant.sets");
        let all: Vec<Change> = serde_json::from_value(json!([change])).unwrap();
        let (new, ..) = scene::patch(old, &Settings::default(), &all)?;
        scene::of_client(old, new)
    };
    let one = json!({"id": "a", "name": "A", "values": [{"to": "x", "value": "1"}]});
    let offered = go(&Texts::default(), json!({"put": [one]})).unwrap();
    let sets = |t: &Texts| t.values().unwrap().0["sets"].clone();
    assert_eq!(sets(&offered)[0]["proposed"], true);
    // A proposal may be changed or taken away, and an empty list leaves no trace.
    let mut other = one.clone();
    other["name"] = json!("B");
    let changed = go(&offered, json!({"put": [other]})).unwrap();
    assert_eq!(sets(&changed)[0]["proposed"], true);
    let gone = go(&offered, json!({"remove": ["a"]})).unwrap();
    assert!(!gone.plant.contains("sets"));
    let mine = Texts {
        plant: json!({ "sets": [one] }).to_string(),
        hmi: String::new(),
    };
    assert_eq!(sets(&go(&mine, json!({"put": [one]})).unwrap())[0], one);
    assert!(go(&mine, json!({"put": [other]})).is_err());
    assert!(go(&mine, json!({"remove": ["a"]})).is_err());
    let mut second = one.clone();
    second["id"] = json!("b");
    let more = sets(&go(&mine, json!({"put": [second]})).unwrap());
    assert_eq!((&more[0], &more[1]["proposed"]), (&one, &json!(true)));
}

#[test]
fn a_button_names_a_set_of_the_plant() {
    let mirror = mirror();
    let program = super::build::build(&mirror, &mirror.cpus[0]);
    let item = |id: &str, to: &str| json!({"id": id, "kind": "symbol", "use": "button", "action": {"do": "apply", "to": to}});
    let hmi = json!({"format": 1, "screens": [{"id": "s", "width": 800, "height": 400,
        "items": [item("1", "s1"), item("2", "gone")]}]});
    let hmi = scene::Hmi::read(&hmi).unwrap();
    let told = scene::check(&hmi, &plan(&set(json!([]))), &program);
    let told: Vec<_> = told
        .iter()
        .map(|p| (p.place.as_str(), p.text.as_str()))
        .collect();
    assert_eq!(told, [("s/2", "set gone")]);
}

/// Every set of `S7_PLANT` on the program of `S7_PROJECT`, as if the user had approved it:
/// `cargo test --lib s7_lab_sets -- --ignored --nocapture`.
#[test]
#[ignore = "needs a project"]
fn s7_lab_sets() {
    let (Ok(path), Ok(plan)) = (std::env::var("S7_PROJECT"), std::env::var("S7_PLANT")) else {
        return;
    };
    let mirror: Mirror = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut plan: Plan = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
    plan.sets.iter_mut().for_each(|s| s.proposed = false);
    let sim = Simulator::new();
    sim.load(&mirror, "x", 0).unwrap();
    sim.plant(Some(plan.clone())).unwrap();
    for _ in 0..50 {
        sim.control(Action::Step).unwrap();
    }
    for set in &plan.sets {
        let names: Vec<String> = set.values.iter().map(|v| v.to.clone()).collect();
        let values = || -> Vec<Option<String>> {
            let all = sim.read(&names).unwrap();
            all.into_iter().map(|r| r.map(|r| r.value)).collect()
        };
        let before = values();
        let begun = std::time::Instant::now();
        let done = sim.apply_set(set).unwrap();
        println!(
            "SET {}: {} written, refused {:?}, {:?}",
            set.id,
            done.values.len(),
            done.refused,
            begun.elapsed()
        );
        if !done.refused.is_empty() {
            assert_eq!(values(), before, "with a refusal nothing is written");
            continue;
        }
        let after = values();
        sim.take_set_back().unwrap();
        assert_eq!(values(), before);
        sim.apply_set(set).unwrap();
        for _ in 0..50 {
            sim.control(Action::Step).unwrap();
        }
        for ((name, then), now) in names.iter().zip(&after).zip(values()) {
            if *then != now {
                println!("  {name}: {then:?}, after 50 scans {now:?}");
            }
        }
        println!("  state {:?}", sim.status().state);
    }
}

/// Such a scene can stand in a project file; a client that set the name of the plant used to
/// end the application with it.
#[test]
fn a_scene_that_is_no_object_is_refused() {
    let texts = |plant: &str, hmi: &str| Texts {
        plant: plant.into(),
        hmi: hmi.into(),
    };
    let settings = Settings {
        plant_name: Some("Linia".into()),
        hmi_name: Some("Linia".into()),
        ..Settings::default()
    };
    for bad in [texts("[1]", ""), texts("", "7"), texts("null", "null")] {
        let refused = scene::patch(&bad, &settings, &[]).unwrap_err();
        assert!(refused.starts_with("BAD_SCENE"), "{refused}");
        assert!(scene::of_client(&bad, bad.clone()).is_err());
    }
}
