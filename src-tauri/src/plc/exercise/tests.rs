use super::*;
use crate::plc::compiler::{compile, LadderProgram, Rung};
use crate::plc::notation::parse;

#[derive(Deserialize)]
struct Exercise {
    id: String,
    solution: Vec<Rung>,
    steps: Vec<Step>,
}

fn exercises() -> Vec<Exercise> {
    serde_json::from_str(include_str!(
        "../../../../src/features/exercises/exercises.json"
    ))
    .unwrap()
}

fn run(rungs: Vec<Rung>, steps: &[Step]) -> Verdict {
    let program = LadderProgram {
        rungs,
        ..LadderProgram::default()
    };
    grade(compile(program).unwrap(), steps).unwrap()
}

fn net(text: &str) -> Rung {
    let parsed = parse(text, "x", &|_| None).unwrap();
    serde_json::from_value(serde_json::json!({
        "id": text, "comment": "", "elements": parsed.elements, "or_branches": parsed.or_branches,
    }))
    .unwrap()
}

#[test]
fn every_solution_passes_and_needs_all_its_networks() {
    for e in exercises() {
        let verdict = run(e.solution.clone(), &e.steps);
        assert!(verdict.passed, "{}: {verdict:?}", e.id);
        for left_out in 0..e.solution.len() {
            let mut rungs = e.solution.clone();
            rungs.remove(left_out);
            rungs.push(net("M900 -> M901"));
            assert!(!run(rungs, &e.steps).passed, "{} without {left_out}", e.id);
        }
    }
}

#[test]
fn a_program_that_only_looks_right_fails() {
    let wrong = [
        // It does not hold itself.
        ("start_stop", "I0 & I1 -> Q0"),
        // One switch alone.
        ("stairs", "(I0 | I1) -> Q0"),
        ("delay", "TON(T0, 1s) -> Q0"),
        ("fan", "TOF(T0, 1s) -> Q0"),
        // The pulse is as long as the button is pressed.
        ("dose", "I0 -> Q0"),
        ("toggle", "I0 -> Q0"),
        ("parking", "I0 & CTU(C0, 5, reset=I2) -> Q0"),
        ("blink", "I0 -> Q0"),
        ("tank", "LT.INT(R0, 20) -> Q0"),
        ("scaling", "R0 > 24883 -> Q0"),
        ("motor_protection", "(I0 | Q0) & I1 -> Q0"),
        ("reversing", "(I0 | Q0) & I2 -> Q0;(I1 | Q1) & I2 -> Q1"),
        ("star_delta", "(I0 | Q0) & I1 -> Q0;Q0 & TON(T0, 3s) -> M0;Q0 & !M0 -> Q1;M0 -> Q2"),
        ("alarm", "I0 -> Q0, Q1"),
        ("debounce", "I0 & TON(T0, 200ms) -> Q0"),
        ("conveyors", "I0 -> Q0, Q1"),
        ("doors", "I2 & I1 -> Q0;I3 & I0 -> Q1"),
        ("two_pumps", "I0 -> Q0"),
        ("packing", "I0 & CTU(C0, 5, reset=I1) -> Q0"),
        ("sequence", "I0 -> SET(Q0);I1 -> Q1"),
        ("traffic", "I0 -> Q2;!I0 -> Q0"),
        ("service", "I0 & TON(T0, 5s) -> Q0"),
        ("two_hands", "I0 & I1 -> Q0"),
        ("sensor_break", "LT.INT(R0, -4864) -> Q0;LT.INT(R0, 13824) -> Q1"),
        ("average", "ADD.INT(R0, R1, R4);DIV.INT(R4, 2, R2);SUB.INT(R0, R1, R6);GT.INT(R6, 10) -> Q0"),
        ("recipe", "R0 == 1 -> MOVE(100, R1);R0 == 2 -> MOVE(250, R1);R0 == 3 -> MOVE(400, R1);R0 == 0 -> Q0"),
        ("peak", "MOVE(R0, R1)"),
    ];
    let all = exercises();
    assert_eq!(all.len(), wrong.len());
    for (id, text) in wrong {
        let e = all.iter().find(|e| e.id == id).unwrap();
        let verdict = run(text.split(';').map(net).collect(), &e.steps);
        assert!(!verdict.passed, "{id}");
    }
}

#[test]
fn a_verdict_says_where_and_what() {
    let steps: Vec<Step> = serde_json::from_value(serde_json::json!([
        {"set": {"R0": 5}, "run_ms": 100, "expect": [{"at": "Q0", "from": 0, "to": 0}]},
        {"set": {"I0": 1}, "run_ms": 100, "expect": [{"at": "Q0", "from": 0, "to": 0}]},
    ]))
    .unwrap();
    let verdict = run(vec![net("I0 -> Q0")], &steps);
    let told = (
        verdict.step,
        verdict.at_ms,
        verdict.at.as_str(),
        verdict.value,
    );
    assert_eq!(told, (1, 200, "Q0", 1.0));
    let fault = run(vec![net("I0 -> SUB(R1, R0, R2)")], &steps);
    assert!(!fault.passed && !fault.fault.is_empty());

    let program = || {
        compile(LadderProgram {
            rungs: vec![net("I0 -> Q0")],
            ..LadderProgram::default()
        })
        .unwrap()
    };
    for bad in [
        serde_json::json!([]),
        serde_json::json!([{"run_ms": 600_001}]),
        serde_json::json!([{"set": {"Z9": 1}}]),
        serde_json::json!([{"expect": [{"at": "Q60000"}]}]),
    ] {
        let steps: Vec<Step> = serde_json::from_value(bad).unwrap();
        assert!(grade(program(), &steps)
            .unwrap_err()
            .starts_with("BAD_EXERCISE"));
    }
}

/// Prints the networks of a solution for the file: `EXERCISE_NETWORKS="I0 -> Q0;..."`.
#[test]
#[ignore = "a tool to write new exercises with"]
fn networks_as_json() {
    let text = std::env::var("EXERCISE_NETWORKS").unwrap_or_default();
    let all: Vec<Rung> = text
        .split(';')
        .filter(|t| !t.trim().is_empty())
        .map(|t| net(t.trim()))
        .collect();
    println!("NETWORKS {}", serde_json::to_string(&all).unwrap());
}
