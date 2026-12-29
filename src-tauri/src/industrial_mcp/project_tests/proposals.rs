//! From a proposal to the decision of the user.

use super::*;

// ---------------------------------------------------------------------------
// Over the socket
// ---------------------------------------------------------------------------

fn with(asset: Value, project: Value) -> Value {
    let mut arguments = json!({"assetId": "plc-sim", "project": project});
    for (name, value) in asset.as_object().unwrap() {
        arguments[name] = value.clone();
    }
    arguments
}

#[tokio::test]
async fn tools_take_a_project_from_the_guide_to_the_user() {
    let lab = Lab::new().await;
    lab.engine.load_program(compile(demo_program()).unwrap());
    lab.scanned();
    let before = fingerprint(&lab);
    let call = |tool: &'static str, arguments: Value| lab.call(ENGINEER, tool, arguments);
    let asset = json!({"assetId": "plc-sim"});

    let guide = call("get_engineering_guide", json!({})).await;
    assert_conforms("get_engineering_guide", guide.data());
    let project = call("get_project", asset.clone()).await;
    assert_conforms("get_project", project.data());
    let first = &project.data()["program"]["networks"][0]["logic"];
    assert!(first.as_str().unwrap().contains(" -> "), "{first}");

    let good = call("check_project", with(json!({}), motor())).await;
    assert_conforms("check_project", good.data());
    assert_eq!(good.data()["ok"], true);
    let scenario = json!({"steps": [{"set": {"Start_PB": 1}, "runMs": 40, "expect": {"Motor": 1}}],
        "watch": ["Motor"]});
    let tested = call("test_program", with(json!({"scenario": scenario}), motor())).await;
    assert_conforms("test_program", tested.data());
    assert_eq!(tested.data()["passed"], true);

    let words = json!({"title": "Motor", "summary": "Pierwsza linia\nDruga"});
    let sent = call("submit_proposal", with(words.clone(), motor())).await;
    assert_conforms("submit_proposal", sent.data());
    assert_eq!(sent.data()["accepted"], true);
    let id = sent.data()["proposalId"].clone();
    let ask = json!({"assetId": "plc-sim", "proposalId": id});
    let state = call("get_proposal", ask.clone()).await;
    assert_conforms("get_proposal", state.data());
    assert_eq!(state.data()["state"], "pending");
    // Whatever the client did, the simulator is as it was.
    assert_eq!(fingerprint(&lab), before);

    let waiting = lab.workshop.proposals().remove(0);
    assert_eq!(waiting.client, "engineer");
    assert_eq!(waiting.summary, "Pierwsza linia\nDruga");
    assert_eq!(
        waiting.networks[0],
        "(Start_PB | Motor) & Stop_PB & !Hot -> Motor"
    );
    lab.workshop
        .decide(&waiting.id, Decision::Reject, "za mało\r\nsieci")
        .unwrap();
    let state = call("get_proposal", ask.clone()).await;
    assert_eq!(state.data()["state"], "rejected");
    assert_eq!(state.data()["note"], "za mało  sieci");
    assert!(lab
        .workshop
        .decide(&waiting.id, Decision::Claim, "")
        .is_err());

    // A newer proposal takes the place of the one that waits.
    call("submit_proposal", with(words.clone(), motor()))
        .await
        .data();
    call("submit_proposal", with(words, motor())).await.data();
    assert_eq!(lab.workshop.waiting(), 1);
}

#[tokio::test]
async fn tools_say_what_to_mend() {
    let lab = Lab::new().await;
    let call = |tool: &'static str, arguments: Value| lab.call(ENGINEER, tool, arguments);
    let misspelt =
        json!({"program": {"name": "x", "networks": [{"logic": "I0 -> Q0", "coment": ""}]}});
    let wrong = program(&["I0 -> Q0 Q1"]);
    let steps = json!({"steps": [{"runMs": 1}]});
    let words = json!({"title": "t", "summary": "s"});
    for (project, part) in [(misspelt, "coment"), (wrong, "end of the network")] {
        let check = call("check_project", with(json!({}), project.clone())).await;
        assert_conforms("check_project", check.data());
        assert_eq!(check.data()["ok"], false);
        let test = json!({"scenario": steps});
        let test = call("test_program", with(test, project.clone())).await;
        assert_conforms("test_program", test.data());
        assert_eq!(test.data()["ran"], false);
        let sent = call("submit_proposal", with(words.clone(), project)).await;
        assert_conforms("submit_proposal", sent.data());
        assert_eq!(sent.data()["accepted"], false);
        for reply in [check, test, sent] {
            let message = reply.data()["errors"][0]["message"].as_str().unwrap();
            assert!(message.contains(part), "{message}");
        }
    }
    assert!(lab.workshop.proposals().is_empty());
}

#[tokio::test]
async fn tools_of_an_engineer_are_hidden_from_the_others() {
    let lab = Lab::new().await;
    for token in [VIEWER, LIMITED] {
        for tool in [
            "get_engineering_guide",
            "get_project",
            "check_project",
            "test_program",
            "submit_proposal",
            "get_proposal",
            "tia_status",
            "tia_preview_transfer",
            "tia_read_program",
            "tia_request_transfer",
            "tia_get_transfer",
        ] {
            let reply = lab.call(token, tool, with(json!({}), motor())).await;
            assert_eq!(reply.body["error"]["code"], -32602, "{tool}");
        }
    }
    let list = lab.rpc(ENGINEER, "tools/list", json!({})).await;
    let tools = list.body["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 23);
    let writes: Vec<&str> = tools
        .iter()
        .filter(|t| t["annotations"]["readOnlyHint"] != true)
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(writes, ["submit_proposal", "tia_request_transfer"]);
    // A proposal belongs to the client that sent it.
    let foreign = checked(motor());
    let id = lab.workshop.submit("somebody", "t", "s", foreign);
    let ask = json!({"assetId": "plc-sim", "proposalId": id});
    assert_eq!(
        lab.call(ENGINEER, "get_proposal", ask).await.error(),
        "ACCESS_DENIED"
    );
}

/// What `get_project` gives can be sent back as it is.
#[test]
fn current_project_can_be_sent_back() {
    let memory = PlcMemory::new().into_arc();
    let symbols = SymbolTable::new();
    let engine = PlcEngine::new(Arc::clone(&memory));
    let tank = include_str!("../../../../programs/water_tank_dual_pump.json");
    engine.load_program(compile(serde_json::from_str(tank).unwrap()).unwrap());
    let map = ModbusMap::new();
    let tank_map = include_str!("../../../../programs/water_tank_modbus_map.json");
    let tank_map: ModbusMapSnapshot = serde_json::from_str(tank_map).unwrap();
    let addresses = |map: &ModbusMapSnapshot| -> usize {
        map.entries.iter().map(|e| usize::from(e.length)).sum()
    };
    let count = addresses(&tank_map);
    map.set_all(tank_map).unwrap();
    let workshop = Workshop::new(engine, symbols, map, MemoryConfigStore::new(), memory);
    let current = workshop.current();
    let project = json!({"program": current["program"], "modbusMap": current["modbusMap"]});
    let spec: ProjectSpec = serde_json::from_value(project).unwrap();
    let done = workshop.check(&spec);
    assert_eq!(text(&done.errors), "");
    assert_eq!(done.program.unwrap().rungs.len(), 50);
    assert_eq!(addresses(&done.map.unwrap()), count);
}

/// A client only asks for a transfer; the user decides.
#[tokio::test]
async fn a_transfer_to_tia_portal_waits_for_the_user() {
    let lab = Lab::new().await;
    let target = json!({"processId": 4, "version": 19, "cpu": "PLC_1"});
    let ask = json!({
        "assetId": "plc-sim", "direction": "to_tia", "target": target, "title": "t", "summary": "s",
    });
    let sent = lab
        .call(ENGINEER, "tia_request_transfer", ask.clone())
        .await;
    assert_conforms("tia_request_transfer", sent.data());
    let id = sent.data()["transferId"].as_str().unwrap().to_string();
    let state = json!({"assetId": "plc-sim", "transferId": id});
    let reply = lab.call(ENGINEER, "tia_get_transfer", state.clone()).await;
    assert_conforms("tia_get_transfer", reply.data());
    assert_eq!(reply.data()["state"], "pending");
    // A newer request takes back the older one, which nobody can start any more.
    lab.call(ENGINEER, "tia_request_transfer", ask).await;
    assert!(lab.workshop.tia.decide(&id, true, "").is_err());
    let reply = lab.call(ENGINEER, "tia_get_transfer", state).await;
    assert_eq!(reply.data()["state"], "superseded");
    assert!(lab.workshop.tia.decide("T2", false, "nie teraz").is_ok());
    // Without a project for Siemens there is nothing to show.
    let look = json!({"assetId": "plc-sim", "target": target});
    let reply = lab.call(ENGINEER, "tia_preview_transfer", look).await;
    assert_conforms("tia_preview_transfer", reply.data());
    assert!(reply.data()["error"]
        .as_str()
        .unwrap()
        .starts_with("NOT_SIEMENS"));
}

#[tokio::test]
async fn a_project_for_siemens_is_shown_in_its_notation() {
    let lab = Lab::new().await;
    lab.workshop
        .tia
        .set_project(Some(crate::tia::model::Project::default()));
    let asset = json!({"assetId": "plc-sim"});
    let project = lab.call(ENGINEER, "get_project", asset).await;
    assert_conforms("get_project", project.data());
    assert_eq!(project.data()["controller"], "siemens");
    let logic = json!({"program": {"name": "S", "networks": [
        {"logic": "%I0.0 & %MW10 > 100 -> MOVE(5, %MW12), %Q0.1"},
    ]}});
    let checked = checked(logic);
    assert!(checked.errors.is_empty(), "{:?}", checked.errors);
}
