//! An operator runs, writes and forces.

use super::*;

#[tokio::test]
async fn only_an_operator_has_the_tools_that_change_something() {
    let bench = Bench::new().await;
    let lab = &bench.lab;
    let list = |token: &'static str| async move {
        let list = lab.rpc(token, "tools/list", json!({})).await;
        let tools = list.body["result"]["tools"].as_array().unwrap().clone();
        let names = tools
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string());
        names.collect::<Vec<_>>()
    };
    let (viewer, engineer, operator) = (
        list(VIEWER).await,
        list(ENGINEER).await,
        list(OPERATOR).await,
    );
    assert_eq!(operator.len(), TOOLS.len());
    assert_eq!(engineer.len() + OPERATING.len(), operator.len());
    for name in OPERATING {
        assert!(!viewer.contains(&name.to_string()) && !engineer.contains(&name.to_string()));
        for token in [VIEWER, ENGINEER] {
            let reply = bench.lab.call(token, name, with_asset(json!({}))).await;
            assert_eq!(reply.body["error"]["code"], -32602, "{name}");
        }
        let tool = TOOLS.iter().find(|t| t.name == name).unwrap();
        assert_eq!(
            tool.annotations.as_ref().unwrap().read_only_hint,
            Some(false)
        );
        // The operator is asked for the simulator by name as well.
        let other = json!({"assetId": "plc-real", "action": "run", "values": {"I0": true}});
        let refused = bench.lab.call(OPERATOR, name, other).await;
        assert!(["ACCESS_DENIED", "INVALID_ARGUMENT"].contains(&&*refused.error()));
    }
    assert!(!viewer
        .iter()
        .any(|n| n.starts_with("s7_") || n == "get_app_state"));
    assert_eq!(bench.lab.workshop.s7.status().blocks, 0);
}

#[tokio::test]
async fn an_engineer_reads_the_whole_project() {
    let bench = Bench::new().await;
    let list = bench
        .call(ENGINEER, "s7_list_items", json!({"limit": 2}))
        .await;
    assert_eq!(
        (&list["total"], &list["nextOffset"]),
        (&json!(3), &json!(2))
    );
    assert_eq!(list["cpus"][0]["name"], "PLC");
    let blocks = json!({"kind": "block", "query": "dan"});
    let list = bench.call(ENGINEER, "s7_list_items", blocks).await;
    assert_eq!(list["items"][0]["label"], "DB2 \"Dane\"");

    let item = bench
        .call(ENGINEER, "s7_read_item", json!({"name": "\"dane\""}))
        .await;
    let text = item["text"].as_str().unwrap();
    assert!(
        text.contains("count : Int := 10") && text.contains("Zezwolenie"),
        "{text}"
    );
    let item = bench.call(ENGINEER, "s7_read_item", json!({"id": 1})).await;
    assert!(item["text"]
        .as_str()
        .unwrap()
        .contains("  \"Dane\".count := "));
    let part = bench
        .call(ENGINEER, "s7_read_item", json!({"part": "hardware"}))
        .await;
    assert!(part["text"].as_str().unwrap().contains("S7-1500"));
    let none = bench
        .call(ENGINEER, "s7_read_item", json!({"id": 99}))
        .await;
    assert!(none["error"].as_str().unwrap().starts_with("NO_BLOCK"));

    for (what, query, kind) in [
        ("text", "count", "text"),
        ("uses", DB, "use"),
        ("problems", "", ""),
    ] {
        let arguments = json!({"what": what, "query": query});
        let found = bench.call(ENGINEER, "s7_find", arguments).await;
        assert_eq!(found["error"], json!(null));
        let hits = found["hits"].as_array().unwrap();
        assert!(
            kind.is_empty() || hits.iter().any(|h| h["kind"] == kind),
            "{found}"
        );
    }
    let calls = json!({"what": "calls", "query": "Main"});
    assert_eq!(bench.call(ENGINEER, "s7_find", calls).await["total"], 0);
}

#[tokio::test]
async fn without_a_project_the_tools_say_so() {
    let bench = Bench::empty().await;
    for (tool, arguments) in [
        ("s7_list_items", json!({})),
        ("s7_read_item", json!({"id": 1})),
        ("s7_find", json!({"what": "problems"})),
        ("s7_test_program", json!({"steps": [{"runMs": 1}]})),
        ("s7_control", json!({"action": "load"})),
        ("s7_set_start_values", json!({"values": {DB: 1}})),
    ] {
        let data = bench.call(OPERATOR, tool, arguments).await;
        assert!(
            data["error"].as_str().unwrap().starts_with("NO_PROJECT"),
            "{tool}"
        );
    }
    for (tool, arguments) in [
        ("s7_read_values", json!({"names": [DB]})),
        ("s7_control", json!({"action": "run"})),
        ("s7_control", json!({"action": "settings", "speed": 2})),
        ("s7_write_values", json!({"values": {DB: 1}})),
        ("s7_force_values", json!({"values": {DB: 1}})),
    ] {
        let data = bench.call(OPERATOR, tool, arguments).await;
        assert!(
            data["error"].as_str().unwrap().starts_with("S7_NOT_LOADED"),
            "{tool}"
        );
    }
    bench.call(ENGINEER, "s7_get_status", json!({})).await;
    assert!(bench
        .lab
        .entries()
        .iter()
        .all(|(_, action, _)| action.starts_with("MCP_")));
}

#[tokio::test]
async fn an_operator_runs_writes_and_forces_and_all_of_it_is_recorded() {
    let bench = Bench::new().await;
    let loaded = bench
        .done("s7_control", json!({"action": "load", "cycleMs": 5}))
        .await;
    assert_eq!(loaded["status"]["openProject"], json!(true));
    assert_eq!(loaded["status"]["cycleMs"], 5);
    let all = json!({"names": ["\"Dane\"", "\"Lampa\"", "\"Nic\""]});
    let read = bench.call(ENGINEER, "s7_read_values", all).await;
    assert_eq!(read["values"].as_array().unwrap().len(), 5, "{read}");
    assert_eq!(read["unknown"], json!(["\"Nic\""]));

    let written = bench
        .done(
            "s7_write_values",
            json!({"values": {"\"Dane\".run": true, "\"Dane\".list[2]": 2.5}}),
        )
        .await;
    assert_eq!(written["written"].as_array().unwrap().len(), 2);
    bench
        .done("s7_control", json!({"action": "step", "scans": 7}))
        .await;
    assert_eq!(bench.value(DB).await, "17");
    assert_eq!(bench.value("\"Lampa\"").await, "TRUE");

    bench
        .done("s7_force_values", json!({"values": {DB: 3}}))
        .await;
    bench
        .done("s7_control", json!({"action": "step", "scans": 2}))
        .await;
    let status = bench.call(ENGINEER, "s7_get_status", json!({})).await;
    assert_eq!(status["forced"], json!([{"name": DB, "value": "3"}]));
    assert_eq!(bench.value("\"Lampa\"").await, "FALSE");
    bench
        .done("s7_force_values", json!({"values": {DB: null}}))
        .await;
    bench
        .done("s7_force_values", json!({"values": {DB: 4}}))
        .await;
    bench
        .done("s7_force_values", json!({"releaseAll": true}))
        .await;
    assert!(bench.lab.workshop.s7.status().forces.is_empty());

    // One wrong value stops all of them.
    for tool in ["s7_write_values", "s7_force_values"] {
        let wrong = json!({"values": {DB: 5, "\"Dane\".run": "maybe"}});
        let refused = bench.call(OPERATOR, tool, wrong).await;
        assert!(refused["error"]
            .as_str()
            .unwrap()
            .starts_with("S7_BAD_VALUE"));
        assert_ne!(bench.value(DB).await, "5");
    }
    bench.done("s7_control", json!({"action": "run"})).await;
    bench.done("s7_control", json!({"action": "stop"})).await;
    assert_eq!(bench.told("S7_LOAD").len(), 1);
    assert_eq!(
        bench.told("S7_CONTROL"),
        ["Step scans=7", "Step scans=2", "Run", "Stop"]
    );
    assert_eq!(bench.told("S7_WRITE").len(), 1);
    assert_eq!(bench.told("S7_FORCE").len(), 4);
    let refused = bench
        .call(OPERATOR, "s7_plant", json!({"action": "launch"}))
        .await;
    assert!(refused["error"]
        .as_str()
        .unwrap()
        .starts_with("S7_NO_PLACE"));
}

#[tokio::test]
async fn a_new_start_value_reaches_the_simulation_and_the_window() {
    let bench = Bench::new().await;
    let tia = &bench.lab.workshop.tia;
    let old = tia.current().unwrap();
    let start = |value: i32| json!({"values": {DB: value}});
    // Without a simulation only the project changes.
    let done = bench.done("s7_set_start_values", start(20)).await;
    assert_eq!(
        done["changed"],
        json!([{"name": DB, "before": "10", "after": "20"}])
    );
    assert_eq!(done["restarted"], json!(false));
    bench
        .done(
            "s7_control",
            json!({"action": "load", "cycleMs": 7, "speed": 2}),
        )
        .await;
    bench
        .done(
            "s7_force_values",
            json!({"values": {"\"Dane\".run": false}}),
        )
        .await;
    bench.done("s7_control", json!({"action": "run"})).await;
    let done = bench.done("s7_set_start_values", start(30)).await;
    assert_eq!(done["restarted"], json!(true));
    let status = bench.lab.workshop.s7.status();
    assert_eq!(
        (status.cycle_ms, status.speed, status.forces.len()),
        (7, 2.0, 1)
    );
    assert_eq!(serde_json::to_value(status.state).unwrap(), "run");
    assert_eq!(bench.value(DB).await, "30");
    assert_eq!(bench.told("S7_START_VALUES")[1], format!("{DB}: 20 -> 30"));

    // The window has the old import open until it takes the new one up.
    let next = tia.successor().unwrap();
    assert!(next.from.contains(&old) && next.to == tia.current().unwrap());
    tia.set_project(Some(project(&old)));
    assert_eq!(tia.current().unwrap(), next.to);
    tia.set_project(Some(project(&next.to)));
    assert_eq!(
        (tia.successor(), tia.current()),
        (None, Some(next.to.clone()))
    );

    // Back to what it was: no circle.
    bench.done("s7_set_start_values", start(20)).await;
    bench.done("s7_set_start_values", start(30)).await;
    let last = tia.successor();
    assert!(last.is_none_or(|s| !s.from.contains(&s.to)));

    let now = tia.current();
    let wrong = json!({"values": {DB: 1, "\"Dane\".run": "x"}});
    let refused = bench.call(OPERATOR, "s7_set_start_values", wrong).await;
    assert!(
        refused["error"].as_str().unwrap().contains("S7_BAD_VALUE"),
        "{refused}"
    );
    assert_eq!(tia.current(), now);
}

#[tokio::test]
async fn a_change_of_the_window_waits_for_the_decision_about_one_of_a_client() {
    let bench = Bench::new().await;
    let tia = &bench.lab.workshop.tia;
    let old = tia.current().unwrap();
    bench
        .done("s7_set_start_values", json!({"values": {DB: 77}}))
        .await;
    let main = tia.mirror_item(&old, 1).unwrap();
    let draft = crate::tia::mirror::Draft {
        id: Some(1),
        name: main.name,
        body: main.body.unwrap(),
        ..Default::default()
    };
    let start = |id: &str| {
        let data = tia.mirror_item(id, 2).unwrap().body.unwrap();
        data.sections[0].members[1].start.clone()
    };
    // It would take the change of the client up unseen.
    let refused = tia.edit(&old, draft.clone()).unwrap_err();
    assert_eq!(refused.code, "OFFER_WAITS");
    let offered = tia.offered_import().unwrap();
    assert_eq!(start(&offered.to), "77");

    // Declined: the project of the user goes on without it, for the client as well.
    assert!(!tia.decline_import(&old));
    assert!(tia.decline_import(&offered.to));
    assert_eq!(tia.current().unwrap(), old);
    let (kept, _) = tia.edit(&old, draft).unwrap();
    assert_ne!(start(&kept.id), "77");
    // What the window does itself is no offer.
    assert_eq!(tia.offered_import(), None);
}
