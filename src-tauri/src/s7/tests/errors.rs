//! What stops the CPU and what only gets told.

use super::*;

#[test]
fn an_index_that_is_not_there_stops_the_cpu_and_says_where() {
    let mut cpu = Made::new()
        .db("D", "a Array[1..3] of Int; i Int := 4")
        .main("\n\"D\".a[\"D\".i] := 1;")
        .cpu();
    set(&mut cpu, "%Q0.0", "1");
    assert!(!cpu.scan());
    let e = cpu.events.back().unwrap();
    assert_eq!(
        (
            e.kind.as_str(),
            e.block.as_str(),
            e.network,
            e.line,
            e.stopped
        ),
        ("index", "Main", 1, 2, true)
    );
    assert_eq!(get(&cpu, "%Q0.0"), "FALSE", "the outputs are off");
    assert!(!cpu.scan(), "and it stays like that");
}

#[test]
fn an_organization_block_that_never_runs_is_told() {
    let mirror = Made::new()
        .main("#t := 1;")
        .item(json!({"kind": "block", "class": "OB", "name": "Pull", "number": 83, "body": {"facts": {"SecondaryType": "PullOrPlugOfModules"}}}))
        .mirror();
    let program = build(&mirror, &mirror.cpus[0]);
    let notes: Vec<_> = program
        .notes
        .iter()
        .map(|n| (n.kind.as_str(), n.text.as_str(), n.item))
        .collect();
    assert_eq!(notes, [("event", "OB83 (PullOrPlugOfModules)", 2)]);
}

#[test]
fn an_organization_block_for_errors_keeps_the_cpu_running() {
    let mut cpu = Made::new()
        .db("D", "a Array[1..3] of Int; i Int := 4; after Int")
        .main("\"D\".a[\"D\".i] := 1; \"D\".after += 1;")
        .item(json!({"kind": "block", "class": "OB", "name": "Err", "number": 121, "body": {"facts": {"SecondaryType": "ProgrammingError"}}}))
        .cpu();
    scans(&mut cpu, 2);
    assert_eq!(get(&cpu, "\"D\".after"), "2");
    assert_eq!(
        (cpu.events.len(), cpu.events[0].times, cpu.events[0].stopped),
        (1, 2, false)
    );
}

#[test]
fn a_loop_without_an_end_and_a_block_that_calls_itself_stop_it() {
    let mut cpu = Made::new()
        .db("D", "a Int")
        .main("WHILE TRUE DO \"D\".a := 1; END_WHILE;")
        .cpu();
    let since = std::time::Instant::now();
    assert!(!cpu.scan());
    // Steps are counted and not milliseconds, so that a test gives the same result on every
    // computer. The window must still come back soon.
    println!("stopped after {:?}", since.elapsed());
    assert!(since.elapsed().as_secs() < 30);
    assert_eq!(cpu.events.back().unwrap().kind, "time");
    let mut cpu = Made::new()
        .scl("FC", "Again", &[], "\"Again\"();")
        .main("\"Again\"();")
        .cpu();
    assert!(!cpu.scan());
    assert_eq!(cpu.events.back().unwrap().kind, "depth");
}

/// STEP 7: OB 80 gives a scan its time once more, and only once.
#[test]
fn a_scan_that_takes_too_long_calls_ob_80_and_then_stops() {
    let ob = json!({"kind": "block", "class": "OB", "name": "Late", "number": 80, "body": {
        "facts": {"SecondaryType": "TimeErrorInterrupt"},
        "networks": [{"language": "SCL", "text": "\"D\".late += 1; \"D\".go := FALSE;"}]}});
    let made = |main: &str| {
        Made::new()
            .db("D", "go Bool := TRUE; late Int; after Int")
            .main(main)
            .item(ob.clone())
            .cpu()
    };
    let mut cpu = made("WHILE \"D\".go DO ; END_WHILE; \"D\".after += 1;");
    assert!(cpu.scan() && cpu.scan());
    assert_eq!(
        ["late", "after"].map(|n| get(&cpu, &format!("\"D\".{n}"))),
        ["1", "2"]
    );
    let event = cpu.events.back().unwrap();
    assert_eq!((event.kind.as_str(), event.stopped), ("time", false));
    let mut cpu = made("WHILE TRUE DO ; END_WHILE;");
    assert!(!cpu.scan());
    assert_eq!(get(&cpu, "\"D\".late"), "1");
    assert!(cpu.events.back().unwrap().stopped);
}

#[test]
fn an_instruction_that_is_not_known_is_told_and_the_rest_runs() {
    let mirror: Mirror = serde_json::from_value(json!({"format": 1, "cpus": [{"name": "PLC", "items": [
        {"id": 1, "kind": "block", "class": "GlobalDB", "name": "D", "number": 1, "group": "", "body": {"sections": [section("Static", "a Int")]}},
        {"id": 2, "kind": "block", "class": "OB", "name": "Main", "number": 1, "group": "", "body": {"facts": {"SecondaryType": "ProgramCycle"},
            "networks": [{"language": "SCL", "text": "Unheard(1);\n\"D\".a := 3;"}]}}]}]}))
    .unwrap();
    let program = build(&mirror, &mirror.cpus[0]);
    let notes: Vec<_> = program
        .notes
        .iter()
        .map(|n| (n.kind.as_str(), n.text.as_str(), n.item, n.network))
        .collect();
    assert_eq!(notes, [("instruction", "1: UNHEARD", 2, 1)]);
    let mut cpu = Cpu::new(Arc::new(program), 0, 0);
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"D\".a"), "3");
}

#[test]
fn an_error_runs_its_organization_block_and_interrupts_keep_their_time() {
    let ob = |name: &str, number: u32, kind: &str, text: &str| {
        json!({"kind": "block", "class": "OB", "name": name, "number": number, "body": {"facts": {"SecondaryType": kind},
            "networks": [{"language": "SCL", "text": text}]}})
    };
    let mut cpu = Made::new()
        .db(
            "D",
            "a Array[1..3] of Int; i Int := 4; errors Int; fast Int; seen Bool := TRUE; after Int",
        )
        .main("\"D\".a[\"D\".i] := 1; \"D\".after += 1;")
        .item(ob("Err", 121, "ProgrammingError", "\"D\".errors += 1;"))
        .item(ob("Fast", 35, "CyclicInterrupt", "\"D\".fast += 1;"))
        .item(ob("Begin", 100, "Startup", "\"D\".seen := %I0.0;"))
        .cpu();
    set(&mut cpu, "%I0.0", "1");
    cpu.cycle = 250;
    scans(&mut cpu, 3);
    let all = ["errors", "after", "seen", "fast"].map(|n| get(&cpu, &format!("\"D\".{n}")));
    // At 0, 250 and 500 ms: none, two and three starts of 100 ms each.
    assert_eq!(all, ["3", "3", "FALSE", "5"]);
    assert_eq!(
        get(&cpu, "%I0.0"),
        "TRUE",
        "the inputs are back after the start"
    );
}

#[test]
fn a_missing_operand_is_reported_the_same_way() {
    let nets = json!([
        {"language": "FBD", "graph": {"parts": [
            part(1, "Move", json!({"in": "#io.n"}), json!({"out1": ["\"D\".x"]})),
            part(2, "Eq", json!({"in1": "#io.n", "in2": "0"}), json!({})),
            part(3, "Coil", json!({"operand": "\"D\".q"}), json!({})),
            part(4, "Coil", json!({"operand": "#io.b", "in": "\"D\".on"}), json!({})),
            part(5, "Coil", json!({"operand": "\"D\".y", "in": "#io.b"}), json!({})),
        ], "wires": [[2, "out", 3, "in"]]}},
        {"language": "SCL", "text": "IF FALSE THEN\n #n := 1;\nELSIF \"D\".a[\"D\".i] > 0 THEN\n #n := 2;\nEND_IF;"}
    ]);
    let mut cpu = Made::new()
        .udt("P", "n Int; b Bool")
        .db("D", "x Int := 9; q Bool; on Bool := TRUE; y Bool := TRUE; a Array[1..2] of Int; i Int := 5")
        .code("FC", "Uses", &[("InOut", "io \"P\""), ("Temp", "n Int")], nets)
        .main("\"Uses\"();")
        .item(json!({"kind": "block", "class": "OB", "name": "Err", "number": 121, "body": {"facts": {"SecondaryType": "ProgrammingError"}}}))
        .cpu();
    scans(&mut cpu, 2);
    assert_eq!(
        ["x", "q", "y"].map(|n| get(&cpu, &format!("\"D\".{n}"))),
        ["0", "TRUE", "FALSE"]
    );
    let seen: Vec<_> = cpu
        .events
        .iter()
        .map(|e| (e.kind.as_str(), e.network))
        .collect();
    assert!(
        seen.contains(&("pointer", 1)) && seen.contains(&("index", 2)),
        "{seen:?}"
    );
}

/// A S7-1200 has no OB121: it writes the error down and goes on.
#[test]
fn a_small_cpu_goes_on_after_an_error_of_the_program() {
    let mut mirror = Made::new()
        .db("D", "a Array[1..3] of Int; i Int := 4; after Int")
        .main("\"D\".a[\"D\".i] := 1; \"D\".after += 1;")
        .mirror();
    let mut run = |order: &str| {
        mirror.cpus[0].order = order.into();
        let program = build(&mirror, &mirror.cpus[0]);
        let mut cpu = Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0);
        (cpu.scan(), get(&cpu, "\"D\".after"), cpu.events[0].stopped)
    };
    assert_eq!(run("6ES7 214-1AG40-0XB0/V4.6"), (true, "1".into(), false));
    assert_eq!(run("6ES7 511-1AK02-0AB0/V2.9"), (false, "0".into(), true));
}

/// STEP 7 refuses these without a conversion; here they run, so they are named.
#[test]
fn an_assignment_that_loses_something_is_named() {
    let mirror = Made::new()
        .db("D", "r Real; l LReal; d DInt; i Int; n Int; w Word; x DWord")
        .main(
            "\"D\".i := \"D\".r;\n\"D\".i := \"D\".d;\n\"D\".r := \"D\".l;\n\"D\".d := \"D\".i;\n\"D\".r := \"D\".i;\n\"D\".i := \"D\".n + 1;\n\"D\".i := REAL_TO_INT(\"D\".r);\n\"D\".i := 5;",
        )
        .mirror();
    let program = build(&mirror, &mirror.cpus[0]);
    let notes: Vec<_> = program
        .notes
        .iter()
        .map(|n| (n.kind.as_str(), n.text.as_str()))
        .collect();
    assert_eq!(
        notes,
        [
            ("narrow", "1: Real → Int"),
            ("narrow", "2: DInt → Int"),
            ("narrow", "3: LReal → Real")
        ]
    );
}
