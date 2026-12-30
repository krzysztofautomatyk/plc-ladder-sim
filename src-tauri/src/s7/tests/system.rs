//! Timers, counters, clock, restart and safety.

use super::*;

#[test]
fn timers_run_on_the_clock_of_the_cpu() {
    let mut cpu = Made::new()
        .db("D", "in Bool; on Bool; off Bool; pulse Bool; et Time")
        .instance("T1", "TON_TIME")
        .instance("T2", "TOF_TIME")
        .instance("T3", "TP_TIME")
        .main(
            r#""T1".TON(IN := "D".in, PT := T#100ms, Q => "D".on, ET => "D".et);
               "T2".TOF(IN := "D".in, PT := T#50ms, Q => "D".off); "T3".TP(IN := "D".in, PT := T#30ms, Q => "D".pulse);"#,
        )
        .cpu();
    set(&mut cpu, "\"D\".in", "1");
    let all = |cpu: &Cpu| ["on", "off", "pulse", "et"].map(|n| get(cpu, &format!("\"D\".{n}")));
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu), ["FALSE", "TRUE", "TRUE", "T#0ms"]);
    scans(&mut cpu, 9);
    assert_eq!(all(&cpu), ["FALSE", "TRUE", "FALSE", "T#90ms"]);
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu), ["TRUE", "TRUE", "FALSE", "T#100ms"]);
    set(&mut cpu, "\"D\".in", "0");
    scans(&mut cpu, 5);
    assert_eq!(all(&cpu), ["FALSE", "TRUE", "FALSE", "T#0ms"]);
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu), ["FALSE", "FALSE", "FALSE", "T#0ms"]);
}

#[test]
fn counters_and_edges_see_only_the_change() {
    let mut cpu = Made::new()
        .db("D", "in Bool; r Bool; q Bool; n Int; edges Int; e Bool")
        .instance("C", "CTU_INT")
        .instance("E", "R_TRIG")
        .main(
            r#""C".CTU(CU := "D".in, R := "D".r, PV := 2, Q => "D".q, CV => "D".n);
               "E"(CLK := "D".in, Q => "D".e); IF "D".e THEN "D".edges += 1; END_IF;"#,
        )
        .cpu();
    for on in ["1", "1", "0", "1", "0", "1"] {
        set(&mut cpu, "\"D\".in", on);
        scans(&mut cpu, 1);
    }
    assert_eq!(
        ["n", "q", "edges"].map(|n| get(&cpu, &format!("\"D\".{n}"))),
        ["3", "TRUE", "3"]
    );
    set(&mut cpu, "\"D\".r", "1");
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"D\".n"), "0");
}

#[test]
fn the_cpu_writes_its_clock_byte_and_its_first_scan() {
    let mut made = Made::new().db("D", "first Int; now DTL; day Date").main(
        "IF %M1.0 THEN \"D\".first += 1; END_IF; \"D\".first := \"D\".first; IF RD_SYS_T(\"D\".now) = 0 THEN \"D\".day := DTL_TO_DATE(\"D\".now); END_IF;",
    );
    made.devices = json!([{"name": "Station", "items": [{"name": "PLC", "params": {"ClockMemoryByte": "True", "ClockMemoryByteAddress": "0",
        "SystemMemoryByte": "True", "SystemMemoryByteAddress": "1"}}]}]);
    let mut cpu = made.cpu();
    scans(&mut cpu, 1);
    assert_eq!(
        ["%M0.5", "%M1.0", "%M1.2", "%M1.3"].map(|n| get(&cpu, n)),
        ["TRUE", "TRUE", "TRUE", "FALSE"]
    );
    scans(&mut cpu, 55);
    assert_eq!(
        ["%M0.5", "%M1.0", "\"D\".first"].map(|n| get(&cpu, n)),
        ["FALSE", "FALSE", "1"]
    );
    assert_eq!(get(&cpu, "\"D\".now"), "DTL#2023-11-14-22:13:20");
    assert_eq!(get(&cpu, "\"D\".day"), "D#2023-11-14");
}

#[test]
fn an_emergency_stop_waits_for_its_acknowledgement() {
    let mut cpu = Made::new()
        .db("D", "stop Bool; ack Bool; q Bool; late Bool; req Bool")
        .instance("E", "ESTOP1")
        .main(r#""E"(E_STOP := "D".stop, ACK := "D".ack, TIME_DEL := T#20ms, Q => "D".q, Q_DELAY => "D".late, ACK_REQ => "D".req);"#)
        .cpu();
    let all = |cpu: &Cpu| ["q", "late", "req"].map(|n| get(cpu, &format!("\"D\".{n}")));
    set(&mut cpu, "\"D\".stop", "1");
    scans(&mut cpu, 2);
    assert_eq!(all(&cpu), ["FALSE", "FALSE", "TRUE"]);
    set(&mut cpu, "\"D\".ack", "1");
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu), ["TRUE", "TRUE", "FALSE"]);
    set(&mut cpu, "\"D\".stop", "0");
    scans(&mut cpu, 1);
    assert_eq!(
        all(&cpu),
        ["FALSE", "TRUE", "FALSE"],
        "the delayed output is still on"
    );
    scans(&mut cpu, 2);
    assert_eq!(all(&cpu), ["FALSE", "FALSE", "FALSE"]);
}

/// The bits of DIAG as the help of STEP 7 Safety lists them.
#[test]
fn the_blocks_for_safety_say_why_they_do_not_release() {
    let mut cpu = Made::new()
        .db("D", "a Bool; b Bool; ack Bool; bad Bool; en Bool := TRUE; t Time := T#20ms; e Byte; f Byte; s Byte; v Byte; h Byte")
        .instance("E", "ESTOP1")
        .instance("F", "FDBACK")
        .instance("S", "SFDOOR")
        .instance("V", "EV1oo2DI")
        .instance("H", "TWO_H_EN")
        .main(
            r#""E"(E_STOP := "D".a, ACK := "D".ack, TIME_DEL := "D".t, DIAG => "D".e);
               "F"(ON := "D".a, FEEDBACK := TRUE, QBAD_FIO := "D".bad, ACK := "D".ack, FDB_TIME := T#20ms, DIAG => "D".f);
               "S"(IN1 := "D".a, IN2 := "D".b, QBAD_IN1 := "D".bad, ACK := "D".ack, DIAG => "D".s);
               "V"(IN1 := "D".a, IN2 := "D".b, DISCTIME := T#20ms, ACK := "D".ack, DIAG => "D".v);
               "H"(IN1 := "D".a, IN2 := "D".b, ENABLE := "D".en, DISCTIME := T#20ms, DIAG => "D".h);"#,
        )
        .cpu();
    let mut now = |changes: &[(&str, &str)], n: usize| {
        for (name, value) in changes {
            set(&mut cpu, &format!("\"D\".{name}"), value);
        }
        scans(&mut cpu, n);
        ["e", "f", "s", "v", "h"].map(|n| get(&cpu, &format!("\"D\".{n}"))[3..].to_string())
    };
    // The door is open, and nothing else is wanted.
    assert_eq!(now(&[], 1), ["00", "00", "04", "00", "00"]);
    // One input alone: it waits for the acknowledgement, the feedback does not follow, and
    // IN1 has moved last.
    assert_eq!(now(&[("a", "1")], 5), ["40", "41", "04", "03", "02"]);
    assert_eq!(now(&[("b", "1")], 1), ["40", "41", "40", "43", "02"]);
    assert_eq!(now(&[("ack", "1")], 1), ["80", "80", "80", "80", "02"]);
    // One hand lets go and the other does not.
    now(&[("a", "0"), ("b", "0"), ("ack", "0")], 1);
    assert_eq!(now(&[("a", "1"), ("b", "1")], 1)[4], "80");
    assert_eq!(now(&[("b", "0")], 1)[4], "10");
    assert_eq!(now(&[("en", "0")], 1)[4], "20");
    // The door has been released and then not opened all the way.
    now(&[("b", "1")], 1);
    assert_eq!(now(&[("ack", "1")], 1)[2], "80");
    now(&[("b", "0")], 1);
    assert_eq!(now(&[("b", "1")], 1)[2], "02");
    assert_eq!(
        now(&[("bad", "1"), ("t", "-10ms")], 1)[..3],
        ["81", "43", "0A"].map(String::from)
    );
}

#[test]
fn a_saved_state_and_a_restart() {
    let mut cpu = Made::new()
        .item(json!({"kind": "block", "class": "GlobalDB", "name": "D", "body": {"sections": [{"name": "Static", "members": [
            {"name": "kept", "type": "Int", "retain": true}, {"name": "lost", "type": "Int", "start": "5"}]}]}}))
        .main("\"D\".kept += 1; \"D\".lost += 1;")
        .cpu();
    let all = |cpu: &Cpu| ["kept", "lost"].map(|n| get(cpu, &format!("\"D\".{n}")));
    scans(&mut cpu, 2);
    let saved = cpu.save();
    scans(&mut cpu, 3);
    assert_eq!(all(&cpu), ["5", "10"]);
    cpu.restore(&saved);
    assert_eq!((all(&cpu), cpu.scans), (["2".into(), "7".into()], 2));
    cpu.fresh(true);
    assert_eq!(all(&cpu), ["2", "5"]);
    cpu.fresh(false);
    assert_eq!(all(&cpu), ["0", "5"]);
}

/// STEP 7: `Q` and `ET` follow the clock when they are read, and not only at the call.
#[test]
fn a_timer_that_is_looked_at_goes_on_without_its_call() {
    let mut cpu = Made::new()
        .db("D", "run Bool := TRUE; in Bool; on Bool; et Time; pulse Bool; off Bool; before Bool")
        .instance("T1", "IEC_TIMER")
        .instance("T2", "IEC_TIMER")
        .instance("T3", "IEC_TIMER")
        .main(
            r#""D".before := "T1".Q;
               IF "D".run THEN "T1".TON(IN := "D".in, PT := T#50ms); "T2".TP(IN := "D".in, PT := T#50ms);
               "T3".TOF(IN := NOT "D".in, PT := T#50ms); END_IF;
               "D".on := "T1".Q; "D".et := "T1".ET; "D".pulse := "T2".Q; "D".off := "T3".Q;"#,
        )
        .cpu();
    let all =
        |cpu: &Cpu| ["before", "on", "et", "pulse", "off"].map(|n| get(cpu, &format!("\"D\".{n}")));
    scans(&mut cpu, 1);
    set(&mut cpu, "\"D\".in", "1");
    scans(&mut cpu, 1);
    assert_eq!(all(&cpu), ["FALSE", "FALSE", "T#0ms", "TRUE", "TRUE"]);
    set(&mut cpu, "\"D\".run", "0");
    scans(&mut cpu, 3);
    assert_eq!(all(&cpu), ["FALSE", "FALSE", "T#30ms", "TRUE", "TRUE"]);
    scans(&mut cpu, 2);
    assert_eq!(all(&cpu), ["TRUE", "TRUE", "T#50ms", "FALSE", "FALSE"]);
}

#[test]
fn a_cyclic_block_runs_first_after_its_period() {
    let ob = |name: &str, number: u32, facts: serde_json::Value, code: &str| {
        json!({"kind": "block", "class": "OB", "name": name, "number": number,
               "body": {"facts": facts, "networks": [{"language": "SCL", "text": code}]}})
    };
    let mut cpu = Made::new()
        .db("D", "a Int; b Int")
        .main("\"D\".a := \"D\".a;")
        .item(ob("C", 30, json!({"SecondaryType": "CyclicInterrupt", "CyclicTime": "50000"}), "\"D\".a += 1;"))
        .item(ob("P", 31, json!({"SecondaryType": "CyclicInterrupt", "CyclicTime": "50000", "PhaseOffset": "20000"}), "\"D\".b += 1;"))
        .cpu();
    let both = |cpu: &Cpu| ["a", "b"].map(|n| get(cpu, &format!("\"D\".{n}")));
    // The first scan is at 0 ms, a scan takes 10 ms.
    scans(&mut cpu, 5);
    assert_eq!(both(&cpu), ["0", "0"]);
    scans(&mut cpu, 1);
    assert_eq!(both(&cpu), ["1", "0"]);
    scans(&mut cpu, 2);
    assert_eq!(both(&cpu), ["1", "1"]);
}

/// STEP 7 takes `PT` over at an edge of `IN`; a pulse keeps the length that it began with.
#[test]
fn a_new_time_waits_for_the_next_start() {
    let mut cpu = Made::new()
        .db("D", "in Bool; pt Time := T#50ms; pulse Bool; on Bool")
        .instance("T1", "TP_TIME")
        .instance("T2", "TON_TIME")
        .main(
            r#""T1".TP(IN := "D".in, PT := "D".pt, Q => "D".pulse);
               "T2".TON(IN := "D".in, PT := "D".pt, Q => "D".on);"#,
        )
        .cpu();
    scans(&mut cpu, 1);
    set(&mut cpu, "\"D\".in", "1");
    scans(&mut cpu, 2);
    set(&mut cpu, "\"D\".pt", "T#1s");
    // The input goes off in the middle of the pulse.
    set(&mut cpu, "\"D\".in", "0");
    scans(&mut cpu, 3);
    assert_eq!(get(&cpu, "\"D\".pulse"), "TRUE");
    assert_eq!(get(&cpu, "\"T1\".PT"), "T#50ms");
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"D\".pulse"), "FALSE");
    // The next start has the new time, in both.
    set(&mut cpu, "\"D\".in", "1");
    scans(&mut cpu, 8);
    assert_eq!(get(&cpu, "\"D\".pulse"), "TRUE");
    assert_eq!(get(&cpu, "\"D\".on"), "FALSE");
    assert_eq!(get(&cpu, "\"T1\".PT"), "T#1s");
}
