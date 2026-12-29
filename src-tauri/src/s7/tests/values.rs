//! Numbers, texts, blocks of memory and calls.

use super::*;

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
