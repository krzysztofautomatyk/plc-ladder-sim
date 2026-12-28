use super::build::build;
use super::exec::Cpu;
use super::find;
use crate::tia::mirror::Mirror;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

fn member(name: &str, kind: &str) -> Value {
    json!({"name": name, "type": kind})
}

/// `a Int; b Bool` as the members of a section.
fn section(name: &str, text: &str) -> Value {
    let members: Vec<Value> = text
        .split(';')
        .filter_map(|m| m.trim().split_once(' '))
        .map(|(name, kind)| match kind.split_once(":=") {
            Some((kind, start)) => {
                json!({"name": name, "type": kind.trim(), "start": start.trim()})
            }
            None => member(name, kind),
        })
        .collect();
    json!({"name": name, "members": members})
}

struct Made {
    items: Vec<Value>,
    devices: Value,
}

impl Made {
    fn new() -> Self {
        Self {
            items: vec![],
            devices: json!([]),
        }
    }

    fn item(mut self, mut item: Value) -> Self {
        let id = self.items.len() + 1;
        item["id"] = json!(id);
        item["group"] = json!("");
        if item["number"].is_null() {
            item["number"] = json!(id);
        }
        self.items.push(item);
        self
    }

    fn db(self, name: &str, members: &str) -> Self {
        self.item(
            json!({"kind": "block", "class": "GlobalDB", "language": "DB", "name": name,
            "body": {"sections": [section("Static", members)]}}),
        )
    }

    fn instance(self, name: &str, of: &str) -> Self {
        self.item(
            json!({"kind": "block", "class": "InstanceDB", "language": "DB", "name": name,
            "body": {"facts": {"InstanceOfName": of}}}),
        )
    }

    fn udt(self, name: &str, members: &str) -> Self {
        self.item(
            json!({"kind": "type", "name": name, "body": {"sections": [section("None", members)]}}),
        )
    }

    fn code(self, class: &str, name: &str, face: &[(&str, &str)], nets: Value) -> Self {
        let sections: Vec<Value> = face.iter().map(|(n, m)| section(n, m)).collect();
        let facts = if class == "OB" {
            json!({"SecondaryType": "ProgramCycle"})
        } else {
            json!({})
        };
        let number = if class == "OB" { json!(1) } else { Value::Null };
        self.item(json!({"kind": "block", "class": class, "language": "SCL", "name": name, "number": number,
            "body": {"sections": sections, "networks": nets, "facts": facts}}))
    }

    fn scl(self, class: &str, name: &str, face: &[(&str, &str)], text: &str) -> Self {
        self.code(
            class,
            name,
            face,
            json!([{"language": "SCL", "text": text}]),
        )
    }

    fn main(self, text: &str) -> Self {
        self.scl("OB", "Main", &[("Temp", "t Int")], text)
    }

    fn cpu(self) -> Cpu {
        let mirror: Mirror = serde_json::from_value(json!({
            "format": 1, "devices": self.devices, "cpus": [{"name": "PLC", "items": self.items}]
        }))
        .unwrap();
        let program = build(&mirror, &mirror.cpus[0]);
        assert_eq!(program.notes, vec![], "everything is understood");
        Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0)
    }
}

fn get(cpu: &Cpu, name: &str) -> String {
    let at = find::locate(&cpu.program, name).unwrap_or_else(|| panic!("no {name}"));
    find::read(cpu, at).unwrap_or_else(|| panic!("no value of {name}"))
}

fn set(cpu: &mut Cpu, name: &str, text: &str) {
    let at = find::locate(&cpu.program, name).unwrap();
    assert!(find::write(cpu, at, text), "{name} := {text}");
}

fn scans(cpu: &mut Cpu, n: usize) {
    for _ in 0..n {
        assert!(cpu.scan(), "{:?}", cpu.events);
    }
}

/// Runs `main` once and compares variables of `D`.
fn check(members: &str, main: &str, wanted: &[(&str, &str)]) {
    let mut cpu = Made::new().db("D", members).main(main).cpu();
    scans(&mut cpu, 1);
    for (name, value) in wanted {
        assert_eq!(get(&cpu, &format!("\"D\".{name}")), *value, "{name}");
    }
}

/// A box of a graph: name, pins that read, pins that write.
fn part(id: u32, name: &str, reads: Value, writes: Value) -> Value {
    json!({"id": id, "name": name, "reads": reads, "writes": writes})
}

fn fbd(parts: Value, wires: Value) -> Value {
    json!([{"language": "FBD", "graph": {"parts": parts, "wires": wires}}])
}

#[test]
fn whole_numbers_wrap_and_divide_like_a_1500() {
    check(
        "a Int := 32767; b Int := -7; c DInt; d Int; e Int; f Real; z Int; u UInt; s Int := 5",
        r#""D".a := "D".a + 1; "D".c := "D".b * 100000; "D".d := "D".b / 2; "D".e := "D".b MOD 4;
           "D".f := "D".b / 2.0; "D".z := "D".b / ("D".s - 5); "D".u := 65535; "D".u += 2;"#,
        &[
            ("a", "-32768"),
            ("c", "-700000"),
            ("d", "-3"),
            ("e", "-3"),
            ("f", "-3.5"),
            ("z", "0"),
            ("u", "1"),
        ],
    );
}

#[test]
fn operators_bind_as_in_scl() {
    check(
        "a Int; b Bool; c Bool; d Real; e Int; w Word",
        r#""D".a := 2 + 3 * 4 - 10 / 5; "D".b := NOT FALSE AND FALSE OR TRUE; "D".c := 1 + 1 = 2 AND 3 > 2;
           "D".d := 2.0 ** 3.0; "D".e := -(2 + 3) * -2; "D".w := 16#F0F0 AND 16#0FF0 OR 16#0001;"#,
        &[
            ("a", "12"),
            ("b", "TRUE"),
            ("c", "TRUE"),
            ("d", "8.0"),
            ("e", "10"),
            ("w", "16#00F1"),
        ],
    );
}

#[test]
fn numbers_are_rounded_to_even_and_bits_stay_bits() {
    check(
        "a DInt; b DInt; c DInt; d DWord; e Real; f Int; g Word; t Time; h DInt",
        r#""D".a := REAL_TO_DINT(2.5); "D".b := ROUND(3.5); "D".c := TRUNC(-2.9); "D".d := REAL_TO_DWORD(1.0);
           "D".e := DWORD_TO_REAL(16#40490FDB); "D".f := WORD_TO_INT(16#FFFF); "D".g := INT_TO_WORD(-2);
           "D".t := T#1m_30s + T#500ms; "D".h := TIME_TO_DINT("D".t);"#,
        &[
            ("a", "2"),
            ("b", "4"),
            ("c", "-2"),
            ("d", "16#3F800000"),
            ("e", "3.1415927"),
            ("f", "-1"),
            ("g", "16#FFFE"),
            ("t", "T#1m_30s_500ms"),
            ("h", "90500"),
        ],
    );
}

#[test]
fn slices_and_absolute_addresses_meet_the_same_bytes() {
    let mut cpu = Made::new()
        .item(json!({"kind": "block", "class": "GlobalDB", "name": "D", "number": 7,
            "body": {"sections": [section("Static", "w DWord := 16#12345678; b Bool; n Int; x Byte; y Word")]}}))
        .main(
            r#""D".b := "D".w.%X3; "D".x := "D".w.%B1; "D".y := "D".w.%W1; %DB7.DBW6 := 77; "D".w.%X0 := TRUE;
               %MW10 := 16#0102; %M10.7 := TRUE;"#,
        )
        .cpu();
    scans(&mut cpu, 1);
    let all = [
        "\"D\".b", "\"D\".x", "\"D\".y", "\"D\".n", "\"D\".w", "%MB10", "%MB11",
    ]
    .map(|n| get(&cpu, n));
    assert_eq!(
        all,
        [
            "TRUE",
            "16#56",
            "16#1234",
            "77",
            "16#12345679",
            "16#81",
            "16#02"
        ]
    );
}

#[test]
fn loops_branches_and_arrays() {
    check(
        "a Array[1..5] of Int; m Array[0..1, 0..2] of Int; sum Int; k Int; c Int; r Int; w Int",
        r#"FOR "D".k := 1 TO 5 DO IF "D".k = 4 THEN CONTINUE; END_IF; "D".a["D".k] := "D".k * 10; END_FOR;
           FOR "D".k := 5 TO 1 BY -1 DO "D".sum := "D".sum + "D".a["D".k]; IF "D".k = 2 THEN EXIT; END_IF; END_FOR;
           "D".m[1, 2] := 9; "D".c := "D".m[1, 2];
           CASE "D".c OF 1..3: "D".r := 1; 4, 9: "D".r := 2; "D".r += 40; ELSE "D".r := 3; END_CASE;
           REPEAT "D".w += 3; UNTIL "D".w > 10 END_REPEAT; WHILE "D".w > 5 DO "D".w -= 1; END_WHILE;"#,
        &[
            ("sum", "100"),
            ("c", "9"),
            ("r", "42"),
            ("w", "5"),
            ("k", "2"),
            ("a[4]", "0"),
        ],
    );
}

#[test]
fn blocks_hand_values_and_structures_over() {
    let mut cpu = Made::new()
        .udt("Motor", "speed Int; on Bool")
        .db("D", "m Array[1..2] of \"Motor\"; q Int; n Int; back Int")
        .scl(
            "FC",
            "Double",
            &[("Input", "x Int"), ("Return", "Ret_Val Int")],
            "#Double := #x * 2;",
        )
        .scl(
            "FC",
            "Start",
            &[
                ("Input", "by Int"),
                ("InOut", "m \"Motor\"; n Int"),
                ("Output", "was Int"),
                ("Return", "Ret_Val Void"),
            ],
            "#was := #m.speed; #m.speed += #by; #m.on := TRUE; #n += 1;",
        )
        .scl(
            "FB",
            "Keep",
            &[
                ("Input", "x Int"),
                ("Output", "q Int"),
                ("Static", "sum Int := 100"),
            ],
            "#sum := #sum + #x; #q := #sum;",
        )
        .instance("I", "Keep")
        .main(
            r#""Start"(by := "Double"(4), m := "D".m[2], n := "D".n, was => "D".back);
               "I"(x := 5, q => "D".q);"#,
        )
        .cpu();
    scans(&mut cpu, 3);
    let all = [
        "\"D\".m[2].speed",
        "\"D\".m[2].on",
        "\"D\".n",
        "\"D\".back",
        "\"D\".q",
        "\"I\".sum",
    ]
    .map(|n| get(&cpu, n));
    assert_eq!(all, ["24", "TRUE", "3", "16", "115", "115"]);
}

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
fn texts_and_their_instructions() {
    check(
        "a String[10] := 'abc'; b String; n Int; c Char; i DInt; f Int; x String[4]",
        r#""D".b := CONCAT(IN1 := "D".a, IN2 := '-', IN3 := 'XYZ'); "D".n := LEN("D".b); "D".c := "D".b[2];
           "D".i := STRING_TO_DINT('-42'); "D".f := FIND(IN1 := "D".b, IN2 := 'XY');
           "D".a := MID(IN := "D".b, L := 3, P := 3); "D".x := 'too long';"#,
        &[
            ("b", "'abc-XYZ'"),
            ("n", "7"),
            ("c", "'b'"),
            ("i", "-42"),
            ("f", "5"),
            ("a", "'c-X'"),
            ("x", "'too '"),
        ],
    );
}

#[test]
fn moving_blocks_of_memory() {
    check(
        "a Array[0..3] of Int; b Array[0..3] of Int; c Array[0..7] of Byte; p Int; r Int; f Array[0..2] of Word; s Struct",
        r#""D".a[0] := 1; "D".a[1] := 2; "D".a[2] := 3;
           "D".r := MOVE_BLK_VARIANT(SRC := "D".a, COUNT := 2, SRC_INDEX := 1, DEST_INDEX := 0, DEST => "D".b);
           "D".r := Serialize(SRC_VARIABLE := "D".b[1], DEST_ARRAY => "D".c, POS := "D".p);
           FILL_BLK(IN := 16#ABCD, COUNT := 2, OUT => "D".f[1]);"#,
        &[("b[0]", "2"), ("b[1]", "3"), ("p", "2"), ("c[1]", "16#03"), ("r", "0"), ("f[0]", "16#0000"), ("f[2]", "16#ABCD")],
    );
}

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
    assert!(!cpu.scan());
    assert_eq!(cpu.events.back().unwrap().kind, "time");
    let mut cpu = Made::new()
        .scl("FC", "Again", &[], "\"Again\"();")
        .main("\"Again\"();")
        .cpu();
    assert!(!cpu.scan());
    assert_eq!(cpu.events.back().unwrap().kind, "depth");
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
fn what_the_help_of_step_7_says_about_smaller_things() {
    let mut cpu = Made::new()
        .db("D", "in Bool := TRUE; pt Time := T#50ms; q Bool; et Time; a String := '12abc'; n Int; b Bool; s String := 'abc'; c Bool; cv Word; done Bool; r Int; x Array[0..3] of Int; y Array[0..3] of Int")
        .instance("T", "TON_TIME")
        .item(json!({"kind": "tags", "name": "Tags", "body": {"tags": [{"name": "Z1", "type": "Counter", "address": "%C1"}]}}))
        .main(
            r#""T".TON(IN := "D".in, PT := "D".pt, Q => "D".q, ET => "D".et); "D".pt := T#1s;
               "D".n := STRING_TO_INT("D".a); "D".b := INT_TO_BOOL(2); "D".s := DELETE(IN := "D".s, L := 1, P := 0);
               "D".c := S_CU(C_NO := "Z1", CU := %M0.0, S := FALSE, PV := 16#0, R := FALSE, CV => "D".cv);
               "D".r := MOVE_BLK_VARIANT(SRC := "D".x, COUNT := 3, SRC_INDEX := 2, DEST_INDEX := 0, DEST => "D".y);
               IF "D".done THEN RESET_TIMER("T"); END_IF;"#,
        )
        .cpu();
    scans(&mut cpu, 6);
    let all = |cpu: &Cpu, n: &[&str]| -> Vec<String> {
        n.iter().map(|n| get(cpu, &format!("\"D\".{n}"))).collect()
    };
    assert_eq!(
        all(&cpu, &["q", "et", "n", "b", "s", "c", "r"]),
        ["TRUE", "T#50ms", "12", "FALSE", "''", "FALSE", "-31869"],
        "the time that was there when it began"
    );
    for on in ["1", "0", "1"] {
        set(&mut cpu, "%M0.0", on);
        scans(&mut cpu, 1);
    }
    assert_eq!(all(&cpu, &["c", "cv"]), ["TRUE", "16#0002"]);
    set(&mut cpu, "\"D\".done", "1");
    scans(&mut cpu, 1);
    assert_eq!(get(&cpu, "\"T\".ET"), "T#0ms");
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
    // At 0, 250 and 500 ms: one, two and three starts of 100 ms each.
    assert_eq!(all, ["3", "3", "FALSE", "6"]);
    assert_eq!(
        get(&cpu, "%I0.0"),
        "TRUE",
        "the inputs are back after the start"
    );
}

/// What the short way has to do like the long one; `scan` compares the two.
#[test]
fn calls_with_unusual_operands() {
    let mut cpu = Made::new()
        .udt("P", "n Int; b Bool")
        .db(
            "D",
            "on Bool := TRUE; when Date_And_Time; slow S5Time; a Array[0..3] of Int; y Int; p Array[0..3] of \"P\"; r LReal; k Int",
        )
        .scl("FC", "Idx", &[("Input", "n Int"), ("Return", "Ret_Val Int")], "#Idx := #n + 1;")
        .scl("FC", "Two", &[("Output", "a Int; b Int; t Date_And_Time; s S5Time")],
            "#a := 7; #b := 8; #t := DT#2020-02-29-12:00:00; #s := S5T#2s;")
        .scl("FB", "Order", &[("InOut", "s \"P\"; n Int")], "#s.n := 5;")
        .instance("I", "Order")
        .main(
            r#"IF "D".on THEN "Two"(a => "D".a["Idx"(n := 1)], b => "D".y, t => "D".when, s => "D".slow); END_IF;
               "D".k := 3; "I"(s := "D".p["I".n], n := "D".k); "D".r := REAL#0.1;"#,
        )
        .cpu();
    scans(&mut cpu, 2);
    let all = ["a[2]", "y", "when", "slow", "p[0].n", "p[3].n", "r"]
        .map(|n| get(&cpu, &format!("\"D\".{n}")));
    assert_eq!(
        all,
        [
            "7",
            "8",
            "DT#2020-02-29-12:00:00.000",
            "S5T#2s",
            "5",
            "5",
            "0.10000000149011612"
        ]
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

#[test]
fn a_drive_goes_through_its_states() {
    use super::plant::{Plan, Plant};
    let mut cpu = Made::new().db("D", "sto Bool := TRUE").main("").cpu();
    let plan: Plan = serde_json::from_value(json!({"drives": [{"name": "M1", "input": 100, "output": 100, "reference": 1500.0,
        "highest": 1500.0, "up": 1.0, "down": 1.0, "quick": 0.2, "metresPerTurn": 0.04, "released": "\"D\".sto",
        "actuals": ["status", "speed", "", "fault"]}],
        "pulses": [{"to": "%I0.0", "drive": "M1", "every": 0.2}]}))
    .unwrap();
    let mut plant = Plant::new(plan, &cpu.program);
    assert_eq!(plant.problems, vec![]);
    let mut go = |cpu: &mut Cpu, word: &str, scans: usize| {
        set(cpu, "%QW100", word);
        for _ in 0..scans {
            plant.step(cpu);
            cpu.now += cpu.cycle;
        }
        let m = plant.picture(cpu).drives.remove(0);
        (
            format!("{:?}", m.state),
            m.speed.round() as i64,
            m.status & 0b100_1111,
        )
    };
    set(&mut cpu, "%QW102", "16#2000");
    // ON at once after power up does nothing: it has to go away first.
    assert_eq!(
        go(&mut cpu, "16#047F", 3),
        ("Inhibited".into(), 0, 0b100_0000)
    );
    assert_eq!(
        go(&mut cpu, "16#047E", 1),
        ("ReadyToSwitchOn".into(), 0, 0b000_0001)
    );
    assert_eq!(
        go(&mut cpu, "16#047F", 2),
        ("Running".into(), 15, 0b000_0111)
    );
    assert_eq!(
        go(&mut cpu, "16#047F", 49).1,
        750,
        "half a second to half the speed"
    );
    assert_eq!(get(&cpu, "%IW102"), "16#2000");
    // OFF1 brakes along the ramp, and ON is taken again at standstill.
    assert_eq!(
        go(&mut cpu, "16#047E", 25),
        ("Stopping".into(), 375, 0b000_0011)
    );
    assert_eq!(go(&mut cpu, "16#047E", 30).0, "ReadyToSwitchOn");
    go(&mut cpu, "16#047F", 60);
    // OFF3 brakes quickly and inhibits a new start.
    assert_eq!(go(&mut cpu, "16#047B", 12).0, "Inhibited");
    go(&mut cpu, "16#047E", 1);
    assert_eq!(go(&mut cpu, "16#047F", 60).0, "Running");
    // Safe torque off: at once, and it does not start again by itself.
    set(&mut cpu, "\"D\".sto", "0");
    assert_eq!(go(&mut cpu, "16#047F", 1).0, "Inhibited");
    set(&mut cpu, "\"D\".sto", "1");
    assert_eq!(go(&mut cpu, "16#047F", 5).0, "Inhibited");
}

#[test]
fn carriers_queue_at_a_stop_and_move_on() {
    use super::plant::{Plan, Plant};
    let mut cpu = Made::new()
        .db("D", "open Bool; at Bool; valve Bool; left Bool")
        .main("")
        .cpu();
    let plan: Plan = serde_json::from_value(json!({"spacing": 1.0,
        "links": [{"to": "\"D\".valve", "when": "\"D\".open", "onMs": 30, "offMs": 0}],
        "drives": [{"name": "Chain", "input": 0, "output": 0, "metresPerTurn": 0.6, "up": 0.0, "actuals": ["status"]}],
        "tracks": [{"name": "A", "length": 5.0, "drive": "Chain", "stops": [{"at": 4.0, "open": "\"D\".valve"}],
            "sensors": [{"to": "\"D\".at", "from": 3.9, "until": 4.1}], "exits": [{"to": "B", "when": "\"D\".left"}, {"to": "C"}]},
            {"name": "B", "length": 2.0, "drive": "Chain"}, {"name": "C", "length": 2.0, "drive": "Chain"},
            {"name": "Bad", "length": 1.0, "drive": "Nobody"}],
        "carriers": [{"name": "1", "track": "A", "at": 2.0}, {"name": "2", "track": "A", "at": 0.5}]}))
    .unwrap();
    let mut plant = Plant::new(plan, &cpu.program);
    assert_eq!(plant.problems.len(), 1, "a track without its drive is told");
    let mut go = |cpu: &mut Cpu, scans: usize| {
        for _ in 0..scans {
            plant.step(cpu);
            cpu.now += cpu.cycle;
        }
        plant.picture(cpu).carriers
    };
    set(&mut cpu, "%QW2", "16#4000");
    set(&mut cpu, "%QW0", "16#047E");
    go(&mut cpu, 2);
    set(&mut cpu, "%QW0", "16#047F");
    // 15 m/s: both reach the stop, one behind the other.
    assert_eq!(go(&mut cpu, 60), [(0, 4.0), (0, 3.0)]);
    assert_eq!(get(&cpu, "\"D\".at"), "TRUE");
    set(&mut cpu, "\"D\".open", "1");
    let after = go(&mut cpu, 60);
    assert_eq!(
        after,
        [(2, 2.0), (2, 1.0)],
        "through the second way, to the end"
    );
    assert_eq!(get(&cpu, "\"D\".at"), "FALSE");
}

/// The file is written by the editors of the window (`src/features/mirror/edited.test.ts`).
#[test]
fn what_the_editors_make_is_built_and_runs() {
    let blocks: serde_json::Map<String, Value> = serde_json::from_str(include_str!(
        "../../../src/features/mirror/edited.blocks.json"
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
fn names_lead_to_places_and_back() {
    let cpu = Made::new()
        .udt("U", "a Bool; t TON_TIME")
        .db("D", "x Array[1..2, 0..1] of \"U\"; my-name Int")
        .main("")
        .cpu();
    for name in ["\"D\".x[2, 1].t", "\"D\".x[1, 0].t", "\"D\".\"my-name\""] {
        let at = find::locate(&cpu.program, name).unwrap();
        assert_eq!(find::name_of(&cpu.program, at), name);
    }
    assert!(find::locate(&cpu.program, "\"D\".x[3, 0].t").is_none());
    assert!(find::locate(&cpu.program, "\"Nobody\".x").is_none());
}

#[test]
fn typed_values_must_have_room() {
    use super::types::Elem;
    use super::value::show;
    let typed = |text: &str, e| find::typed(text, e).map(|v| show(&v, Some(e)));
    assert_eq!(typed("40000", Elem::Int), None);
    assert_eq!(typed("16#FFFF", Elem::Int).as_deref(), Some("-1"));
    assert_eq!(typed("1,5", Elem::Real).as_deref(), Some("1.5"));
    assert_eq!(typed("5s", Elem::Time).as_deref(), Some("T#5s"));
    assert_eq!(typed("true", Elem::Bool).as_deref(), Some("TRUE"));
    assert_eq!(typed("2", Elem::Bool), None);
}

#[test]
fn the_thread_runs_and_stands_still_when_asked() {
    use super::sim::{Action, Simulator, State};
    let made = Made::new()
        .db("D", "n DInt; hold Bool")
        .main("\"D\".n += 1; \"D\".hold := FALSE;");
    let mirror: Mirror = serde_json::from_value(
        json!({"format": 1, "cpus": [{"name": "PLC", "items": made.items}]}),
    )
    .unwrap();
    let sim = Simulator::new();
    assert_eq!(sim.status().state, State::Empty);
    assert!(sim.control(Action::Run).is_err());
    assert_eq!(sim.load(&mirror, "id", 0).unwrap().state, State::Stop);
    sim.settings(5, 0.0).unwrap();
    sim.force("\"D\".hold", Some("1")).unwrap();
    sim.control(Action::Run).unwrap();
    let begin = Instant::now();
    while sim.status().scans < 20 && begin.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let paused = sim.control(Action::Pause).unwrap();
    assert!(paused.scans >= 20);
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!(sim.status().scans, paused.scans, "nothing moves in a pause");
    assert_eq!(sim.control(Action::Step).unwrap().scans, paused.scans + 1);
    let names = [
        "\"D\".hold".to_string(),
        "\"D\".n".into(),
        "\"D\".nothing".into(),
    ];
    let read = sim.read(&names).unwrap();
    assert_eq!(
        read[0].as_ref().map(|r| (r.value.as_str(), r.forced)),
        Some(("TRUE", true))
    );
    assert_eq!(
        read[1].as_ref().map(|r| r.value.clone()),
        Some((paused.scans + 1).to_string())
    );
    assert!(read[2].is_none());
    // The block on the screen: first asked for, then filled by a scan.
    let main = mirror.cpus[0].items[1].id;
    sim.live(Some(main), 0).unwrap();
    sim.control(Action::Step).unwrap();
    let (live, probes) = (sim.live(Some(main), 0).unwrap(), sim.probes(main).unwrap());
    assert_eq!((live.ways.len(), live.values.len()), (1, probes.len()));
    assert_eq!(live.values.last().unwrap().as_deref(), Some("FALSE"));
    sim.unload();
    assert_eq!(sim.status().state, State::Empty);
}

/// A project of one's own, as the application keeps it, unpacked: `S7_PROJECT=<file.json>`.
#[test]
#[ignore = "needs a project of one's own"]
fn s7_lab() {
    let Ok(path) = std::env::var("S7_PROJECT") else {
        return;
    };
    let text = std::fs::read_to_string(path).unwrap();
    let mirror: Mirror = serde_json::from_str(&text).unwrap();
    let begin = Instant::now();
    let program = build(&mirror, &mirror.cpus[0]);
    println!("built in {:?}", begin.elapsed());
    let mut kinds = std::collections::BTreeMap::new();
    for n in &program.notes {
        *kinds.entry((n.kind.clone(), n.text.clone())).or_insert(0) += 1;
    }
    println!("{} notes, {} different", program.notes.len(), kinds.len());
    for ((kind, text), n) in &kinds {
        println!("  {n:4} {kind:12} {text}");
    }
    let mut cpu = Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0);
    // Both ways of running, while inputs and members of data blocks change at random.
    let mut dice = 0x2545_F491_4F6C_DD1Du64;
    let mut roll = |n: usize| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        dice as usize % n
    };
    let begin = Instant::now();
    let mut compared = 0;
    while begin.elapsed().as_secs() < 25 && cpu.scan() {
        compared += 1;
        for _ in 0..200 {
            let bit = roll(4000 * 8);
            let input = cpu.mem.get_mut(0).unwrap();
            input[bit / 8] ^= 1 << (bit % 8);
        }
        for _ in 0..roll(40) {
            let area = 4 + roll(cpu.mem.len() - 4);
            let block = cpu.mem.get_mut(area).unwrap();
            if !block.is_empty() {
                let bit = roll(block.len() * 8);
                block[bit / 8] ^= 1 << (bit % 8);
            }
        }
    }
    println!("{compared} scans compared, {} events", cpu.events.len());
    cpu.twice = false;
    cpu.fresh(false);
    let begin = Instant::now();
    let mut scans = 0;
    while scans < 200 && cpu.scan() {
        scans += 1;
    }
    println!("{scans} scans in {:?}", begin.elapsed());
    for e in &cpu.events {
        println!("  {e:?}");
    }
    // Blocks in a text language: how often each is called, and how many of its values are there.
    let prog = Arc::clone(&cpu.program);
    for item in mirror.cpus[0]
        .items
        .iter()
        .filter(|i| ["SCL", "STL"].contains(&i.language.as_str()))
    {
        let Some(code) = prog.codes.iter().position(|c| c.item == item.id) else {
            continue;
        };
        cpu.watch = super::exec::Watch {
            code: Some(code as u32),
            ..Default::default()
        };
        cpu.scan();
        let some = |s: &super::exec::Seen| {
            s.shown
                .iter()
                .filter(|v| **v != super::value::V::None)
                .count()
        };
        let most = cpu.watch.ways.values().map(some).max();
        println!(
            "TEXT {} calls {} values {most:?}",
            item.name,
            cpu.watch.ways.len()
        );
    }
}

/// The plant of the same project: `S7_PLANT=<plan.json>`, `S7_WATCH=<names, one in a line>`
/// and `S7_SECONDS` of simulated time.
#[test]
#[ignore = "needs a project of one's own"]
fn s7_lab_plant() {
    use super::plant::{Plan, Plant};
    let (Ok(path), Ok(plan)) = (std::env::var("S7_PROJECT"), std::env::var("S7_PLANT")) else {
        return;
    };
    let mirror: Mirror = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let plan: Plan = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
    let program = build(&mirror, &mirror.cpus[0]);
    for m in &program.modules {
        println!("MODULE {m:?}");
    }
    let mut cpu = Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0);
    cpu.twice = false;
    cpu.cycle = 20;
    let mut plant = Plant::new(plan, &cpu.program);
    for p in &plant.problems {
        println!("PROBLEM {p:?}");
    }
    plant.begin(&mut cpu);
    plant.launch(&cpu);
    let names = std::env::var("S7_WATCH")
        .map(|p| std::fs::read_to_string(p).unwrap_or_default())
        .unwrap_or_default();
    let names: Vec<&str> = names.lines().filter(|l| !l.trim().is_empty()).collect();
    let seconds: i64 = std::env::var("S7_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let mut before: Vec<Option<String>> = vec![None; names.len()];
    let begin = Instant::now();
    while cpu.now < seconds * 1000 && cpu.scan() {
        plant.step(&mut cpu);
        for (name, old) in names.iter().zip(&mut before) {
            let now = find::locate(&cpu.program, name).and_then(|at| find::read(&cpu, at));
            if now != *old {
                println!(
                    "{:9.2} {name} = {}",
                    cpu.now as f64 / 1000.0,
                    now.clone().unwrap_or("?".into())
                );
                *old = now;
            }
        }
        if cpu.now % 10_000 < 20 {
            let p = plant.picture(&cpu);
            let drives: Vec<String> = p
                .drives
                .iter()
                .map(|d| format!("{:?}:{:.0}", d.state, d.speed))
                .collect();
            println!(
                "{:9.2} DRIVES {}",
                cpu.now as f64 / 1000.0,
                drives.join(" ")
            );
            let at: Vec<String> = p
                .carriers
                .iter()
                .map(|(t, at)| format!("{}@{at:.1}", plant.plan.tracks[*t].name))
                .collect();
            println!("{:9.2} CARRIERS {}", cpu.now as f64 / 1000.0, at.join(" "));
        }
    }
    println!(
        "{} scans in {:?}; {:?}",
        cpu.scans,
        begin.elapsed(),
        cpu.events
    );
}
