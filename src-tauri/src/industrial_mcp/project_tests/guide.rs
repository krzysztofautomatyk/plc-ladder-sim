//! What the guide promises to a client.

use super::*;

// ---------------------------------------------------------------------------
// The guide
// ---------------------------------------------------------------------------

/// The examples under `## Patterns`: title and networks.
fn patterns() -> Vec<(String, Vec<String>)> {
    let part = GUIDE.split("## Patterns").nth(1).unwrap();
    let part = part.split("\n## ").next().unwrap();
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    let mut fresh = true;
    for line in part.lines() {
        let Some(line) = line.strip_prefix("    ") else {
            fresh = true;
            continue;
        };
        if fresh {
            found.push((line.to_string(), Vec::new()));
            fresh = false;
        } else {
            found.last_mut().unwrap().1.push(line.to_string());
        }
    }
    found
}

/// A pattern as a project; its tags get addresses by how they are used.
fn pattern(title: &str) -> Value {
    let (_, logic) = patterns()
        .into_iter()
        .find(|p| p.0.contains(title))
        .unwrap();
    let words = ["Level", "Level_Start", "Level_Stop"];
    let mut names = std::collections::BTreeSet::new();
    for word in logic
        .join(" ")
        .split(|c: char| !c.is_alphanumeric() && c != '_')
    {
        if crate::plc::notation::is_tag_name(word) && word != "reset" {
            names.insert(word.to_string());
        }
    }
    let tags: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let area = if words.contains(&name.as_str()) {
                "R"
            } else {
                "M"
            };
            json!({"name": name, "address": format!("{area}{}", 100 + i)})
        })
        .collect();
    let logic: Vec<&str> = logic.iter().map(String::as_str).collect();
    json!({"program": networks(&logic), "tags": tags})
}

fn passes(title: &str, steps: Value) {
    let result = run(pattern(title), json!({"steps": steps})).unwrap();
    assert_eq!(result["passed"], true, "{title}: {result:#}");
}

#[test]
fn guide_patterns_do_what_they_say() {
    assert_eq!(patterns().len(), 6);
    passes(
        "Seal-in",
        json!([
            {"set": {"Stop_PB": 1, "Overload_OK": 1}, "runMs": 40, "expect": {"Motor_Run": 0}},
            {"set": {"Start_PB": 1}, "runMs": 40, "expect": {"Motor_Run": 1}},
            {"set": {"Start_PB": 0}, "runMs": 40, "expect": {"Motor_Run": 1}},
            {"set": {"Stop_PB": 0}, "runMs": 40, "expect": {"Motor_Run": 0}},
            {"set": {"Stop_PB": 1}, "runMs": 40, "expect": {"Motor_Run": 0}},
        ]),
    );
    passes(
        "Blinker",
        json!([
            {"runMs": 900, "expect": {"M10": 0}},
            {"runMs": 200, "expect": {"M10": 1}},
            {"runMs": 800, "expect": {"M10": 1}},
            {"runMs": 200, "expect": {"M10": 0}},
            {"runMs": 1000, "expect": {"M10": 1}},
        ]),
    );
    passes(
        "Hysteresis",
        json!([
            {"set": {"Level_Start": 80, "Level_Stop": 20, "Level": 50}, "runMs": 40, "expect": {"Pump_Request": 0}},
            {"set": {"Level": 80}, "runMs": 40, "expect": {"Pump_Request": 1}},
            {"set": {"Level": 50}, "runMs": 40, "expect": {"Pump_Request": 1}},
            {"set": {"Level": 20}, "runMs": 40, "expect": {"Pump_Request": 0}},
            {"set": {"Level": 50}, "runMs": 40, "expect": {"Pump_Request": 0}},
        ]),
    );
    passes(
        "Take turns",
        json!([
            {"set": {"Pump_Request": 1}, "runMs": 100, "expect": {"Pump2_Next": 0}},
            {"set": {"Pump_Request": 0}, "runMs": 100, "expect": {"Pump2_Next": 1}},
            {"set": {"Pump_Request": 1}, "runMs": 100, "expect": {"Pump2_Next": 1}},
            {"set": {"Pump_Request": 0}, "runMs": 100, "expect": {"Pump2_Next": 0}},
        ]),
    );
    passes(
        "Latched alarm",
        json!([
            {"set": {"Motor_Run": 1}, "runMs": 2900, "expect": {"Alarm": 0}},
            {"runMs": 200, "expect": {"Alarm": 1}},
            {"set": {"Ack_PB": 1}, "runMs": 40, "expect": {"Alarm": 1}},
            {"set": {"Ack_PB": 0, "Feedback": 1}, "runMs": 40, "expect": {"Alarm": 1}},
            {"set": {"Ack_PB": 1}, "runMs": 40, "expect": {"Alarm": 0}},
        ]),
    );
    let mut steps = Vec::new();
    for count in 1..=10 {
        steps.push(
            json!({"set": {"Part_Sensor": 1}, "runMs": 40, "expect": {"Batch_Done": count / 10}}),
        );
        steps.push(json!({"set": {"Part_Sensor": 0}, "runMs": 40, "expect": {"CV0": count}}));
    }
    steps.push(json!({"set": {"Reset_PB": 1}, "runMs": 40, "expect": {"Batch_Done": 0, "CV0": 0}}));
    passes("Count parts", json!(steps));
}

/// Every word of the notation that the guide shows in its tables is one.
#[test]
fn guide_examples_parse() {
    for example in [
        "(Start_PB | Motor_Run) & Stop_PB & !Fault -> Motor_Run",
        "TOF(T1, 500ms)",
        "TP(T3, 1s)",
        "CTUD(C2, 5, down=I1, reset=I2, load=I3, zero=M4)",
        "GT.REAL(R0, 3.5) -> Q0",
        "RTO(T2, 10s, reset=M1)",
        "CTU(C0, 5, reset=I3)",
        "CTD(C1, 5, load=I4)",
    ] {
        assert!(GUIDE.contains(example), "{example}");
        let any = |_: &str| crate::plc::notation::parse_address("M1");
        crate::plc::notation::parse(example, "n", &any).unwrap();
    }
    assert!(GUIDE.contains("R2048 to R3583"));
    assert!(GUIDE.len() < 20_000);
}
