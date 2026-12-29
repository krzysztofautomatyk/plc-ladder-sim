//! Differences and joining, without a repository.

use super::*;
use crate::github::project::{changes, merge, stable, write, Area};

fn join(base: &Value, ours: &Value, theirs: &Value) -> project::Merged {
    let [base, ours, theirs] = [base, ours, theirs].map(|p| stable(p.clone()));
    merge(&base, &ours, &theirs, &BTreeMap::new())
}

#[test]
fn the_text_is_the_same_whatever_the_order_of_the_keys() {
    let one = parse(r#"{"id":"p","tags":[],"name":"x","seeds":[{"v":0.1}]}"#).unwrap();
    let two = parse(r#"{"seeds":[{"v":0.1}],"name":"x","tags":[],"id":"p"}"#).unwrap();
    let text = write(&one).unwrap();
    assert_eq!(text, write(&two).unwrap());
    assert!(text.ends_with("}\n"));
    // Numbers survive being read and written again.
    let real = parse(r#"{"a":[0.30000000000000004,1e-7,3.4028234663852886e38]}"#).unwrap();
    assert_eq!(parse(&write(&real).unwrap()).unwrap(), real);
}

#[test]
fn a_file_of_the_first_version_keeps_its_only_program() {
    let old = json!({"name": "x", "program": {"rungs": []}, "savedAt": "y"});
    assert_eq!(stable(old), json!({"name": "x", "program": {"rungs": []}}));
    let new = json!({"programs": [{"id": "a"}], "program": {"rungs": []}});
    assert_eq!(stable(new), json!({"programs": [{"id": "a"}]}));
}

#[test]
fn networks_are_named_by_their_place() {
    let old = sample(
        vec![program("a", "Motor", vec![rung("r1", 1), rung("r2", 2)])],
        vec![],
    );
    let new = sample(
        vec![program("a", "Motor", vec![rung("r3", 3), rung("r1", 1)])],
        vec![],
    );
    let found = changes(&stable(old), &stable(new));
    let networks: Vec<_> = found[0]
        .networks
        .iter()
        .map(|n| (n.number, n.kind))
        .collect();
    assert_eq!(networks, [(1, Kind::Added), (2, Kind::Removed)]);
}

#[test]
fn every_part_of_a_project_is_seen() {
    let old = stable(first());
    for (key, value, area) in [
        ("modbusMap", json!({"entries": [1]}), Area::Modbus),
        ("seeds", json!([1]), Area::Memory),
        ("tiaImport", json!({"id": "x"}), Area::Import),
        ("name", json!("Inna"), Area::Project),
        ("somethingNew", json!(1), Area::Project),
    ] {
        let mut new = old.clone();
        new[key] = value;
        let found = changes(&old, &new);
        assert_eq!(found.len(), 1, "{key}");
        assert_eq!((found[0].area, found[0].name.as_str()), (area, key));
    }
    // Also another order alone.
    let two = |a, b| stable(sample(vec![], vec![tag(a, a, 1), tag(b, b, 2)]));
    let mut turned = two("x", "y");
    turned["tags"].as_array_mut().unwrap().reverse();
    assert_eq!(changes(&two("x", "y"), &turned)[0].name, "order");
}

#[test]
fn a_thing_removed_here_and_changed_there_is_a_question() {
    let base = first();
    let ours = sample(vec![], vec![tag("t1", "Start", 1)]);
    let theirs = sample(
        vec![program("a", "Motor", vec![rung("r1", 9)])],
        vec![tag("t1", "Start", 1)],
    );
    let merged = join(&base, &ours, &theirs);
    assert_eq!(merged.conflicts.len(), 1);
    assert_eq!(
        (merged.conflicts[0].ours, merged.conflicts[0].theirs),
        (Kind::Removed, Kind::Changed)
    );
    // Removed on one side only: gone.
    assert_eq!(join(&base, &base, &ours).project["programs"], json!([]));
    assert_eq!(join(&base, &ours, &base).project["programs"], json!([]));
}

#[test]
fn two_new_tags_with_one_name_both_stay() {
    let base = sample(vec![], vec![]);
    let ours = sample(vec![], vec![tag("a", "Stop", 1)]);
    let theirs = sample(vec![], vec![tag("b", "stop", 2)]);
    let merged = join(&base, &ours, &theirs);
    assert!(merged.conflicts.is_empty());
    assert_eq!(
        merged.project["tags"],
        json!([tag("a", "Stop", 1), tag("b", "stop_2", 2)])
    );
    assert_eq!(merged.renamed, ["stop → stop_2"]);
}

#[test]
fn the_import_follows_the_main_program() {
    let with = |id: &str| {
        let mut p = sample(vec![], vec![]);
        p["programs"] = json!([{"id": "m", "kind": "main", "name": "Main", "program": {"metadata": {"tia:mirror": id}}}]);
        p["tiaImport"] = json!({"id": id, "data": id});
        p
    };
    let merged = join(&with("one"), &with("one"), &with("two"));
    assert!(merged.conflicts.is_empty());
    assert_eq!(merged.project["tiaImport"]["data"], "two");
}

#[test]
fn an_import_that_is_not_on_this_computer_is_taken_from_the_last_version() {
    let place = Place::new();
    place.repository("ola/linia");
    let (ola, tia) = (place.computer("ola"), TiaService::default());
    let id = "0123456789abcdef0123456789abcdef";
    let mut project = first();
    project["programs"] = json!([{"id": "m", "kind": "main", "name": "Main", "program": {"metadata": {"tia:mirror": id}}}]);
    ola.connect(&project.to_string(), "ola/linia", TOKEN)
        .unwrap();
    assert!(link(&ola, &project).import_missing);
    let mut full = project.clone();
    full["tiaImport"] = json!({"id": id, "data": "eA=="});
    ola.commit(&full.to_string(), "Z importem", &tia).unwrap();
    let here = link(&ola, &project);
    assert!(!here.import_missing);
    assert!(here.changes.is_empty());
}
