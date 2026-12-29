//! A scene from a client and tests on a copy.

use super::*;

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
