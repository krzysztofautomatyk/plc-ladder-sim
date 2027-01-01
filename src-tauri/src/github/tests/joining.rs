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

mod blocks {
    use super::*;
    use crate::github::imports::pack;
    use crate::tia::mirror::{Body, Item, Mirror, MirrorCpu, Net};

    fn block(name: &str, number: u32, text: &str) -> Item {
        Item {
            id: number as usize,
            kind: "block".into(),
            name: name.into(),
            class: "FC".into(),
            number,
            edited: true,
            body: Some(Body {
                networks: vec![Net {
                    text: Some(text.into()),
                    ..Net::default()
                }],
                ..Body::default()
            }),
            ..Item::default()
        }
    }

    fn s7(items: Vec<Item>, plant: &str) -> Value {
        let mirror = Mirror {
            format: 1,
            cpus: vec![MirrorCpu {
                name: "PLC".into(),
                items,
                ..MirrorCpu::default()
            }],
            ..Mirror::default()
        };
        let (id, import) = pack(&mirror).unwrap();
        let mut p = sample(vec![], vec![]);
        p["programs"] = json!([{"id": "m", "kind": "main", "name": "Main",
            "program": {"rungs": [], "metadata": {"tia:mirror": id, "s7:plant": plant}}}]);
        p["tiaImport"] = import;
        p
    }

    fn texts(project: &Value) -> Vec<(String, u32, String)> {
        // The import has to be the one that the main program names, and whole.
        let id = project["programs"][0]["program"]["metadata"]["tia:mirror"].clone();
        assert_eq!(project["tiaImport"]["id"], id);
        let mirror = crate::files::import_read(project).unwrap();
        let items = &mirror.cpus[0].items;
        let ids: std::collections::HashSet<_> = items.iter().map(|i| i.id).collect();
        assert_eq!(ids.len(), items.len());
        let text = |i: &Item| i.body.as_ref().unwrap().networks[0].text.clone().unwrap();
        items
            .iter()
            .map(|i| (i.name.clone(), i.number, text(i)))
            .collect()
    }

    fn list(all: &[(&str, u32, &str)]) -> Vec<(String, u32, String)> {
        all.iter()
            .map(|(a, n, b)| (a.to_string(), *n, b.to_string()))
            .collect()
    }

    #[test]
    fn different_blocks_of_both_sides_come_together() {
        let base = s7(
            vec![block("A", 1, "a"), block("B", 2, "b"), block("C", 3, "c")],
            "old",
        );
        let ours = s7(
            vec![block("A", 1, "a!"), block("B", 2, "b"), block("C", 3, "c")],
            "old",
        );
        let theirs = s7(vec![block("A", 1, "a"), block("B", 2, "b!")], "new");
        let merged = join(&base, &ours, &theirs);
        assert_eq!(merged.conflicts, []);
        assert_eq!(
            texts(&merged.project),
            list(&[("A", 1, "a!"), ("B", 2, "b!")])
        );
        // The plant of the other side comes along.
        assert_eq!(
            merged.project["programs"][0]["program"]["metadata"]["s7:plant"],
            "new"
        );
    }

    #[test]
    fn the_same_block_is_a_question_with_its_name() {
        let base = s7(vec![block("A", 1, "a"), block("B", 2, "b")], "");
        let ours = s7(vec![block("A", 1, "mine"), block("B", 2, "b!")], "");
        let theirs = s7(vec![block("A", 1, "other"), block("B", 2, "b")], "");
        let asked = join(&base, &ours, &theirs);
        let [conflict] = asked.conflicts.as_slice() else {
            panic!("{:?}", asked.conflicts)
        };
        assert_eq!((conflict.area, conflict.name.as_str()), (Area::Block, "A"));
        for (side, text) in [(Side::Ours, "mine"), (Side::Theirs, "other")] {
            let choices = BTreeMap::from([(conflict.key.clone(), side)]);
            let done = merge(
                &stable(base.clone()),
                &stable(ours.clone()),
                &stable(theirs.clone()),
                &choices,
            );
            assert_eq!(done.conflicts, []);
            assert_eq!(
                texts(&done.project),
                list(&[("A", 1, text), ("B", 2, "b!")])
            );
        }
    }

    #[test]
    fn two_new_blocks_with_one_number_both_stay() {
        let base = s7(vec![block("A", 1, "a")], "");
        let ours = s7(vec![block("A", 1, "a"), block("X", 2, "x")], "");
        let theirs = s7(vec![block("A", 1, "a"), block("Y", 2, "y")], "");
        let merged = join(&base, &ours, &theirs);
        assert_eq!(merged.conflicts, []);
        assert_eq!(
            texts(&merged.project),
            list(&[("A", 1, "a"), ("X", 2, "x"), ("Y", 3, "y")])
        );
        assert_eq!(merged.renamed, ["Y FC2 → FC3"]);
    }

    #[test]
    fn a_block_removed_here_and_changed_there_is_a_question() {
        let base = s7(vec![block("A", 1, "a"), block("B", 2, "b")], "");
        let ours = s7(vec![block("A", 1, "a!")], "");
        let theirs = s7(vec![block("A", 1, "a"), block("B", 2, "b!")], "");
        let asked = join(&base, &ours, &theirs);
        assert_eq!(asked.conflicts.len(), 1);
        assert_eq!(
            (asked.conflicts[0].ours, asked.conflicts[0].theirs),
            (Kind::Removed, Kind::Changed)
        );
    }

    #[test]
    fn an_import_that_cannot_be_read_is_a_question_as_a_whole() {
        let mut ours = s7(vec![block("A", 1, "a!")], "");
        ours["tiaImport"]["data"] = json!("broken");
        let base = s7(vec![block("A", 1, "a")], "");
        let theirs = s7(vec![block("A", 1, "b!")], "");
        let asked = join(&base, &ours, &theirs);
        assert_eq!(asked.conflicts.len(), 1);
        assert_eq!(asked.conflicts[0].area, Area::Import);
    }
}
