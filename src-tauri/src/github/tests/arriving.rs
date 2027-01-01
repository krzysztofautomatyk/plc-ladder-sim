//! Finding a project in a repository, going back to an old version, and its file.

use super::*;
use crate::github::repo::Spot;

/// Somebody else's files in a repository "on GitHub": a version on `branch` with exactly these.
fn put(place: &Place, name: &str, branch: &str, files: &[(&str, &str)]) {
    let git = git2::Repository::open_bare(place.0.join(format!("site/{name}.git"))).unwrap();
    let who = git2::Signature::now("x", "x@example.com").unwrap();
    let empty = git.treebuilder(None).unwrap().write().unwrap();
    let mut tree = git2::build::TreeUpdateBuilder::new();
    for (path, content) in files {
        tree.upsert(
            *path,
            git.blob(content.as_bytes()).unwrap(),
            git2::FileMode::Blob,
        );
    }
    let tree = tree
        .create_updated(&git, &git.find_tree(empty).unwrap())
        .unwrap();
    let tree = git.find_tree(tree).unwrap();
    let branch = format!("refs/heads/{branch}");
    git.commit(Some(&branch), &who, &who, "Pliki", &tree, &[])
        .unwrap();
}

fn look(github: &GitHub, name: &str, spot: Option<&Spot>) -> Done<Arrival> {
    github.arrive(name, spot, TOKEN, &TiaService::default())
}

#[test]
fn a_project_in_a_folder_is_opened_and_goes_back_to_its_place() {
    let place = Place::new();
    place.repository("ola/kod");
    let text = first().to_string();
    let files = [("README.md", "x"), ("plc/linia 1/Moja.PLCPROJ", &text)];
    put(&place, "ola/kod", "main", &files);
    let jan = place.computer("jan");
    assert_eq!(arrive(&jan, "ola/kod").id, "p1");
    jan.arrived("p1").unwrap();
    let next = sample(vec![], vec![]);
    send(&jan, &next, "Pusto").unwrap();

    let git = git2::Repository::open_bare(place.0.join("site/ola/kod.git")).unwrap();
    let tree = git.head().unwrap().peel_to_tree().unwrap();
    assert!(tree.get_name("README.md").is_some());
    assert!(tree.get_name("project.plcproj").is_none());
    let file = tree.get_path(Path::new(files[1].0)).unwrap();
    let blob = git.find_blob(file.id()).unwrap();
    let sent = parse(std::str::from_utf8(blob.content()).unwrap()).unwrap();
    assert_eq!(sent["programs"], json!([]));
}

#[test]
fn several_projects_or_another_branch_are_a_question() {
    let place = Place::new();
    place.repository("ola/kod");
    let text = first().to_string();
    put(&place, "ola/kod", "main", &[("README.md", "x")]);
    put(&place, "ola/kod", "proby/a", &[("project.plcproj", &text)]);
    let jan = place.computer("jan");
    let Arrival::Choose { main, spots } = look(&jan, "ola/kod", None).unwrap() else {
        panic!("no question");
    };
    assert_eq!((main.as_str(), spots.len()), ("main", 1));
    let spot = spots[0].clone();
    assert_eq!(
        (
            spot.branch.as_str(),
            spot.file.as_str(),
            spot.title.as_str()
        ),
        ("proby/a", "project.plcproj", "Pliki")
    );
    // Only a place that was found can be named.
    let mut other = spot.clone();
    other.file = "../../etc/passwd".into();
    assert!(matches!(
        look(&jan, "ola/kod", Some(&other)),
        Ok(Arrival::Choose { .. })
    ));
    assert!(matches!(
        look(&jan, "ola/kod", Some(&spot)),
        Ok(Arrival::Ready { .. })
    ));
    jan.arrived("p1").unwrap();
    let here = link(&jan, &first());
    assert_eq!((here.branch.as_str(), here.behind), ("proby/a", 0));
    send(&jan, &sample(vec![], vec![]), "Pusto").unwrap();
    let git = git2::Repository::open_bare(place.0.join("site/ola/kod.git")).unwrap();
    let tip = |name: &str| git.revparse_single(name).unwrap().id();
    assert_eq!(git.find_commit(tip("proby/a")).unwrap().parent_count(), 1);
    assert_eq!(git.find_commit(tip("main")).unwrap().parent_count(), 0);

    // Two on the main branch, also when one of them has the usual name.
    place.repository("ola/dwa");
    let files = [("project.plcproj", text.as_str()), ("b/x.plcproj", &text)];
    put(&place, "ola/dwa", "main", &files);
    let Arrival::Choose { spots, .. } = look(&jan, "ola/dwa", None).unwrap() else {
        panic!("no question");
    };
    assert_eq!(spots.len(), 2);
}

#[test]
fn a_damaged_project_file_is_not_a_missing_one() {
    let place = Place::new();
    for (name, content) in [("ola/zla", "<<<<<<< HEAD"), ("ola/lista", "[]")] {
        place.repository(name);
        put(&place, name, "main", &[("project.plcproj", content)]);
        let found = look(&place.computer("jan"), name, None);
        assert_eq!(found.unwrap_err(), Problem::Damaged);
    }
    // Saved by an editor of Windows.
    place.repository("ola/znak");
    let text = format!("\u{feff}{}", first());
    put(&place, "ola/znak", "main", &[("project.plcproj", &text)]);
    assert_eq!(arrive(&place.computer("jan"), "ola/znak").id, "p1");
}

#[test]
fn an_older_version_that_is_open_is_remembered() {
    let place = Place::new();
    let (ola, _) = two_computers(&place);
    let tia = TiaService::default();
    let next = sample(vec![], vec![tag("t2", "Stop", 2)]);
    send(&ola, &next, "Druga").unwrap();
    let history = ola.history("p1", 0, 9).unwrap();
    let state = |project: &Value| {
        let here = link(&ola, project);
        (here.visited.map(|v| v.title), here.edited)
    };
    // The same content alone is no visit: somebody has taken the last change back by hand.
    assert_eq!(state(&first()), (None, false));
    let old = ola.version("p1", &history[1].id, &tia).unwrap();
    ola.visit(&old.json, Some(&history[1].id), &tia).unwrap();
    let old = parse(&old.json).unwrap();
    assert_eq!(state(&old), (Some("Pierwsza wersja".into()), false));
    let edited = sample(vec![], vec![tag("t3", "Inny", 3)]);
    assert_eq!(state(&edited), (Some("Pierwsza wersja".into()), true));
    assert_eq!(state(&next), (None, false));
    // Back on the newest one, or after a new version, it is over.
    ola.visit(&next.to_string(), Some(&history[0].id), &tia)
        .unwrap();
    assert_eq!(state(&edited), (None, false));
    ola.visit(&old.to_string(), Some(&history[1].id), &tia)
        .unwrap();
    ola.commit(&edited.to_string(), "Trzecia", &tia).unwrap();
    assert_eq!(state(&old), (None, false));
}

#[test]
fn folders_that_repeat_themselves_do_not_hold_the_application() {
    let place = Place::new();
    place.repository("ola/bomba");
    let git = git2::Repository::open_bare(place.0.join("site/ola/bomba.git")).unwrap();
    let mut tree = git.treebuilder(None).unwrap().write().unwrap();
    for _ in 0..11 {
        let mut above = git.treebuilder(None).unwrap();
        for i in 0..50 {
            above.insert(format!("d{i}"), tree, 0o040_000).unwrap();
        }
        tree = above.write().unwrap();
    }
    let who = git2::Signature::now("x", "x@example.com").unwrap();
    let tree = git.find_tree(tree).unwrap();
    git.commit(Some("refs/heads/main"), &who, &who, "x", &tree, &[])
        .unwrap();
    let found = look(&place.computer("jan"), "ola/bomba", None).unwrap();
    assert!(matches!(found, Arrival::Nothing { .. }));
}

#[test]
fn a_version_becomes_a_file_that_can_be_opened() {
    let place = Place::new();
    let (ola, _) = two_computers(&place);
    let version = ola.history("p1", 0, 1).unwrap()[0].clone();
    let (name, content) = ola.file_of("p1", &version.id).unwrap();
    assert_eq!(
        name,
        format!("Pompa {} {}", &version.at[..10], &version.id[..7])
    );
    let file = parse(&content).unwrap();
    assert_eq!(file["programs"], first()["programs"]);
    assert_eq!(file["savedAt"], json!(version.at));
}

/// The way of the user against the real GitHub, only reading:
/// `GITHUB_TOKEN=$(gh auth token) GITHUB_REPO=owner/name cargo test --lib github_lab -- --ignored --nocapture`.
#[test]
#[ignore]
fn github_lab_arrive() {
    let (token, name) = (
        std::env::var("GITHUB_TOKEN").unwrap(),
        std::env::var("GITHUB_REPO").unwrap(),
    );
    let place = Place::new();
    let github = GitHub::with(&place.0, HOST, API, false).unwrap();
    let tia = TiaService::default();
    match github.arrive(&name, None, &token, &tia).unwrap() {
        Arrival::Ready { project, spot } => {
            github.arrived(&project.id).unwrap();
            println!("{} from {} on {}", project.name, spot.file, spot.branch);
            let here = link(&github, &parse(&project.json).unwrap());
            println!("changes after opening: {}", here.changes.len());
            for version in github.history(&project.id, 0, 50).unwrap() {
                println!("{} {} {}", version.at, version.author, version.title);
                github.version(&project.id, &version.id, &tia).unwrap();
            }
        }
        other => println!("{other:?}"),
    }
}
