//! Tests of `readable`.

use super::*;
use serde_json::{json, Value};

fn text(parts: Value, wires: Value) -> String {
    let g: Graph = serde_json::from_value(json!({"parts": parts, "wires": wires})).unwrap();
    graph(&g)
}

fn contact(id: u32, of: &str) -> Value {
    json!({"id": id, "name": "Contact", "reads": {"operand": of}})
}

#[test]
fn a_rung_becomes_an_expression() {
    let mut stop = contact(3, "\"Stop\"");
    stop["negated"] = json!(["operand"]);
    let out = text(
        json!([
            contact(1, "\"Start\""), contact(2, "\"Motor\""), stop,
            {"id": 4, "name": "O", "card": 2},
            {"id": 5, "name": "Coil", "reads": {"operand": "\"Motor\""}},
        ]),
        json!([
            [0, "", 1, "in"],
            [0, "", 2, "in"],
            [1, "out", 4, "in1"],
            [2, "out", 4, "in2"],
            [4, "out", 3, "in"],
            [3, "out", 5, "in"],
        ]),
    );
    assert_eq!(
        out,
        "\"Motor\" := (\"Start\" OR \"Motor\") AND NOT \"Stop\""
    );
}

#[test]
fn boxes_name_their_pins_and_run_after_what_feeds_them() {
    let out = text(
        json!([
            {"id": 9, "name": "SCoil", "reads": {"operand": "#late"}},
            {"id": 7, "name": "TON", "instance": "\"T1\"", "choices": [["time_type", "Time"]],
                "reads": {"PT": "T#5s"}, "writes": {"ET": ["#et"]}},
            {"id": 6, "name": "Gt", "reads": {"in1": "#level", "in2": "80"}},
            {"id": 8, "name": "Motor", "call": "FB", "instance": "\"M1\"", "reads": {"Speed": "50"}},
        ]),
        json!([[6, "out", 7, "IN"], [7, "Q", 9, "in"], [0, "", 8, "en"]]),
    );
    assert_eq!(
        out,
        "n7: TON<Time> \"T1\"(IN := (#level > 80), PT := T#5s, ET => #et)\n\
         SET #late WHEN n7.Q\n\
         n8: FB \"Motor\" \"M1\"(Speed := 50)"
    );
}

#[test]
fn a_result_for_several_places_has_a_name_and_a_loop_ends() {
    let coil = |id: u32, of: &str| json!({"id": id, "name": "Coil", "reads": {"operand": of}});
    let out = text(
        json!([
            contact(1, "\"A_very_long_name_of_a_tag\""),
            coil(2, "#a"),
            coil(3, "#b")
        ]),
        json!([[1, "out", 2, "in"], [1, "out", 3, "in"]]),
    );
    assert_eq!(
        out,
        "n1 := \"A_very_long_name_of_a_tag\"\n#a := n1\n#b := n1"
    );
    let gate = |id: u32| json!({"id": id, "name": "A", "card": 1});
    let round = json!([[1, "out", 2, "in1"], [2, "out", 1, "in1"]]);
    assert_eq!(text(json!([gate(1), gate(2)]), round), "");
}

#[test]
fn a_data_block_keeps_types_start_values_and_comments() {
    let db: Item = serde_json::from_value(json!({
        "id": 1, "kind": "block", "class": "GlobalDB", "number": 5, "name": "Data", "language": "DB",
        "body": {"sections": [{"name": "Static", "members": [
            {"name": "Limit", "type": "Int", "start": "80", "comment": "\u{1}en-GB\u{2}High\u{1}pl-PL\u{2}Górny\npróg"},
            {"name": "Motor", "type": "Struct", "members": [{"name": "On", "type": "Bool", "retain": true}]},
            {"name": "List", "type": "Array[0..1] of Int", "elements": [["1", "7"]]},
        ]}]},
    }))
    .unwrap();
    assert_eq!(heading(&db), "DB5 \"Data\"");
    assert_eq!(
        item(&db, "pl-PL"),
        "STATIC\n  Limit : Int := 80; // Górny próg\n  Motor : Struct;\n    On : Bool; // RETAIN\n  \
         List : Array[0..1] of Int;\n    [1] := 7;\n"
    );
}
