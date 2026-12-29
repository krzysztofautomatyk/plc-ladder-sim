//! Scenes and what the editors make.

use super::*;

#[test]
fn a_scene_is_changed_entry_by_entry() {
    use crate::s7::scene::{check, entries, patch, Change, Settings, Texts, LIBRARY};
    let cpu = signals().cpu();
    let change = |v: Value| serde_json::from_value::<Vec<Change>>(v).unwrap();
    let go = |old: &Texts, v: Value| patch(old, &Settings::default(), &change(v));
    assert_eq!(LIBRARY.len(), 77);
    // The symbols of the application pass what a client has to pass.
    let own = json!({"format": 1, "symbols": serde_json::from_str::<Value>(include_str!(
        "../../../../src/features/hmi/library.json")).unwrap()});
    crate::s7::scene::Hmi::read(&own).unwrap();
    let (one, ..) = go(&Texts::default(), json!([
        {"list": "plant.initial", "put": [{"to": "A", "value": "1"}, {"to": "B", "value": "1"}, {"to": "A", "value": "0"}]},
        {"list": "plant.links", "put": [{"to": "C", "when": "TRUE"}]}]))
    .unwrap();
    assert_eq!(one.hmi, "", "a project without a drawing gets none");
    let (two, plan, _) = go(&one, json!([
        {"list": "plant.initial", "put": [{"to": "A", "value": "7"}], "remove": ["B"]},
        {"list": "hmi.screens", "put": [{"id": "s", "name": "Linia", "width": 800, "height": 400}]},
        {"list": "hmi.symbols", "put": [{"id": "x", "w": 10, "h": 10, "params": ["on"], "svg": "<svg><rect id=\"a\"/></svg>",
            "rules": [{"layer": "a", "when": "{on}", "fill": "#ff0000"}, {"layer": "b", "when": "TRUE"}]}]},
        {"list": "hmi.items", "screen": "s", "put": [
            {"id": "1", "kind": "symbol", "use": "x", "with": {"on": "\"D\".run"}},
            {"id": "2", "kind": "symbol", "use": "motor", "drive": "M1"},
            {"id": "3", "kind": "symbol", "use": "none", "action": {"do": "hold", "to": "\"D\".start"}},
            {"id": "4", "kind": "value", "value": "\"D\".gone"}]}]))
    .unwrap();
    assert_eq!((plan.initial.len(), plan.links.len()), (1, 1));
    let (three, plan, hmi) = go(&two, json!([
        {"list": "hmi.screens", "put": [{"id": "s", "name": "Nowa", "width": 900, "height": 400}]}])).unwrap();
    assert_eq!(hmi.screens[0].items.len(), 4, "a screen keeps its items");
    assert_eq!(
        entries(&three, "hmi.screens", "").unwrap()[0]["itemCount"],
        4
    );
    let told: Vec<String> = check(&hmi, &plan, &cpu.program)
        .iter()
        .map(|p| format!("{} {}", p.place, p.text))
        .collect();
    assert_eq!(
        told,
        [
            "x layer b",
            "s/2 drive M1",
            "s/3 symbol none",
            "s/4 \"D\".gone"
        ]
    );
    for svg in [
        "<svg><script>1</script></svg>",
        "<svg onload=\"x\"/>",
        "<svg><image href=\"http://a\"/></svg>",
        "<g/>",
        "",
        "<svg><rect fill=\"url(http://a)\"/></svg>",
        "<!DOCTYPE svg [<!ENTITY a \"b\">]><svg/>",
    ] {
        let bad = go(
            &three,
            json!([{"list": "hmi.symbols", "put": [{"id": "y", "w": 1, "h": 1, "svg": svg}]}]),
        );
        assert!(bad.is_err(), "{svg}");
    }
    for bad in [
        json!([{"list": "plant.none"}]),
        json!([{"list": "plant.links", "put": [{"when": "1"}]}]),
        json!([{"list": "plant.links", "put": [{"to": "A", "whenn": "1"}]}]),
        json!([{"list": "hmi.items", "screen": "q"}]),
    ] {
        assert!(go(&three, bad).unwrap_err().starts_with("BAD_SCENE"));
    }
    assert_ne!(two.revision(), three.revision());
}

/// The file is written by the editors of the window (`src/features/step7/model/edited.test.ts`).
#[test]
fn what_the_editors_make_is_built_and_runs() {
    let blocks: serde_json::Map<String, Value> = serde_json::from_str(include_str!(
        "../../../../src/features/step7/model/edited.blocks.json"
    ))
    .unwrap();
    let mut made = Made::new().db("D", "back Bool");
    let mut main = String::new();
    for (name, body) in blocks {
        let language = if name == "Seq" { "GRAPH" } else { "SCL" };
        made = made
            .item(json!({"kind": "block", "class": "FB", "name": name, "language": language, "body": body}))
            .instance(&format!("i{name}"), &name);
        main += &format!("\"i{name}\"();\n");
    }
    let mut cpu = made.main(&main).cpu();
    let all =
        |cpu: &Cpu, names: &[&str]| -> Vec<String> { names.iter().map(|n| get(cpu, n)).collect() };
    for name in ["Boxes", "Drawn", "Scl", "Stl"] {
        set(&mut cpu, &format!("\"i{name}\".a"), "1");
        set(&mut cpu, &format!("\"i{name}\".i"), "7");
    }
    scans(&mut cpu, 2);
    let wanted = [
        "\"iDrawn\".q",
        "\"iDrawn\".j",
        "\"iScl\".j",
        "\"iStl\".j",
        "\"iStl\".q",
    ];
    assert_eq!(all(&cpu, &wanted), ["FALSE", "12", "14", "10", "TRUE"]);
    scans(&mut cpu, 12);
    assert_eq!(get(&cpu, "\"iDrawn\".q"), "TRUE", "the timer has run out");
    set(&mut cpu, "\"iDrawn\".b", "1");
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"iDrawn\".q"), "FALSE", "a negated input");

    let seq = ["\"iSeq\".a", "\"iSeq\".b", "\"iSeq\".i", "\"iSeq\".S_NO"];
    assert_eq!(all(&cpu, &seq), ["TRUE", "FALSE", "0", "1"]);
    set(&mut cpu, "\"iSeq\".q", "1");
    scans(&mut cpu, 1);
    set(&mut cpu, "\"iSeq\".q", "0");
    scans(&mut cpu, 3);
    assert_eq!(all(&cpu, &seq), ["FALSE", "TRUE", "1", "2"]);
    set(&mut cpu, "\"D\".back", "1");
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu, &seq), ["TRUE", "FALSE", "1", "1"]);
}

#[test]
fn a_scene_of_a_file_is_read_as_strictly_as_one_of_a_client() {
    use crate::s7::scene::{verify, Texts, MAX_PLANT};
    let of = |plant: &str, hmi: &str| {
        verify(&Texts {
            plant: plant.into(),
            hmi: hmi.into(),
        })
    };
    let safe = r#"{"initial": [{"to": "a", "value": "1", "origin": "safety"}, {"to": "b", "value": "1"}],
        "links": [{"to": "c", "when": "TRUE", "assumed": true}]}"#;
    // Safety counts as assumed, whether somebody has said so or not.
    assert_eq!(of(safe, "").unwrap().unwrap().assumed(), (2, 1));
    assert!(of("", "").unwrap().is_none());
    for bad in [
        "[1]",
        "{",
        r#"{"initial": [null]}"#,
        r#"{"tracks": [null]}"#,
        r#"{"initial": [{"to": 5}]}"#,
        r#"{"nothing": 1}"#,
    ] {
        assert!(of(bad, "").is_err(), "{bad}");
    }
    assert!(of("", r#"{"screens": [{"id": "a", "what": 1}]}"#).is_err());
    let long = format!(r#"{{"name": "{}"}}"#, "x".repeat(MAX_PLANT));
    assert!(of(&long, "").is_err());
}
