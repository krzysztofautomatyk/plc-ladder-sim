//! The ladder simulation for an operator.

use super::*;

#[tokio::test]
async fn an_operator_controls_the_ladder_simulation() {
    let bench = Bench::empty().await;
    let lab = &bench.lab;
    let none = bench
        .call(OPERATOR, "control_simulation", json!({"action": "run"}))
        .await;
    assert!(none["error"].as_str().unwrap().starts_with("NO_PROGRAM"));
    lab.engine.load_program(compile(demo_program()).unwrap());
    lab.workshop_symbols(vec![tag("s1", MemArea::Holding, 7, DataType::Word)]);
    let values = json!({"values": {"I3": true, "M2": 1, "name of s1": 1234, "MR1": 5, "IW2": 6}});
    let written = bench.done("write_values", values).await;
    assert_eq!(written["values"].as_array().unwrap().len(), 5);
    let names = json!({"names": ["R7", "I3"]});
    let state = bench.call(ENGINEER, "get_app_state", names).await;
    assert_eq!(state["values"][0]["value"], 1234);
    assert_eq!(state["values"][1]["value"], 1);
    assert_eq!(state["modbus"]["running"], json!(false));

    for wrong in [
        json!({"I3": 0, "R9": 70_000}),
        json!({"I3": 0, "Nic": 1}),
        json!({"I3": 0, "Q0": 2}),
        json!({}),
    ] {
        for tool in ["write_values", "force_values"] {
            let data = bench.call(OPERATOR, tool, json!({"values": wrong})).await;
            assert!(
                data["error"].as_str().unwrap().starts_with("BAD_VALUES"),
                "{data}"
            );
        }
    }
    let state = bench
        .call(ENGINEER, "get_app_state", json!({"names": ["I3"]}))
        .await;
    assert_eq!(
        (&state["values"][0]["value"], &state["values"][0]["forced"]),
        (&json!(1), &json!(false))
    );

    let forced = bench
        .done("force_values", json!({"values": {"I0": true, "R7": 9}}))
        .await;
    assert_eq!(forced["values"][0]["forced"], json!(true));
    bench
        .done("force_values", json!({"values": {"R7": null}}))
        .await;
    bench
        .done("force_values", json!({"releaseAll": true}))
        .await;
    let state = bench.call(ENGINEER, "get_app_state", json!({})).await;
    assert_eq!(state["ladder"]["forces"], json!([]));
    assert_eq!(state["audit"][0]["action"], "RELEASE_ALL_FORCES");

    let ran = bench
        .done(
            "control_simulation",
            json!({"action": "run", "cycleMs": 10}),
        )
        .await;
    assert_eq!(
        (&ran["state"], &ran["cycleMs"]),
        (&json!("run"), &json!(10))
    );
    let busy = bench
        .call(OPERATOR, "control_simulation", json!({"action": "reset"}))
        .await;
    assert!(busy["error"].as_str().unwrap().starts_with("RUNNING"));
    tokio::time::sleep(Duration::from_millis(60)).await;
    bench
        .done("control_simulation", json!({"action": "stop"}))
        .await;
    assert!(
        bench.call(ENGINEER, "get_app_state", json!({})).await["ladder"]["scans"].as_u64()
            > Some(0)
    );
    bench
        .done("control_simulation", json!({"action": "reset"}))
        .await;
    let state = bench
        .call(ENGINEER, "get_app_state", json!({"names": ["R7"]}))
        .await;
    assert_eq!(state["values"][0]["value"], 0);
    let actions = [
        "WRITE_VALUES",
        "SET_FORCE",
        "RELEASE_FORCE",
        "RELEASE_ALL_FORCES",
        "SET_CYCLE_MS",
        "START_SIMULATION",
        "STOP_SIMULATION",
        "RESET_MEMORY",
    ];
    for action in actions {
        assert!(!bench.told(action).is_empty(), "{action}");
    }
    assert_eq!(
        state["ladder"]["state"],
        serde_json::to_value(PlcRunState::Stop).unwrap()
    );
}
