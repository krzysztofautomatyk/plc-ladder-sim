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
        ("start_stop", "I0 & !I1 -> Q0"),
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
    ];
    let all = exercises();
    assert_eq!(all.len(), wrong.len());
    for (id, text) in wrong {
        let e = all.iter().find(|e| e.id == id).unwrap();
        let verdict = run(vec![net(text)], &e.steps);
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
