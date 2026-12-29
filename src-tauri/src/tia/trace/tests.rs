//! Tests of `trace`.

use super::*;
use serde_json::{json, Value};

fn block(id: usize, name: &str, class: &str, sections: Value, networks: Value) -> Value {
    json!({"id": id, "kind": "block", "name": name, "class": class,
        "body": {"sections": sections, "networks": networks}})
}

fn cpu(items: Value) -> MirrorCpu {
    serde_json::from_value(json!({"name": "PLC", "items": items})).unwrap()
}

fn fbd(parts: Value, wires: Value) -> Value {
    json!({"language": "FBD", "graph": {"parts": parts, "wires": wires}})
}

fn short(o: &Origin) -> Vec<(usize, usize, &str, &str)> {
    let all = o.writers.iter();
    all.map(|w| (w.item, w.network, w.how, w.condition.as_str()))
        .collect()
}

/// Main calls the function and the block; both hand a condition on through their pins.
fn line() -> MirrorCpu {
    let gate = fbd(
        json!([{"id": 1, "name": "A", "card": 2, "negated": ["in2"],
                "reads": {"in1": "#Run", "in2": "#Stop"}},
            {"id": 2, "name": "Coil", "reads": {"operand": "#Out"}}]),
        json!([[1, "out", 2, "in"]]),
    );
    let call = fbd(
        json!([{"id": 5, "name": "Gate", "call": "FC",
            "pins": [["Run", "Input", "Bool"], ["Stop", "Input", "Bool"], ["Out", "Output", "Bool"]],
            "reads": {"Run": "\"DB\".Wanted", "Stop": "\"Estop\""},
            "writes": {"Out": ["\"DB\".Go"]}}]),
        json!([]),
    );
    let motor = fbd(
        json!([{"id": 3, "name": "Motor", "call": "FB", "instance": "\"M1\"",
            "pins": [["On", "Input", "Bool"], ["Data", "InOut", "\"T\""], ["Runs", "Output", "Bool"]],
            "reads": {"On": "\"DB\".Go", "Data": "\"DB\".Motor"},
            "writes": {"Runs": ["\"Lamp\""]}}]),
        json!([]),
    );
    let latch = fbd(
        json!([{"id": 1, "name": "Sr", "reads":
            {"s": "#On", "r1": "#Data.Reset", "operand": "#Runs"}},
            {"id": 2, "name": "Contact", "reads": {"operand": "#Runs"}},
            {"id": 3, "name": "Coil", "reads": {"operand": "#Data.Busy"}}]),
        json!([[0, "", 2, "in"], [2, "out", 3, "in"]]),
    );
    cpu(json!([
        block(1, "Main", "OB", json!([]), json!([call, motor])),
        block(2, "Gate", "FC", json!([
            {"name": "Input", "members": [{"name": "Run"}, {"name": "Stop"}]},
            {"name": "Output", "members": [{"name": "Out"}]}]), json!([gate])),
        block(3, "Motor", "FB", json!([
            {"name": "Input", "members": [{"name": "On"}]},
            {"name": "Output", "members": [{"name": "Runs"}]},
            {"name": "InOut", "members": [{"name": "Data"}]}]), json!([latch])),
        {"id": 4, "kind": "block", "name": "M1", "class": "InstanceDB",
            "body": {"facts": {"InstanceOfName": "Motor"}}},
    ]))
}

#[test]
fn a_signal_is_followed_through_the_pins_to_its_root() {
    let cpu = line();
    let of = |name: &str| origins(&cpu, name);
    assert_eq!(short(&of("\"Lamp\"")), [(1, 2, "assign", "\"M1\".Runs")]);
    assert_eq!(
        short(&of("\"M1\".Runs")),
        [
            (3, 1, "set", "\"M1\".On"),
            (3, 1, "reset", "\"DB\".Motor.Reset")
        ]
    );
    assert_eq!(short(&of("\"M1\".On")), [(1, 2, "assign", "\"DB\".Go")]);
    // Inside the function, with the names of the one that calls it.
    let go = of("\"DB\".Go");
    assert_eq!(
        short(&go),
        [(2, 1, "assign", "\"DB\".Wanted AND NOT \"Estop\"")]
    );
    assert_eq!(go.writers[0].operand, "#Out");
    assert_eq!(go.writers[0].needs, ["\"DB\".Wanted", "\"Estop\""]);
    // A member of a structure that goes through an InOut pin.
    assert_eq!(
        short(&of("\"DB\".Motor.Busy")),
        [(3, 1, "assign", "\"M1\".Runs")]
    );
    // Nobody sets the root, and no name is not everything.
    assert_eq!(of("\"Estop\""), Origin::default());
    assert_eq!(of(""), Origin::default());
    assert_eq!(of("#Run"), Origin::default());
}

#[test]
fn a_function_that_is_called_twice_keeps_its_local_names_apart() {
    let call = |run: &str, out: &str| {
        fbd(
            json!([{"id": 1, "name": "Copy", "call": "FC",
                "pins": [["In", "Input", "Bool"], ["Out", "Output", "Bool"]],
                "reads": {"In": run}, "writes": {"Out": [out]}}]),
            json!([]),
        )
    };
    let own = fbd(
        json!([{"id": 1, "name": "Coil", "reads": {"in": "#In", "operand": "#Out"}},
            {"id": 2, "name": "Coil", "reads": {"in": "#In", "operand": "\"Any\""}}]),
        json!([]),
    );
    let cpu = cpu(json!([
        block(
            1,
            "Main",
            "OB",
            json!([]),
            json!([call("\"a\"", "\"x\""), call("\"b\"", "\"y\"")])
        ),
        block(
            2,
            "Copy",
            "FC",
            json!([{"name": "Input", "members": [{"name": "In"}]}]),
            json!([own])
        ),
    ]));
    assert_eq!(short(&origins(&cpu, "\"x\"")), [(2, 1, "assign", "\"a\"")]);
    assert_eq!(short(&origins(&cpu, "\"y\"")), [(2, 1, "assign", "\"b\"")]);
    // Which of the two calls is meant is not known, so nothing is claimed.
    assert_eq!(short(&origins(&cpu, "\"Any\"")), [(2, 1, "assign", "#In")]);
}

#[test]
fn texts_steps_and_blocks_without_code() {
    let scl = "// \"DB\".x := TRUE;\nIF #go THEN\n  \"DB\".x := \"a\" AND T#5s > #t;\nEND_IF;\n\
               \"I1\"(In := \"b\", Out => \"c\");\nIF \"DB\".x = TRUE THEN ; END_IF;";
    let stl = "      A     \"a\"\n      =     \"DB\".y\n      A     \"DB\".y";
    let text = |language: &str, text: &str| json!([{"language": language, "text": text}]);
    let mut graph = block(3, "Seq", "FB", json!([]), json!([]));
    graph["body"]["sequence"] = json!({"steps":
        [{"number": 2, "name": "Move", "actions": [["N", "\"DB\".z"], ["", ""]]}]});
    let cpu = cpu(json!([
        block(1, "Main", "OB", json!([]), text("SCL", scl)),
        block(2, "Old", "FC", json!([]), text("STL", stl)),
        graph,
        {"id": 4, "kind": "block", "name": "F_Stop", "class": "FB", "protected": true, "body":
            {"sections": [{"name": "Output", "members": [{"name": "Ok"}]}]}},
        {"id": 5, "kind": "block", "name": "F1", "class": "InstanceDB",
            "body": {"facts": {"InstanceOfName": "F_Stop"}}},
    ]));
    let x = origins(&cpu, "\"DB\".x");
    assert_eq!(x.writers.len(), 1);
    assert_eq!((x.writers[0].line, x.writers[0].how), (3, "text"));
    assert_eq!(x.writers[0].needs, ["\"a\"", "#t"]);
    assert_eq!(origins(&cpu, "\"c\"").writers.len(), 1);
    assert_eq!(origins(&cpu, "\"I1\".In").writers[0].needs, ["\"b\""]);
    assert_eq!(origins(&cpu, "\"DB\".y").writers[0].line, 2);
    assert_eq!(origins(&cpu, "\"DB\".z").writers[0].at, "S2 Move");
    assert_eq!(origins(&cpu, "\"F1\".Ok").closed, "F_Stop");
}
