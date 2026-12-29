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
