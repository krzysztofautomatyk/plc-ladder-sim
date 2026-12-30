//! Programs run through steps.

use super::*;

#[test]
fn run_follows_the_scenario() {
    let steps = json!([
        {"runMs": 100, "expect": {"Motor": 0}},
        {"set": {"Start_PB": 1}, "runMs": 20, "expect": {"Motor": true}},
        {"set": {"Start_PB": 0}, "runMs": 1000, "expect": {"Motor": 1, "Temp_Max": 80}},
        {"set": {"Temp": 81}, "runMs": 40, "expect": {"Motor": 0, "Hot": 1}},
        {"set": {"Temp": 20}, "runMs": 40, "expect": {"Motor": 1}},
    ]);
    let result = run(motor(), json!({"steps": steps, "watch": ["Motor", "Temp"]})).unwrap();
    assert_eq!(result["passed"], false);
    let passed: Vec<bool> = (0..5)
        .map(|i| result["steps"][i]["passed"] == true)
        .collect();
    assert_eq!(passed, [true, true, true, true, false]);
    assert_eq!(
        result["steps"][4]["failed"],
        json!([{"name": "Motor", "expected": 1, "actual": 0}])
    );
    assert_eq!(result["steps"][3]["watch"], json!({"Motor": 0, "Temp": 81}));
    assert_eq!(
        result["changes"],
        json!([
            {"atMs": 120, "name": "Motor", "value": 1},
            {"atMs": 1160, "name": "Motor", "value": 0},
        ])
    );
}

#[test]
fn run_counts_time_and_tells_of_a_fault() {
    let timer = program(&["I0 & TON(T0, 2s) -> Q0"]);
    let steps = json!([
        {"set": {"I0": 1}, "runMs": 2000, "expect": {"Q0": 0, "TV0": 1980}},
        {"runMs": 20, "expect": {"Q0": 1, "T0": 1}},
    ]);
    let result = run(timer, json!({"steps": steps})).unwrap();
    assert_eq!(result["passed"], true, "{result}");

    let steps = json!([{"runMs": 100}, {"set": {"I0": 1}, "runMs": 100}]);
    for (logic, reason) in [
        ("I0 -> DIV(R1, R2, R3)", "divide by zero"),
        ("I0 -> SUB(R1, R4, R3)", "below 0"),
    ] {
        let mut project = program(&[logic]);
        project["initialValues"] = json!({"R4": 1});
        let result = run(project, json!({"steps": steps})).unwrap();
        assert_eq!(result["passed"], false);
        assert_eq!(
            (&result["fault"]["step"], &result["fault"]["atMs"]),
            (&json!(1), &json!(120))
        );
        assert!(result["fault"]["reason"].as_str().unwrap().contains(reason));
    }
}

#[test]
fn run_refuses_what_it_cannot_do() {
    let endless = json!([{"runMs": 600_000}, {"runMs": 600_000}]);
    for (scenario, at) in [
        (json!({"steps": []}), "steps"),
        (json!({"cycleMs": 1, "steps": [{"runMs": 1}]}), "cycleMs"),
        (json!({"steps": endless}), "steps"),
        (
            json!({"steps": [{"runMs": 1, "expect": {"Nope": 1}}]}),
            "steps[0].expect",
        ),
        (
            json!({"steps": [{"runMs": 1, "set": {"Motor": 5}}]}),
            "steps[0].set",
        ),
        (
            json!({"steps": [{"runMs": 1}], "watch": ["R9999"]}),
            "watch",
        ),
        (json!({"steps": [{"runMs": 1}], "watch": ["R1.2"]}), "watch"),
    ] {
        assert_eq!(run(motor(), scenario).unwrap_err().at, at);
    }
}

/// The longest run of a real program comes to its end.
#[test]
fn run_of_the_longest_test_ends() {
    longest_run();
}

/// It also stays far from the time limit, so that the limit is there for slow computers only.
/// `cargo test --release longest_test_is_quick -- --ignored`
#[test]
#[ignore = "measures time, so it needs a release build and the computer for itself"]
fn run_of_the_longest_test_is_quick() {
    let started = std::time::Instant::now();
    longest_run();
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_secs(4), "{took:?}");
}

fn longest_run() {
    let tank = include_str!("../../../../programs/water_tank_dual_pump.json");
    let tank: LadderProgram = serde_json::from_str(tank).unwrap();
    let logic: Vec<String> = tank
        .rungs
        .iter()
        .map(|r| crate::plc::notation::format_rung(r, &|_| None))
        .collect();
    let logic: Vec<&str> = logic.iter().map(String::as_str).collect();
    let mut project = program(&logic);
    // As the application seeds this program.
    project["initialValues"] = json!({"R100": 500, "R101": 150, "R102": 10, "R105": 200,
        "R106": 700, "R107": 800, "R108": 100, "R110": 1000, "R115": 1, "R116": 60, "I0": 1});
    let result = run(project, json!({"steps": [{"runMs": 600_000}]})).unwrap();
    assert_eq!(result["fault"], Value::Null);
    assert_eq!(result["steps"][0]["atMs"], 600_000);
}
