//! GRAPH after the help of STEP 7 V21: the parameters of the largest set, timers and counters of S5.

use super::*;

/// Three steps in a ring; `S_1` has an interlock and a supervision.
fn ring(actions: Value, statics: &str) -> Cpu {
    ring_in(Made::new(), [3, 1, 2], actions, statics).cpu()
}

/// The same behind other blocks, with the steps in this order in the file.
fn ring_in(made: Made, order: [u32; 3], actions: Value, statics: &str) -> Made {
    let coil = |kind: &str, name: &str, bit: &str| json!([kind, {"parts": [part(9, name, json!({"in": bit}), json!({}))], "wires": []}]);
    let way = |n: u32| {
        json!({"number": n, "name": format!("T_{n}"), "language": "FBD", "graph": {
            "parts": [part(9, "TrCoil", json!({"in": format!("\"D\".go{n}")}), json!({}))], "wires": []}})
    };
    let step = |n: u32, actions: Value, conditions: Value| json!({"number": n, "name": format!("S_{n}"), "init": n == 1, "conditions": conditions, "actions": actions});
    let face = json!([
        section("Input", "OFF_SQ Bool; INIT_SQ Bool; ACK_EF Bool; REG_EF Bool; ACK_S Bool; REG_S Bool; HALT_SQ Bool; HALT_TM Bool; ZERO_OP Bool; EN_IL Bool; EN_SV Bool; EN_ACKREQ Bool; S_PREV Bool; S_NEXT Bool; SW_AUTO Bool; SW_MAN Bool; S_SEL Int; S_ON Bool; S_OFF Bool"),
        section("Output", "S_NO Int; S_MORE Bool; S_ACTIVE Bool; S_TIME Time; S_TIMEOK Time; ERR_FLT Bool; SQ_HALTED Bool; TM_HALTED Bool; OP_ZEROED Bool; IL_ENABLED Bool; SV_ENABLED Bool; ACKREQ_ENABLED Bool"),
        section("Static", "T_1 G7_TransitionPlus; T_2 G7_TransitionPlus; T_3 G7_TransitionPlus; S_1 G7_StepPlus; S_2 G7_StepPlus; S_3 G7_StepPlus")
    ]);
    let conditions = json!([
        coil("Interlock", "IlCoil", "\"D\".free"),
        coil("Supervision", "SvCoil", "\"D\".bad")
    ]);
    // The third step stands first in the file: the order of the numbers counts.
    let steps = order.map(|n| match n {
        1 => step(1, actions.clone(), conditions.clone()),
        n => step(n, json!([]), json!([])),
    });
    made
        .db("D", &format!("go1 Bool; go2 Bool; go3 Bool; free Bool := TRUE; bad Bool; {statics}"))
        .code("FC", "Count", &[], json!([{"language": "SCL", "text": "\"D\".calls := \"D\".calls + 1;"}]))
        .item(json!({"kind": "block", "class": "FB", "name": "Seq", "language": "GRAPH", "body": {"sections": face, "networks": [{"language": "GRAPH"}],
            "sequence": {"steps": steps, "transitions": [way(1), way(2), way(3)],
                "links": [["S1", "T1"], ["T1", "S2"], ["S2", "T2"], ["T2", "S3"], ["S3", "T3"], ["T3", "S1"]]}}}))
        .instance("I", "Seq")
        .main("\"I\"(); \"D\".q := %T5; \"D\".n := \"D\".n;")
}

fn pin(cpu: &Cpu, name: &str) -> String {
    get(cpu, &format!("\"I\".{name}"))
}
/// A request comes, is there for a scan and goes.
fn press(cpu: &mut Cpu, name: &str) {
    set(cpu, &format!("\"I\".{name}"), "1");
    scans(cpu, 1);
    set(cpu, &format!("\"I\".{name}"), "0");
    scans(cpu, 1);
}

const PLAIN: &str = "a Bool; calls Int; q Bool; n Int; late Bool; reg Int";

#[test]
fn a_sequence_and_its_times_can_be_halted() {
    let mut cpu = ring(json!([["D", "\"D\".late, T#50MS"]]), PLAIN);
    scans(&mut cpu, 2);
    press(&mut cpu, "HALT_TM");
    let stood = pin(&cpu, "S_TIME");
    scans(&mut cpu, 20);
    assert_eq!(pin(&cpu, "S_TIME"), stood);
    assert_eq!(get(&cpu, "\"D\".late"), "FALSE", "D waits as well");
    press(&mut cpu, "HALT_TM");
    scans(&mut cpu, 6);
    assert_eq!(get(&cpu, "\"D\".late"), "TRUE");
    press(&mut cpu, "HALT_SQ");
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 3);
    assert_eq!([pin(&cpu, "S_NO"), pin(&cpu, "SQ_HALTED")], ["1", "TRUE"]);
    press(&mut cpu, "HALT_SQ");
    assert_eq!([pin(&cpu, "S_NO"), pin(&cpu, "SQ_HALTED")], ["2", "FALSE"]);
}

#[test]
fn operands_go_to_zero_and_blocks_are_not_called() {
    let mut cpu = ring(json!([["N", "\"D\".a"], ["N", "\"Count\"()"]]), PLAIN);
    scans(&mut cpu, 2);
    assert_eq!(get(&cpu, "\"D\".a"), "TRUE");
    press(&mut cpu, "ZERO_OP");
    let calls = get(&cpu, "\"D\".calls");
    scans(&mut cpu, 3);
    assert_eq!(
        [get(&cpu, "\"D\".a"), get(&cpu, "\"D\".calls")],
        ["FALSE".to_string(), calls]
    );
    press(&mut cpu, "ZERO_OP");
    assert_eq!(
        [get(&cpu, "\"D\".a"), pin(&cpu, "OP_ZEROED")],
        ["TRUE", "FALSE"]
    );
}

#[test]
fn interlock_supervision_and_acknowledgement_can_be_switched() {
    let mut cpu = ring(
        json!([
            ["-(C)- N", "\"D\".a"],
            ["R1 N", "\"D\".reg := \"D\".reg + 1;"]
        ]),
        PLAIN,
    );
    set(&mut cpu, "\"D\".free", "0");
    scans(&mut cpu, 2);
    assert_eq!(get(&cpu, "\"D\".a"), "FALSE");
    press(&mut cpu, "EN_IL");
    assert_eq!(
        [get(&cpu, "\"D\".a"), pin(&cpu, "IL_ENABLED")],
        ["TRUE", "FALSE"]
    );
    press(&mut cpu, "REG_EF");
    press(&mut cpu, "REG_S");
    assert_eq!(get(&cpu, "\"D\".reg"), "2");
    // A disturbance that is over does not wait for anybody any more.
    press(&mut cpu, "EN_ACKREQ");
    set(&mut cpu, "\"D\".bad", "1");
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 2);
    assert_eq!([pin(&cpu, "S_NO"), pin(&cpu, "ERR_FLT")], ["1", "TRUE"]);
    press(&mut cpu, "EN_SV");
    assert_eq!([pin(&cpu, "S_NO"), pin(&cpu, "SV_ENABLED")], ["2", "FALSE"]);
}

#[test]
fn the_display_goes_by_the_numbers() {
    let mut cpu = ring(json!([]), PLAIN);
    scans(&mut cpu, 1);
    press(&mut cpu, "SW_MAN");
    assert_eq!([pin(&cpu, "S_NO"), pin(&cpu, "S_ACTIVE")], ["1", "TRUE"]);
    press(&mut cpu, "S_NEXT");
    assert_eq!(
        [pin(&cpu, "S_NO"), pin(&cpu, "S_ACTIVE")],
        ["2", "FALSE"],
        "shown, but not active"
    );
    press(&mut cpu, "S_NEXT");
    press(&mut cpu, "S_NEXT");
    assert_eq!(pin(&cpu, "S_NO"), "3");
    press(&mut cpu, "S_ON");
    assert_eq!(
        [pin(&cpu, "S_ACTIVE"), pin(&cpu, "S_MORE")],
        ["TRUE", "TRUE"]
    );
    press(&mut cpu, "S_PREV");
    assert_eq!(pin(&cpu, "S_NO"), "2");
    set(&mut cpu, "\"I\".S_SEL", "1");
    scans(&mut cpu, 1);
    assert_eq!(pin(&cpu, "S_NO"), "1");
    // Two are active: the automatic mode turns the pages between them.
    press(&mut cpu, "SW_AUTO");
    press(&mut cpu, "S_NEXT");
    assert_eq!(pin(&cpu, "S_NO"), "3");
    press(&mut cpu, "S_PREV");
    assert_eq!(pin(&cpu, "S_NO"), "1");
}

#[test]
fn timers_and_counters_of_s5_work_in_actions() {
    let q = |cpu: &Cpu| get(cpu, "\"D\".q");
    // The longer pulse goes on without its step.
    let mut cpu = ring(json!([["S1 TL", "%T5, S5T#50MS"]]), PLAIN);
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 3);
    assert_eq!(q(&cpu), "TRUE");
    scans(&mut cpu, 8);
    assert_eq!(q(&cpu), "FALSE");
    // Late, and it stays until it is reset.
    let mut cpu = ring(json!([["S1 TD", "%T5, S5T#50MS"], ["S0 TR", "%T5"]]), PLAIN);
    scans(&mut cpu, 3);
    assert_eq!(q(&cpu), "FALSE");
    scans(&mut cpu, 8);
    assert_eq!(q(&cpu), "TRUE");
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 2);
    assert_eq!(q(&cpu), "FALSE");
    // On with the step, off some time behind it.
    let mut cpu = ring(json!([["TF", "%T5, S5T#50MS"]]), PLAIN);
    scans(&mut cpu, 9);
    assert_eq!(q(&cpu), "TRUE");
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 3);
    assert_eq!(q(&cpu), "TRUE");
    scans(&mut cpu, 8);
    assert_eq!(q(&cpu), "FALSE");
}

#[test]
fn a_counter_is_set_in_bcd() {
    let mut cpu = ring(
        json!([
            ["S1 CS", "%C3, C#100"],
            ["S1 CU", "%C3"],
            [
                "S0 N",
                "S_CU(C_NO := %C3, CU := FALSE, S := FALSE, PV := 0, R := FALSE, CV => \"D\".n);"
            ]
        ]),
        PLAIN,
    );
    set(&mut cpu, "\"D\".go1", "1");
    scans(&mut cpu, 3);
    assert_eq!(get(&cpu, "\"D\".n"), "101");
}

/// A changed program stands in the same step, and an input that is still there is no new edge.
#[test]
fn a_sequence_goes_on_in_a_changed_program() {
    let build = |made: Made| {
        let mirror = made.mirror();
        Arc::new(crate::s7::build::build(&mirror, &mirror.cpus[0]))
    };
    let mut cpu = ring(json!([]), PLAIN);
    scans(&mut cpu, 2);
    set(&mut cpu, "\"D\".go1", "1");
    set(&mut cpu, "\"I\".INIT_SQ", "1");
    scans(&mut cpu, 3);
    assert_eq!(pin(&cpu, "S_NO"), "2");
    let made = Made::new().db("Before", "x Int");
    let changed = build(ring_in(
        made,
        [2, 3, 1],
        json!([]),
        &format!("more Int; {PLAIN}"),
    ));
    let (mut cpu, carried) = cpu.carried(changed);
    assert_eq!(carried.steps, Vec::<String>::new());
    scans(&mut cpu, 3);
    assert_eq!(pin(&cpu, "S_NO"), "2");
    // The numbers of the steps are others now: the active one is gone, so it begins anew.
    set(&mut cpu, "\"I\".S_2.X", "0");
    set(&mut cpu, "\"I\".S_3.X", "1");
    let mut mirror = ring_in(Made::new(), [1, 2, 3], json!([]), PLAIN);
    let text = serde_json::to_string(&mirror.items).unwrap();
    let text = text
        .replace("S_3", "S_9")
        .replace("\"S3\"", "\"S9\"")
        .replace(
            "\"number\":3,\"name\":\"S_9\"",
            "\"number\":9,\"name\":\"S_9\"",
        );
    mirror.items = serde_json::from_str(&text).unwrap();
    let (mut cpu, carried) = cpu.carried(build(mirror));
    assert_eq!(carried.steps, ["\"I\""]);
    set(&mut cpu, "\"D\".go1", "0");
    scans(&mut cpu, 2);
    assert_eq!(pin(&cpu, "S_NO"), "1");
}
