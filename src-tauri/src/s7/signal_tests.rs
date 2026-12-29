//! Tests of the signals on the drawing: what counts as safety, where a signal is put, what
//! only the user may decide, and which drives a contact stops.

use super::build::build;
use super::exec::Cpu;
use super::plant::{Plan, Plant};
use super::scene::{self, Change, Settings, Texts};
use super::signals::{fill, inventory, map, placed, select, Filter, Signal, MAP};
use crate::tia::mirror::Mirror;
use serde_json::{json, Value};
use std::sync::Arc;

fn tag(name: &str, kind: &str, address: &str, comment: &str) -> Value {
    json!({"name": name, "type": kind, "address": address, "comment": comment})
}

fn module(kind: &str, params: Value, io: &str, start: u64, bits: u64) -> Value {
    json!({"name": kind, "typeName": kind, "params": params,
        "addresses": [{"io": io, "start": start, "bits": bits}]})
}

/// A small line: an ordinary and a fail-safe module, a drive and a panel with a picture.
fn mirror() -> Mirror {
    let things = json!([
        {"kind": "Line", "name": "l1", "x": 10, "y": 100, "width": 300, "height": 1, "points": "10,100 310,100"},
        {"kind": "Button", "name": "b1", "text": "07SH1", "x": 100, "y": 50, "width": 20, "height": 20},
        {"kind": "Button", "name": "b2", "text": "07BG2", "x": 300, "y": 50, "width": 20, "height": 20},
    ]);
    serde_json::from_value(json!({
        "format": 1,
        "devices": [
            {"name": "Szafa", "type": "ET 200SP", "items": [
                module("DI 16x24VDC", json!({}), "Input", 0, 16),
                module("F-DI 8x24VDC", json!({"Failsafe_FDestinationAddress": 5}), "Input", 10, 64)]},
            {"name": "Falownik", "type": "G120", "items": [
                module("CU240E-2 PN-F", json!({}), "Output", 200, 48)]}],
        "cpus": [{"name": "PLC", "items": [
            {"id": 1, "kind": "tags", "name": "Tagi", "body": {"tags": [
                tag("07SH1SH1_1", "Bool", "%I10.0", "Emergency stop"),
                tag("07SH1SH1_2", "Bool", "%I10.4", "Emergency stop"),
                tag("07BG2SG1", "Bool", "%I0.0", "Czujnik"),
                tag("07BG2SG2", "Bool", "%I0.1", "Czujnik"),
                tag("08SH9SH1", "Bool", "%I0.2", "E-Stop pressed"),
                tag("Rezerwa", "Bool", "%I0.3", "spare"),
                tag("07TA1STO", "Bool", "%Q200.0", ""),
                tag("Znacznik", "Bool", "%M0.0", "")]}},
            {"id": 2, "kind": "block", "class": "OB", "number": 1, "name": "Main", "language": "SCL",
                "body": {"facts": {"SecondaryType": "ProgramCycle"},
                    "networks": [{"language": "SCL", "text": ";"}]}}]}],
        "panels": [{"name": "Panel", "items": [{"id": 9, "kind": "screen", "name": "Linia",
            "body": {"screen": {"width": 400, "height": 200, "things": things}}}]}],
    }))
    .unwrap()
}

fn named<'a>(all: &'a [Signal], name: &str) -> &'a Signal {
    all.iter()
        .find(|s| s.name == format!("\"{name}\""))
        .unwrap()
}

fn texts(hmi: &Value) -> Texts {
    Texts {
        plant: String::new(),
        hmi: hmi.to_string(),
    }
}

/// A drawing with one screen and these items.
fn drawing(items: Value) -> Value {
    json!({"format": 1, "screens": [
        {"id": "s", "name": "S", "width": 800, "height": 400, "items": items}]})
}

#[test]
fn only_the_hardware_makes_a_signal_configured_safety() {
    let all = inventory(&mirror(), 0);
    let stop = named(&all, "07SH1SH1_1");
    assert_eq!((stop.safety, stop.what), ("config", "estop"));
    assert_eq!(stop.second, "\"07SH1SH1_2\"", "two channels are one device");
    assert!(all.iter().all(|s| s.name != "\"07SH1SH1_2\""));
    let guess = named(&all, "08SH9SH1");
    assert_eq!((guess.safety, guess.what), ("name", "estop"));
    assert_eq!(named(&all, "07BG2SG1").safety, "");
    let sto = named(&all, "07TA1STO");
    assert_eq!((sto.safety, sto.what), ("config", "sto"));
    assert!(named(&all, "Rezerwa").spare);
    assert!(
        all.iter().all(|s| s.name != "\"Znacznik\""),
        "no memory bits"
    );
}

#[test]
fn a_filter_needs_all_that_it_says_and_known_words() {
    let all = inventory(&mirror(), 0);
    let count = |f: Filter| select(&all, &f, &Default::default()).map(|v| v.len());
    let safety = |s: &str| Filter {
        safety: s.into(),
        ..Filter::default()
    };
    assert_eq!(count(Filter::default()), Ok(5), "spares stay out");
    assert_eq!(count(safety("any")), Ok(3));
    assert_eq!(count(safety("name")), Ok(1));
    assert!(count(safety("sure")).is_err());
    let words = Filter {
        query: "czujnik 0.1".into(),
        ..Filter::default()
    };
    assert_eq!(count(words), Ok(1));
}

#[test]
fn the_map_puts_signals_where_a_panel_shows_them_and_the_rest_beside() {
    let mirror = mirror();
    let all = inventory(&mirror, 0);
    let made = map(&mirror, &all, &Texts::default()).unwrap();
    assert_eq!((made.shown, made.listed, made.left), (4, 2, 0));
    let hmi: Value = serde_json::from_str(&made.hmi).unwrap();
    assert_eq!(placed(&hmi).len(), 5);
    assert_eq!(hmi["screens"][0]["id"], MAP);
    let group = |hmi: &Value, label: &str| {
        let items = hmi["screens"][0]["items"].as_array().unwrap();
        items.iter().find(|i| i["label"] == label).unwrap().clone()
    };
    assert_eq!(group(&hmi, "07BG2")["proposed"], true);
    assert_eq!(map(&mirror, &all, &texts(&hmi)).unwrap(), made);

    // What the user has moved and approved is still there after the next map.
    let mut own = hmi.clone();
    for i in own["screens"][0]["items"].as_array_mut().unwrap() {
        if i["label"] == "07BG2" {
            i["x"] = json!(7);
            i.as_object_mut().unwrap().remove("proposed");
        }
    }
    let after = map(&mirror, &all, &texts(&own)).unwrap();
    let after: Value = serde_json::from_str(&after.hmi).unwrap();
    assert_eq!(group(&after, "07BG2")["x"], 7);
    assert_eq!(placed(&after), placed(&hmi));
}

/// Twin screens and a device with ordinary and safety signals: the choice must not depend on
/// the order in which a set gives its members.
#[test]
fn the_map_is_the_same_every_time() {
    let mut twins = mirror();
    let screens = &mut twins.panels[0].items;
    let mut twin = screens[0].clone();
    twin.name = "Linia_NC".into();
    screens.push(twin);
    let mut all = inventory(&twins, 0);
    for n in 0..4 {
        let mut plain = named(&all, "07BG2SG1").clone();
        plain.name = format!("\"07SH1PF{n}\"");
        all.push(plain);
    }
    let first = map(&twins, &all, &texts(&json!({}))).unwrap();
    for _ in 0..50 {
        assert!(map(&twins, &all, &texts(&json!({}))).unwrap() == first);
    }
}

#[test]
fn a_client_describes_a_group_and_the_signals_come_in() {
    let all = inventory(&mirror(), 0);
    let change = |from: Value| -> Vec<Change> {
        let one = json!({"id": "g", "x": 10, "y": 20, "from": from});
        serde_json::from_value(json!([{"list": "hmi.items", "screen": "s", "fill": [one]}]))
            .unwrap()
    };
    let old = drawing(json!([]));
    let mut changes = change(json!({"unit": "07BG2"}));
    fill(&all, &old, &mut changes).unwrap();
    let (new, ..) = scene::patch(&texts(&old), &Settings::default(), &changes).unwrap();
    let new = scene::of_client(&texts(&old), new).unwrap();
    let (_, hmi) = new.values().unwrap();
    let group = &hmi["screens"][0]["items"][0];
    assert_eq!(group["signals"].as_array().unwrap().len(), 2);
    assert_eq!(group["proposed"], true, "the user has not seen it yet");
    // Nothing fits: that is told and not saved as an empty group.
    assert!(fill(&all, &hmi, &mut change(json!({"unit": "99XX1"}))).is_err());
    let left = json!({"unit": "07BG2", "unplaced": true});
    assert!(fill(&all, &hmi, &mut change(left)).is_err());
}

#[test]
fn a_client_neither_moves_approved_groups_nor_confirms_safety() {
    let group = |x: u32, more: Value| {
        let mut g =
            json!({"id": "g", "kind": "signals", "x": x, "y": 0, "signals": [{"to": "\"A\""}]});
        for (k, v) in more.as_object().unwrap() {
            g[k] = v.clone();
        }
        drawing(json!([g]))
    };
    let new = |v: Value| texts(&v);
    let mine = texts(&group(1, json!({})));
    assert!(scene::of_client(&mine, new(group(1, json!({})))).is_ok());
    assert!(scene::of_client(&mine, new(group(2, json!({})))).is_err());
    assert!(scene::of_client(&mine, new(drawing(json!([])))).is_err());
    // A proposal may be changed, and stays one whatever the client says.
    let offered = texts(&group(1, json!({"proposed": true})));
    let next = scene::of_client(&offered, new(group(2, json!({})))).unwrap();
    assert_eq!(
        next.values().unwrap().1["screens"][0]["items"][0]["proposed"],
        true
    );
    let sure = json!({"signals": [{"to": "\"A\"", "confirmed": "2026-01-01 %I0.0"}]});
    assert!(scene::of_client(&offered, new(group(2, sure))).is_err());
}

#[test]
fn a_contact_that_opens_takes_the_torque_of_its_drives() {
    let plan: Plan = serde_json::from_value(json!({
        "initial": [
            {"to": "\"07SH1SH1_1\"", "value": "TRUE", "origin": "safety", "label": "Stop"},
            {"to": "\"07SH1SH1_2\"", "value": "TRUE", "origin": "safety"},
            {"to": "\"08SH9SH1\"", "value": "TRUE", "origin": "safety"}],
        "links": [{"to": "\"07TA1STO\"", "when": "\"07SH1SH1_1\" AND \"07SH1SH1_2\"", "origin": "safety"}],
        "drives": [
            {"name": "M1", "input": 100, "output": 100, "reference": 1500.0, "highest": 1500.0,
                "up": 1.0, "down": 1.0, "safety": {"input": 200, "output": 200}},
            {"name": "M2", "input": 120, "output": 120, "reference": 1500.0, "highest": 1500.0,
                "up": 1.0, "down": 1.0}]}))
    .unwrap();
    let mirror = mirror();
    let program = Arc::new(build(&mirror, &mirror.cpus[0]));
    let cpu = Cpu::new(Arc::clone(&program), 1_700_000_000_000_000_000, 0);
    let twin = super::sim::Twin {
        clock: cpu.clock,
        zone: cpu.zone,
        cycle_ms: 10,
        saved: cpu.save(),
        forces: Default::default(),
        plant: Some(Plant::new(plan, &program)),
        program,
    };
    let found = super::effects::effects(twin).unwrap();
    let of = |name: &str| {
        let one = found.sources.iter().find(|s| s.name == name).unwrap();
        (one.value.as_str(), one.drives.clone())
    };
    assert_eq!(of("\"07SH1SH1_1\""), ("FALSE", vec!["M1".to_string()]));
    assert_eq!(of("\"08SH9SH1\""), ("FALSE", vec![]));
    assert_eq!(found.unknown, ["M2"], "without a telegram nobody knows");
    assert!(!found.cut);
}
