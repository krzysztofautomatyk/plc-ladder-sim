//! A folder with a bare repository stands for GitHub, and a small server for its questions and answers.

mod arriving;
mod comparing;
mod joining;
mod server;

use super::arrive::Arrival;
use super::*;
use serde_json::json;

struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("plc-github-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(path.join("site/ola")).unwrap();
        Self(path)
    }

    /// An empty repository "on GitHub".
    fn repository(&self, name: &str) {
        let mut options = git2::RepositoryInitOptions::new();
        options.bare(true).initial_head("main");
        git2::Repository::init_opts(self.0.join(format!("site/{name}.git")), &options).unwrap();
    }

    /// One computer with the application.
    fn computer(&self, name: &str) -> GitHub {
        let site = self.0.join("site").display().to_string();
        let github = GitHub::with(&self.0.join(name), &site, "http://127.0.0.1:9", false).unwrap();
        let who = Account {
            id: 7,
            login: name.into(),
            name: None,
        };
        std::fs::create_dir_all(&github.folder).unwrap();
        account::remember(&github.folder, Some(&who)).unwrap();
        github
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rung(id: &str, input: u16) -> Value {
    json!({"id": id, "comment": "", "enabled": true, "or_branches": [], "elements": [
        {"type": "contact_no", "id": "c", "address": {"area": "discrete", "index": input}},
        {"type": "coil", "id": "q", "address": {"area": "coil", "index": 0}},
    ]})
}

fn program(id: &str, name: &str, rungs: Vec<Value>) -> Value {
    json!({"id": id, "name": name, "kind": "program", "calls": [], "program": {"rungs": rungs, "metadata": {}}})
}

fn tag(id: &str, name: &str, index: u16) -> Value {
    json!({"id": id, "name": name, "area": "discrete", "index": index})
}

fn sample(programs: Vec<Value>, tags: Vec<Value>) -> Value {
    json!({
        "schema": "plc-ladder-sim-project", "version": 2, "id": "p1", "name": "Pompa",
        "savedAt": "2026-01-01T00:00:00Z", "layout": {"splitView": true},
        "programs": programs, "tags": tags, "watchTables": [], "seeds": [],
    })
}

fn first() -> Value {
    sample(
        vec![program("a", "Motor", vec![rung("r1", 1)])],
        vec![tag("t1", "Start", 1)],
    )
}

/// Opens a repository that has one project where it is expected.
fn arrive(github: &GitHub, name: &str) -> Loaded {
    match github.arrive(name, None, TOKEN, &TiaService::default()) {
        Ok(Arrival::Ready { project, .. }) => project,
        other => panic!("no project: {other:?}"),
    }
}

const TOKEN: &str = "ghp_test";

fn send(github: &GitHub, project: &Value, text: &str) -> Done<()> {
    let tia = TiaService::default();
    github.commit(&project.to_string(), text, &tia)?;
    github.push("p1", TOKEN)
}

/// The project on GitHub, and a second computer that has opened it.
fn two_computers(place: &Place) -> (GitHub, GitHub) {
    place.repository("ola/pompa");
    let (ola, jan) = (place.computer("ola"), place.computer("jan"));
    ola.connect(&first().to_string(), "ola/pompa", TOKEN)
        .unwrap();
    send(&ola, &first(), "Pierwsza wersja").unwrap();
    let loaded = arrive(&jan, "ola/pompa");
    assert_eq!(
        (loaded.id.as_str(), loaded.name.as_str(), loaded.linked),
        ("p1", "Pompa", false)
    );
    jan.arrived("p1").unwrap();
    (ola, jan)
}

fn link(github: &GitHub, project: &Value) -> Link {
    let status = github
        .status(Some(&project.to_string()), &TiaService::default())
        .unwrap();
    status.link.unwrap()
}

fn pull(github: &GitHub, project: &Value, choices: &[(&str, Side)]) -> Done<Pulled> {
    let choices = choices.iter().map(|(k, s)| (k.to_string(), *s)).collect();
    github.fetch("p1", TOKEN)?;
    let seen = github.repo("p1")?.remote_head().map(|id| id.to_string());
    github.merge(
        &project.to_string(),
        &choices,
        seen.as_deref(),
        "Polaczenie",
        &TiaService::default(),
    )
}

#[test]
fn a_project_goes_to_github_and_to_another_computer() {
    let place = Place::new();
    let (ola, jan) = two_computers(&place);
    let here = link(&ola, &first());
    assert_eq!(
        (here.full_name.as_str(), here.ahead, here.behind),
        ("ola/pompa", 0, 0)
    );
    assert!(here.changes.is_empty());
    assert!(!here.last.unwrap().unsent);

    // Another time of saving and another layout are no change.
    let mut again = first();
    again["savedAt"] = json!("2027-01-01T00:00:00Z");
    again["layout"] = json!({"splitView": false});
    assert!(link(&ola, &again).changes.is_empty());
    let nothing = ola.commit(&again.to_string(), "x", &TiaService::default());
    assert_eq!(nothing, Err(Problem::NothingChanged));

    let next = sample(
        vec![program("a", "Motor", vec![rung("r1", 2)])],
        vec![tag("t1", "Start", 1), tag("t2", "Stop", 2)],
    );
    let changes = link(&ola, &next).changes;
    assert_eq!(changes.len(), 2);
    assert_eq!(
        (changes[0].name.as_str(), changes[0].kind),
        ("Motor", Kind::Changed)
    );
    let network = &changes[0].networks[0];
    assert_eq!(
        (
            network.number,
            network.before.as_str(),
            network.after.as_str()
        ),
        (1, "Start -> Q0", "Stop -> Q0")
    );
    assert_eq!(
        (changes[1].name.as_str(), changes[1].kind),
        ("Stop", Kind::Added)
    );

    send(&ola, &next, "Drugi przycisk\n\nBo tak.").unwrap();
    jan.fetch("p1", TOKEN).unwrap();
    assert_eq!(link(&jan, &first()).behind, 1);
    let history = jan.history("p1", 0, 50).unwrap();
    assert_eq!(history.len(), 2);
    assert!(history[0].incoming && !history[1].incoming);
    assert_eq!(
        (history[0].title.as_str(), history[0].text.as_str()),
        ("Drugi przycisk", "Bo tak.")
    );
    assert_eq!(jan.changes("p1", &history[0].id).unwrap(), changes);

    let Pulled::Ready {
        version, project, ..
    } = pull(&jan, &first(), &[]).unwrap()
    else {
        panic!("nothing to join");
    };
    // Until the window has it, nothing here has moved.
    assert_eq!(link(&jan, &first()).behind, 1);
    jan.accept("p1", &version).unwrap();
    let project = parse(&project.json).unwrap();
    assert_eq!(project["tags"], next["tags"]);
    let after = link(&jan, &project);
    assert_eq!((after.ahead, after.behind, after.changes.len()), (0, 0, 0));
    assert!(matches!(
        pull(&jan, &project, &[]).unwrap(),
        Pulled::UpToDate
    ));

    // An old version comes back as a change, not as a jump in the history.
    let old = jan
        .version("p1", &history[1].id, &TiaService::default())
        .unwrap();
    let old = parse(&old.json).unwrap();
    assert_eq!(old["tags"], first()["tags"]);
    assert_eq!(link(&jan, &old).changes.len(), 2);
    assert_eq!(jan.accept("p1", &history[1].id), Err(Problem::Stale));
}

#[test]
fn newer_versions_on_github_are_never_overwritten() {
    let place = Place::new();
    let (ola, jan) = two_computers(&place);
    let with_stop = sample(
        vec![program("a", "Motor", vec![rung("r1", 1)])],
        vec![tag("t1", "Start", 1), tag("t2", "Stop", 2)],
    );
    send(&ola, &with_stop, "Tag Stop").unwrap();
    let with_fan = sample(
        vec![
            program("a", "Motor", vec![rung("r1", 1)]),
            program("b", "Fan", vec![]),
        ],
        vec![tag("t1", "Start", 1)],
    );
    assert_eq!(
        send(&jan, &with_fan, "Wentylator"),
        Err(Problem::RemoteNewer)
    );
    assert_eq!(link(&jan, &with_fan).ahead, 1);

    // Different things on both sides are joined without a question.
    let Pulled::Ready {
        version, project, ..
    } = pull(&jan, &with_fan, &[]).unwrap()
    else {
        panic!("not joined");
    };
    jan.accept("p1", &version).unwrap();
    jan.push("p1", TOKEN).unwrap();
    let project = parse(&project.json).unwrap();
    assert_eq!(project["programs"], with_fan["programs"]);
    assert_eq!(project["tags"], with_stop["tags"]);
    let history = jan.history("p1", 0, 50).unwrap();
    assert_eq!(history.len(), 4);
    assert!(history[0].merge);
    assert!(history.iter().all(|v| !v.unsent && !v.incoming));
}

#[test]
fn the_same_program_changed_twice_is_a_question() {
    let place = Place::new();
    let (ola, jan) = two_computers(&place);
    let with = |input| {
        sample(
            vec![program("a", "Motor", vec![rung("r1", input)])],
            vec![tag("t1", "Start", 1)],
        )
    };
    send(&ola, &with(5), "Wejscie 5").unwrap();
    // Changes that are in no version yet are not touched.
    assert!(matches!(
        pull(&jan, &with(6), &[]),
        Err(Problem::ChangesFirst)
    ));
    jan.commit(&with(6).to_string(), "Wejscie 6", &TiaService::default())
        .unwrap();
    let Pulled::Conflicts { conflicts, .. } = pull(&jan, &with(6), &[]).unwrap() else {
        panic!("no question");
    };
    assert_eq!(conflicts.len(), 1);
    assert_eq!(
        (conflicts[0].key.as_str(), conflicts[0].name.as_str()),
        ("programs/a", "Motor")
    );
    for (side, input) in [(Side::Theirs, 5), (Side::Ours, 6)] {
        let Pulled::Ready { project, .. } = pull(&jan, &with(6), &[("programs/a", side)]).unwrap()
        else {
            panic!("still a question");
        };
        assert_eq!(
            parse(&project.json).unwrap()["programs"],
            with(input)["programs"]
        );
    }
}

#[test]
fn only_an_empty_repository_takes_a_new_project_and_only_a_project_is_opened() {
    let place = Place::new();
    let (ola, _) = two_computers(&place);
    let tia = TiaService::default();
    let mut other = first();
    other["id"] = json!("p2");
    assert_eq!(
        ola.connect(&other.to_string(), "ola/pompa", TOKEN),
        Err(Problem::NotEmpty)
    );
    assert!(ola
        .status(Some(&other.to_string()), &tia)
        .unwrap()
        .link
        .is_none());
    assert_eq!(
        ola.connect(&first().to_string(), "ola/pompa", TOKEN),
        Err(Problem::AlreadyLinked)
    );

    place.repository("ola/pusta");
    assert_eq!(
        ola.arrive("ola/pusta", None, TOKEN, &tia).unwrap_err(),
        Problem::Empty
    );
    let git = git2::Repository::open_bare(place.0.join("site/ola/pusta.git")).unwrap();
    let who = git2::Signature::now("x", "x@example.com").unwrap();
    let mut tree = git.treebuilder(None).unwrap();
    tree.insert("README.md", git.blob(b"hello").unwrap(), 0o100_644)
        .unwrap();
    let tree = git.find_tree(tree.write().unwrap()).unwrap();
    git.commit(Some("refs/heads/main"), &who, &who, "x", &tree, &[])
        .unwrap();
    let Arrival::Nothing { main, branches } = ola.arrive("ola/pusta", None, TOKEN, &tia).unwrap()
    else {
        panic!("a project out of nothing");
    };
    assert_eq!((main.as_str(), branches), ("main", vec!["main".into()]));
    assert!(!ola.folder.join(ARRIVING).exists(), "nothing is kept of it");

    assert_eq!(
        ola.arrive("../etc", None, TOKEN, &tia).unwrap_err(),
        Problem::BadName
    );
    for name in [
        "ola",
        "ola/a/b",
        "ola/",
        "/a",
        "ola/..",
        "ola/a b",
        "ola/a?x=1",
    ] {
        assert_eq!(full_name(name), Err(Problem::BadName), "{name}");
    }
}

#[test]
fn files_beside_the_project_stay() {
    let place = Place::new();
    let (ola, _) = two_computers(&place);
    let git = git2::Repository::open_bare(place.0.join("site/ola/pompa.git")).unwrap();
    let head = git.head().unwrap().peel_to_commit().unwrap();
    let mut tree = git.treebuilder(Some(&head.tree().unwrap())).unwrap();
    tree.insert("README.md", git.blob(b"hello").unwrap(), 0o100_644)
        .unwrap();
    let tree = git.find_tree(tree.write().unwrap()).unwrap();
    let who = git2::Signature::now("x", "x@example.com").unwrap();
    git.commit(
        Some("refs/heads/main"),
        &who,
        &who,
        "README",
        &tree,
        &[&head],
    )
    .unwrap();

    let next = sample(vec![], vec![]);
    ola.commit(&next.to_string(), "Pusto", &TiaService::default())
        .unwrap();
    let Pulled::Ready { version, .. } = pull(&ola, &next, &[]).unwrap() else {
        panic!("not joined");
    };
    ola.accept("p1", &version).unwrap();
    ola.push("p1", TOKEN).unwrap();
    let tree = git.head().unwrap().peel_to_tree().unwrap();
    assert!(tree.get_name("README.md").is_some());
    assert!(tree.get_name("project.plcproj").is_some());
}

#[test]
fn unlinking_forgets_the_history_and_a_project_without_one_has_no_status() {
    let place = Place::new();
    let (ola, _) = two_computers(&place);
    ola.unlink("p1").unwrap();
    assert_eq!(ola.history("p1", 0, 5).unwrap_err(), Problem::NotLinked);
    assert!(place.0.join("site/ola/pompa.git").is_dir());
    assert_eq!(ola.arrived("p1"), Err(Problem::Stale));
    let status = ola.status(None, &TiaService::default()).unwrap();
    assert!(status.link.is_none());
    assert_eq!(status.account.unwrap().login, "ola");
}

#[test]
fn the_token_goes_only_to_the_address_of_github() {
    assert_eq!(account::checked(" ghp_abc123 \n"), Ok("ghp_abc123".into()));
    for bad in ["", "  ", "ghp abc", "ghp\r\nX: y", "żółw"] {
        assert_eq!(account::checked(bad), Err(Problem::BadToken), "{bad:?}");
    }
    let place = Place::new();
    let github = GitHub::with(&place.0, HOST, API, false).unwrap();
    assert_eq!(github.url("ola/pompa"), "https://github.com/ola/pompa.git");
    assert_eq!(github.keys.token(), Err(Problem::SignedOut));
    let access = github.access(TOKEN);
    assert!(access.covers("https://github.com/ola/pompa.git"));
    for other in [
        "https://github.com.example.com/ola/pompa.git",
        "https://github.com@example.com/x",
        "http://github.com/ola/pompa.git",
        "https://example.com/https://github.com/",
    ] {
        assert!(!access.covers(other), "{other}");
    }
    let me = Account {
        id: 7,
        login: "ola".into(),
        name: Some(" ".into()),
    };
    let who = author(&me);
    assert_eq!(
        (who.name.as_str(), who.email.as_str()),
        ("ola", "7+ola@users.noreply.github.com")
    );
}

use project::Kind;

#[test]
fn a_repository_that_is_replaced_goes_only_when_the_new_one_is_there() {
    let place = Place::new();
    let (_, jan) = two_computers(&place);
    let (here, old) = (jan.place("p1").unwrap(), jan.place("p1").unwrap());
    let old = old.with_extension(OLD);
    arrive(&jan, "ola/pompa");
    jan.arrived("p1").unwrap();
    assert!(here.is_dir() && !old.exists());
    // The application ended after the old one was set aside.
    std::fs::rename(&here, &old).unwrap();
    GitHub::put_back(&jan.folder);
    assert!(here.is_dir() && !old.exists());
    assert_eq!(jan.history("p1", 0, 5).unwrap().len(), 1);
}

#[test]
fn an_answer_does_not_count_for_a_version_that_nobody_has_seen() {
    let place = Place::new();
    let (ola, jan) = two_computers(&place);
    let tia = TiaService::default();
    let with = |n: u16| {
        let mut p = first();
        p["programs"] = json!([program("a", "Motor", vec![rung("r1", n)])]);
        p
    };
    let send = |github: &GitHub, project: &Value| {
        github.commit(&project.to_string(), "x", &tia).unwrap();
    };
    send(&ola, &with(7));
    ola.push("p1", TOKEN).unwrap();
    let mine = with(8);
    send(&jan, &mine);
    let Pulled::Conflicts { there, conflicts } = pull(&jan, &mine, &[]).unwrap() else {
        panic!("a question")
    };
    // Meanwhile Ola sends the next one.
    send(&ola, &with(9));
    ola.push("p1", TOKEN).unwrap();
    jan.fetch("p1", TOKEN).unwrap();
    let choices = BTreeMap::from([(conflicts[0].key.clone(), Side::Ours)]);
    let join = |seen: &str| {
        jan.merge(&mine.to_string(), &choices, Some(seen), "x", &tia)
            .unwrap()
    };
    let Pulled::Conflicts { there: now, .. } = join(&there) else {
        panic!("asked again")
    };
    assert_ne!(now, there);
    assert!(matches!(join(&now), Pulled::Ready { .. }));
}
