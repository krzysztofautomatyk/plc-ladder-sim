//! Branches, and two states side by side.

use super::super::compare::Point;
use super::super::project::{Area, Kind};
use super::*;

/// A branch that somebody made on GitHub, with one version of its own.
fn branch(place: &Place, name: &str, project: &Value) {
    let git = git2::Repository::open_bare(place.0.join("site/ola/pompa.git")).unwrap();
    let head = git.head().unwrap().peel_to_commit().unwrap();
    let mut tree = git.treebuilder(Some(&head.tree().unwrap())).unwrap();
    let text = git.blob(project.to_string().as_bytes()).unwrap();
    tree.insert("project.plcproj", text, 0o100_644).unwrap();
    let tree = git.find_tree(tree.write().unwrap()).unwrap();
    let who = git2::Signature::now("x", "x@example.com").unwrap();
    let name = format!("refs/heads/{name}");
    git.commit(Some(&name), &who, &who, "Proba", &tree, &[])
        .unwrap();
}

fn version(id: &str) -> Point {
    Point::Version { id: id.into() }
}

#[test]
fn branches_of_github_are_seen_and_the_own_one_comes_first() {
    let place = Place::new();
    let (ola, _) = two_computers(&place);
    let other = sample(
        vec![program("a", "Motor", vec![rung("r1", 5)])],
        vec![tag("t1", "Start", 1)],
    );
    branch(&place, "a/proba", &other);
    assert_eq!(ola.branches("p1").unwrap().len(), 1);
    ola.fetch("p1", TOKEN).unwrap();
    let all = ola.branches("p1").unwrap();
    let names: Vec<_> = all.iter().map(|b| (b.name.as_str(), b.own)).collect();
    assert_eq!(names, [("main", true), ("a/proba", false)]);

    let sides = [&version(&all[0].last.id), &version(&all[1].last.id)];
    let tia = TiaService::default();
    let compared = ola.compare(&first().to_string(), sides, &tia).unwrap();
    assert_eq!(compared.changes.len(), 1);
    assert_eq!(compared.changes[0].networks.len(), 1);
    let input = |side: &Option<Value>| {
        let programs = &side.as_ref().unwrap()["programs"];
        programs[0]["program"]["rungs"][0]["elements"][0]["address"]["index"].clone()
    };
    assert_eq!(
        (input(&compared.before), input(&compared.after)),
        (json!(1), json!(5))
    );

    // The own history stays what it was, and a branch that is gone is not offered any more.
    assert_eq!(link(&ola, &first()).behind, 0);
    let git = git2::Repository::open_bare(place.0.join("site/ola/pompa.git")).unwrap();
    git.find_reference("refs/heads/a/proba")
        .unwrap()
        .delete()
        .unwrap();
    ola.fetch("p1", TOKEN).unwrap();
    assert_eq!(ola.branches("p1").unwrap().len(), 1);
}

#[test]
fn the_window_and_the_time_before_the_first_version_can_be_compared() {
    let place = Place::new();
    let (ola, _) = two_computers(&place);
    let tia = TiaService::default();
    let now = sample(vec![program("a", "Motor", vec![])], vec![]);
    let last = ola.history("p1", 0, 1).unwrap().remove(0);
    assert_eq!(last.parent, None);
    let unsaved = ola
        .compare(&now.to_string(), [&version(&last.id), &Point::Now], &tia)
        .unwrap();
    assert_eq!(unsaved.changes.len(), 2);
    let start = ola
        .compare(
            &now.to_string(),
            [&Point::Nothing, &version(&last.id)],
            &tia,
        )
        .unwrap();
    assert!(start.before.is_none() && start.after.is_some());
    assert!(!start.changes.is_empty());
    let unknown = version(&"0".repeat(40));
    assert!(ola
        .compare(&now.to_string(), [&unknown, &Point::Now], &tia)
        .is_err());
}

/// A project with an S7 program: one block of SCL, one drawn, and the hardware `station`.
fn with_blocks(id: &str, scl: &str, more: bool, station: &str) -> Value {
    use std::io::Write;
    let net = |text: &str| json!({"title": "", "comment": "", "language": "SCL", "text": text});
    let mut items = vec![
        json!({"id": 1, "kind": "block", "name": "Statistics", "group": "", "class": "FC", "number": 1,
            "language": "SCL", "edited": more, "body": {"networks": [net(scl)]}}),
        json!({"id": 2, "kind": "block", "name": "Same", "group": "", "class": "FC", "number": 2, "body": {}}),
    ];
    if more {
        items.push(
            json!({"id": 9, "kind": "type", "name": "Motor", "group": "", "number": 0, "body": {}}),
        );
    }
    let mirror = json!({"name": "L", "devices": station, "readAt": id, "cpus": [{"name": "PLC_1", "items": items}]});
    let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    packed.write_all(mirror.to_string().as_bytes()).unwrap();
    let data = base64::Engine::encode(&base64::prelude::BASE64_STANDARD, packed.finish().unwrap());
    let mut project = first();
    project["programs"] = json!([{"id": "m", "kind": "main", "name": "Main", "program": {"metadata": {"tia:mirror": id}}}]);
    project["tiaImport"] = json!({"id": id, "data": data});
    project
}

#[test]
fn the_blocks_of_an_s7_program_are_compared_one_by_one() {
    let lines =
        |middle: &str| format!("a := 1;\nb := 2;\nc := 3;\n{middle}\nd := 4;\ne := 5;\nf := 6;");
    let old = with_blocks("1", &lines("x := 1;"), false, "S1");
    let new = with_blocks("2", &lines("x := 2;"), true, "S1");
    let changes = super::super::project::changes(&old, &new);
    let told: Vec<_> = changes
        .iter()
        .map(|c| (c.area, c.kind, c.name.as_str()))
        .collect();
    // Neither the untouched block nor the program that only names the import.
    assert_eq!(
        told,
        [
            (Area::Block, Kind::Changed, "Statistics [FC1]"),
            (Area::Block, Kind::Added, "Motor"),
        ]
    );
    let net = &changes[0].networks[0];
    assert_eq!(net.before, "b := 2;\nc := 3;\nx := 1;\nd := 4;\ne := 5;");
    assert_eq!(net.after, "b := 2;\nc := 3;\nx := 2;\nd := 4;\ne := 5;");

    // Another station is a line of its own, and a damaged import is named as a whole.
    let other = with_blocks("3", &lines("x := 1;"), false, "S2");
    let areas = |a: &Value, b: &Value| -> Vec<Area> {
        let all = super::super::project::changes(a, b);
        all.iter().map(|c| c.area).collect()
    };
    assert_eq!(areas(&old, &other), [Area::Import]);
    let mut damaged = new.clone();
    damaged["tiaImport"]["data"] = json!("eA==");
    assert!(areas(&old, &damaged).contains(&Area::Import));
    assert!(areas(&old, &old).is_empty());
}

#[test]
fn both_sides_of_a_block_come_with_the_comparison() {
    let place = Place::new();
    place.repository("ola/linia");
    let (ola, tia) = (place.computer("ola"), TiaService::default());
    let old = with_blocks("1", "x := 1;", false, "S1");
    ola.connect(&old.to_string(), "ola/linia", TOKEN).unwrap();
    ola.commit(&old.to_string(), "Pierwsza", &tia).unwrap();
    let new = with_blocks("2", "x := 2;", true, "S1");
    let last = link(&ola, &old).last.unwrap();
    let compared = ola
        .compare(&new.to_string(), [&version(&last.id), &Point::Now], &tia)
        .unwrap();
    let text = |side: &Option<crate::tia::mirror::Item>| {
        let body = side.as_ref().unwrap().body.as_ref().unwrap();
        body.networks[0].text.clone().unwrap()
    };
    assert_eq!(compared.blocks.len(), 2);
    let pair = &compared.blocks[0];
    assert_eq!(
        (text(&pair.before), text(&pair.after)),
        ("x := 1;".into(), "x := 2;".into())
    );
    assert!(compared.blocks[1].before.is_none());
    assert!(compared.after.unwrap().get("tiaImport").is_none());
}
