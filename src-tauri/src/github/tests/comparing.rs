//! Branches, and two states side by side.

use super::super::compare::Point;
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
