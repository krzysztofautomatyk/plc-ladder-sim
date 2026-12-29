//! LAD, FBD, STL and GRAPH.

use super::*;

#[test]
fn boxes_of_fbd_hand_the_current_on() {
    let graph = fbd(
        json!([
            {"id": 1, "name": "A", "card": 2, "negated": ["in2"], "reads": {"in1": "\"D\".a", "in2": "\"D\".b"}},
            part(2, "Sr", json!({"operand": "\"D\".m", "r1": "\"D\".r"}), json!({})),
            part(3, "Coil", json!({"operand": "\"D\".q"}), json!({})),
            part(4, "Add", json!({"in1": "\"D\".n", "in2": "1"}), json!({"out": ["\"D\".n"]})),
            part(5, "PBox", json!({"bit": "\"D\".e"}), json!({})),
            part(6, "RCoil", json!({"operand": "\"D\".z"}), json!({})),
        ]),
        json!([
            [1, "out", 2, "s"],
            [2, "q", 3, "in"],
            [2, "q", 5, "in"],
            [5, "out", 4, "en"],
            [4, "eno", 6, "in"]
        ]),
    );
    let mut cpu = Made::new()
        .db(
            "D",
            "a Bool; b Bool; m Bool; r Bool; q Bool; e Bool; z Bool := TRUE; n Int",
        )
        .code("OB", "Main", &[], graph)
        .cpu();
    let all = |cpu: &Cpu| ["m", "q", "n", "z"].map(|n| get(cpu, &format!("\"D\".{n}")));
    set(&mut cpu, "\"D\".a", "1");
    set(&mut cpu, "\"D\".b", "1");
    scans(&mut cpu, 2);
    assert_eq!(all(&cpu), ["FALSE", "FALSE", "0", "TRUE"]);
    set(&mut cpu, "\"D\".b", "0");
    scans(&mut cpu, 3);
    assert_eq!(
        all(&cpu),
        ["TRUE", "TRUE", "1", "FALSE"],
        "the edge counts once"
    );
    set(&mut cpu, "\"D\".r", "1");
    scans(&mut cpu, 1);
    assert_eq!(
        all(&cpu),
        ["FALSE", "FALSE", "1", "FALSE"],
        "the reset of SR wins"
    );
}

#[test]
fn ladder_jumps_over_networks() {
    let net = |parts: Value, wires: Value, labels: Value| json!({"language": "LAD", "graph": {"parts": parts, "wires": wires, "labels": labels}});
    let coil = |name: &str| part(3, "Coil", json!({"operand": name}), json!({}));
    let nets = json!([
        net(
            json!([
                part(1, "Contact", json!({"operand": "\"D\".skip"}), json!({})),
                part(2, "Jump", json!({"label": "END"}), json!({}))
            ]),
            json!([[0, "", 1, "in"], [1, "out", 2, "in"]]),
            json!([])
        ),
        net(
            json!([coil("\"D\".x")]),
            json!([[0, "", 3, "in"]]),
            json!([])
        ),
        net(
            json!([coil("\"D\".y")]),
            json!([[0, "", 3, "in"]]),
            json!(["END"])
        ),
    ]);
    let mut cpu = Made::new()
        .db("D", "skip Bool := TRUE; x Bool; y Bool")
        .code("OB", "Main", &[], nets)
        .cpu();
    scans(&mut cpu, 1);
    assert_eq!(
        ["x", "y"].map(|n| get(&cpu, &format!("\"D\".{n}"))),
        ["FALSE", "TRUE"]
    );
}

#[test]
fn stl_with_accumulators_brackets_and_pointers() {
    let text = r#"
      A     "D".a
      A(
      O     "D".b
      ON    "D".c
      )
      =     "D".q
      L     "D".x
      L     5
      +I
      T     "D".y
      L     "D".y
      L     10
      >I
      JCN   low      // jumps where it is not greater
      L     1
      T     "D".z
low:  NOP   0
      OPN   "D"
      L     DBNO
      T     "D".n
      LAR1  P#4.0
      L     DBW[AR1, P#0.0]
      T     "D".p
      A     "D".a
      FP    "D".e
      S     "D".s
      O     "D".b
      O
      A     "D".a
      A     "D".c
      =     "D".or"#;
    let mut cpu = Made::new()
        .item(json!({"kind": "block", "class": "GlobalDB", "name": "D", "number": 33, "body": {"sections": [
            section("Static", "a Bool := TRUE; b Bool; c Bool; q Bool; s Bool; e Bool; or Bool; x Int := 7; y Int; z Int; n Int; p Int")
        ]}}))
        .code("OB", "Main", &[], json!([{"language": "STL", "text": text}]))
        .cpu();
    scans(&mut cpu, 1);
    let all = ["q", "y", "z", "n", "p", "s", "or"].map(|n| get(&cpu, &format!("\"D\".{n}")));
    assert_eq!(all, ["TRUE", "12", "1", "33", "12", "TRUE", "FALSE"]);
}

#[test]
fn a_call_in_stl_has_its_parameters_below_blank_lines_and_comments() {
    let text = "call \"Add\"\n\n// the first one\n   a := 4 // four\n\n   b := \"D\".\"x//y\"\n   c := \"D\".sum\n\nset\n= \"D\".q";
    let mut cpu = Made::new()
        .db("D", "x//y Int:=3; sum Int; q Bool")
        .code(
            "FC",
            "Add",
            &[("Input", "a Int; b Int"), ("Output", "c Int")],
            json!([{"language": "SCL", "text": "#c := #a + #b;"}]),
        )
        .code(
            "OB",
            "Main",
            &[],
            json!([{"language": "STL", "text": text}]),
        )
        .cpu();
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"D\".sum"), "7");
    assert_eq!(get(&cpu, "\"D\".q"), "TRUE");
}

/// A transition whose coil is gone does not use the answer of the one before it, and the old
/// names of the actions ask the interlock.
#[test]
fn a_condition_without_a_coil_is_its_own() {
    let way = |n: u32, name: &str, parts: Value| json!({"number": n, "name": name, "language": "FBD", "graph": {"parts": parts, "wires": []}});
    let coil = |name: &str, on: &str| json!([part(9, name, json!({"in": on}), json!({}))]);
    let lone = json!([part(
        9,
        "A",
        json!({"in1": "\"D\".go", "in2": "\"D\".go"}),
        json!({})
    )]);
    let step = |n: u32, name: &str, init: bool, actions: Value| {
        json!({"number": n, "name": name, "init": init, "actions": actions, "conditions": [
            ["Interlock", {"parts": coil("IlCoil", "\"D\".free"), "wires": []}]]})
    };
    let face = json!([
        section("Output", "S_NO Int"),
        section(
            "Static",
            "T_1 G7_TransitionPlus; T_2 G7_TransitionPlus; S_1 G7_StepPlus; S_2 G7_StepPlus"
        )
    ]);
    let mut cpu = Made::new()
        .db("D", "go Bool:=1; free Bool; a Bool; no Int")
        .item(json!({"kind": "block", "class": "FB", "name": "Seq", "language": "GRAPH", "body": {"sections": face, "networks": [{"language": "GRAPH"}],
            "sequence": {
                "steps": [step(1, "S_1", true, json!([])), step(2, "S_2", false, json!([["NC", "\"D\".a"]]))],
                "transitions": [way(1, "T_1", coil("TrCoil", "\"D\".go")), way(2, "T_2", lone)],
                "links": [["S1", "T1"], ["T1", "S2"], ["S2", "T2"], ["T2", "S1"]]}}}))
        .instance("I", "Seq")
        .main("\"I\"(S_NO => \"D\".no);")
        .cpu();
    scans(&mut cpu, 4);
    assert_eq!(
        get(&cpu, "\"D\".no"),
        "2",
        "the second transition says nothing"
    );
    assert_eq!(get(&cpu, "\"D\".a"), "FALSE", "the interlock is not there");
    set(&mut cpu, "\"D\".free", "1");
    scans(&mut cpu, 2);
    assert_eq!(get(&cpu, "\"D\".a"), "TRUE");
}

/// A timer or a counter alone in a data block, as the editor makes it in an OB.
#[test]
fn a_timer_has_a_data_block_of_its_own() {
    let mut cpu = Made::new()
        .db("D", "in Bool:=1; q Bool; up Bool; full Bool")
        .instance("IEC_Timer_0_DB", "TON_TIME")
        .instance("IEC_Counter_0_DB", "CTU_INT")
        .main("\"IEC_Timer_0_DB\".TON(IN := \"D\".in, PT := T#20MS, Q => \"D\".q); \"IEC_Counter_0_DB\".CTU(CU := \"D\".in, R := FALSE, PV := 1, Q => \"D\".full);")
        .cpu();
    scans(&mut cpu, 6);
    assert_eq!(get(&cpu, "\"D\".q"), "TRUE");
    assert_eq!(get(&cpu, "\"D\".full"), "TRUE");
}

#[test]
fn a_sequence_goes_from_step_to_step() {
    let way = |n: u32, name: &str| {
        json!({"number": n, "name": name, "language": "FBD", "graph": {
            "parts": [part(9, "TrCoil", json!({"in": format!("\"D\".go{n}")}), json!({}))], "wires": []}})
    };
    let step = |n: u32, name: &str, init: bool, actions: Value| json!({"number": n, "name": name, "init": init, "actions": actions, "conditions": []});
    let face = json!([
        section("Input", "INIT_SQ Bool; OFF_SQ Bool"),
        section("Output", "S_NO Int; S_ACTIVE Bool"),
        section(
            "Static",
            "T_1 G7_TransitionPlus; T_2 G7_TransitionPlus; S_1 G7_StepPlus; S_2 G7_StepPlus"
        )
    ]);
    let mut cpu = Made::new()
        .db("D", "go1 Bool; go2 Bool; a Bool; b Bool; keep Bool; late Bool; no Int")
        .item(json!({"kind": "block", "class": "FB", "name": "Seq", "language": "GRAPH", "body": {"sections": face, "networks": [{"language": "GRAPH"}],
            "sequence": {
                "steps": [step(1, "S_1", true, json!([["N", "\"D\".a"]])),
                    step(2, "S_2", false, json!([["N", "\"D\".b"], ["S", "\"D\".keep"], ["D", "\"D\".late, T#30MS"]]))],
                "transitions": [way(1, "T_1"), way(2, "T_2")],
                "links": [["S1", "T1"], ["T1", "S2"], ["S2", "T2"], ["T2", "S1"]]}}}))
        .instance("I", "Seq")
        .main("\"I\"(S_NO => \"D\".no);")
        .cpu();
    let all = |cpu: &Cpu| ["a", "b", "keep", "late", "no"].map(|n| get(cpu, &format!("\"D\".{n}")));
    scans(&mut cpu, 2);
    assert_eq!(all(&cpu), ["TRUE", "FALSE", "FALSE", "FALSE", "1"]);
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu), ["FALSE", "TRUE", "TRUE", "FALSE", "2"]);
    scans(&mut cpu, 3);
    assert_eq!(all(&cpu), ["FALSE", "TRUE", "TRUE", "TRUE", "2"]);
    set(&mut cpu, "\"D\".go1", "0");
    set(&mut cpu, "\"D\".go2", "1");
    scans(&mut cpu, 1);
    assert_eq!(
        all(&cpu),
        ["TRUE", "FALSE", "TRUE", "FALSE", "1"],
        "a stored bit stays"
    );
}

/// After the help of STEP 7: requests count when they come, events last one scan.
#[test]
fn a_sequence_knows_its_modes_and_events() {
    let coil = |kind: &str, bit: &str| json!([kind, {"parts": [part(9, if kind == "Supervision" { "SvCoil" } else { "IlCoil" }, json!({"in": bit}), json!({}))], "wires": []}]);
    let way = |n: u32| {
        json!({"number": n, "name": format!("T_{n}"), "language": "FBD", "graph": {
            "parts": [part(9, "TrCoil", json!({"in": format!("\"D\".go{n}")}), json!({}))], "wires": []}})
    };
    let face = json!([section("Input", "INIT_SQ Bool; OFF_SQ Bool; ACK_EF Bool; SW_AUTO Bool; SW_TAP Bool; SW_MAN Bool; S_SEL Int; S_ON Bool; S_OFF Bool; T_PUSH Bool"),
        section("Output", "S_NO Int; ERR_FLT Bool; MAN_ON Bool"),
        section("Static", "T_1 G7_TransitionPlus; T_2 G7_TransitionPlus; S_1 G7_StepPlus; S_2 G7_StepPlus; S_3 G7_StepPlus")]);
    let mut cpu = Made::new()
        .db("D", "go1 Bool; go2 Bool; bad Bool; lock Bool := TRUE; v Int; gone Int; left Int; n Bool; late Bool; other Int; no Int")
        .instance("T", "TON_TIME")
        .item(json!({"kind": "block", "class": "FB", "name": "Seq", "language": "GRAPH", "body": {"sections": face, "networks": [{"language": "GRAPH"}],
            "sequence": {
                "steps": [{"number": 1, "name": "S_1", "init": true, "conditions": [coil("Supervision", "\"D\".bad"), coil("Interlock", "\"D\".lock")],
                        "actions": [["V1 N", "\"D\".v := \"D\".v + 1;"], ["V0 N", "\"D\".gone := \"D\".gone + 1;"],
                            ["S0", "\"D\".left := \"D\".left + 1"], ["-(C)- N", "\"D\".n"], ["S0 TD", "\"T\", T#30ms"], ["S0 ON", "S_3"]]},
                    {"number": 2, "name": "S_2", "init": false, "conditions": [], "actions": [["S1 OFF", "S3"]]},
                    {"number": 3, "name": "S_3", "init": false, "conditions": [], "actions": [["N", "\"D\".other := \"D\".other + 1;"]]}],
                "transitions": [way(1), way(2)],
                "links": [["S1", "T1"], ["T1", "S2"], ["S2", "T2"], ["T2", "S1"]]}}}))
        .instance("I", "Seq")
        .main("\"I\"(S_NO => \"D\".no); \"D\".late := \"T\".Q;")
        .cpu();
    let all = |cpu: &Cpu, names: &[&str]| -> Vec<String> {
        names
            .iter()
            .map(|n| get(cpu, &format!("\"D\".{n}")))
            .collect()
    };
    let state = ["no", "v", "gone", "left", "n"];
    scans(&mut cpu, 2);
    assert_eq!(all(&cpu, &state), ["1", "0", "0", "0", "TRUE"]);
    // A supervision that came holds the step until it is acknowledged.
    set(&mut cpu, "\"D\".bad", "1");
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 3);
    assert_eq!(
        all(&cpu, &state),
        ["1", "1", "0", "0", "TRUE"],
        "V1 comes once"
    );
    set(&mut cpu, "\"D\".bad", "0");
    scans(&mut cpu, 3);
    assert_eq!(
        all(&cpu, &state),
        ["1", "1", "1", "0", "TRUE"],
        "V0 once, and it still waits"
    );
    assert_eq!(get(&cpu, "\"I\".ERR_FLT"), "TRUE");
    set(&mut cpu, "\"I\".ACK_EF", "1");
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu, &state), ["2", "1", "1", "1", "FALSE"]);
    // `ON` and `OFF` came together: the other step stays off. The timer goes on alone.
    scans(&mut cpu, 2);
    assert_eq!(
        all(&cpu, &["other", "late", "left"]),
        ["0", "FALSE", "1"],
        "S0 lasts one scan"
    );
    scans(&mut cpu, 3);
    assert_eq!(all(&cpu, &["late"]), ["TRUE"]);
    // The manual mode goes where one says, and nowhere else.
    set(&mut cpu, "\"I\".SW_MAN", "1");
    set(&mut cpu, "\"D\".go2", "1");
    scans(&mut cpu, 2);
    assert_eq!(
        [get(&cpu, "\"I\".S_2.X"), get(&cpu, "\"I\".MAN_ON")],
        ["TRUE", "TRUE"]
    );
    set(&mut cpu, "\"I\".S_SEL", "3");
    set(&mut cpu, "\"I\".S_ON", "1");
    scans(&mut cpu, 2);
    assert_eq!(
        [get(&cpu, "\"I\".S_3.X"), get(&cpu, "\"D\".other")],
        ["TRUE", "2"]
    );
    // A request that stays is not made again.
    set(&mut cpu, "\"I\".INIT_SQ", "1");
    set(&mut cpu, "\"I\".SW_AUTO", "1");
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"D\".no"), "1");
    scans(&mut cpu, 1);
    assert_eq!(
        get(&cpu, "\"D\".no"),
        "2",
        "INIT_SQ is still there, and the sequence went on"
    );
}

#[test]
fn stl_adds_a_long_constant_to_the_whole_accumulator() {
    let sum = |load: &str, plus: &str| {
        let text = format!("L {load}\n+ {plus}\nT \"D\".y");
        let mut cpu = Made::new()
            .db("D", "y DInt")
            .code(
                "OB",
                "Main",
                &[],
                json!([{"language": "STL", "text": text}]),
            )
            .cpu();
        scans(&mut cpu, 1);
        get(&cpu, "\"D\".y")
    };
    assert_eq!(sum("L#65535", "L#1"), "65536");
    assert_eq!(sum("L#0", "L#-1"), "-1");
    assert_eq!(sum("L#1", "L#70000"), "70001");
    // A short constant changes only the right half.
    assert_eq!(sum("L#65535", "1"), "0");
}

#[test]
fn a_very_long_expression_is_refused_and_does_not_end_the_application() {
    let notes = |terms: usize| {
        // The stack of the thread that loads a project.
        let load = move || {
            let sum = vec!["1"; terms].join("+");
            let mirror = Made::new()
                .db("D", "n DInt")
                .main(&format!("\"D\".n := {sum};\n\"D\".n := {sum};"))
                .mirror();
            build(&mirror, &mirror.cpus[0]).notes.len()
        };
        let thread = std::thread::Builder::new().stack_size(2 << 20).spawn(load);
        thread.unwrap().join().unwrap()
    };
    // Counted for each statement, not for the whole block.
    assert_eq!(notes(900), 0);
    assert!(notes(50_000) > 0, "the block is named as not understood");
}
