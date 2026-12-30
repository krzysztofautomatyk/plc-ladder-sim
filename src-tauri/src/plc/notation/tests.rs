//! Tests of `notation`.

use super::*;
use crate::plc::compiler::{compile, demo_program, LadderProgram};

fn rung(text: &str) -> Rung {
    let tag = |name: &str| (name == "Start").then(|| Address::discrete(7));
    let network = parse(text, "n1", &tag).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    Rung {
        id: "r".into(),
        comment: String::new(),
        elements: network.elements,
        or_branches: network.or_branches,
        enabled: true,
    }
}

fn error(text: &str) -> NotationError {
    parse(text, "n1", &|_| None).expect_err(text)
}

#[test]
fn text_comes_back_as_it_was() {
    for text in [
        "(I0 | Q0) & !I1 -> Q0",
        "P(I2) & CTU(C0, 5, reset=I3, done=M9) -> Q2",
        "I0 & TON(T0, 2000ms) -> Q1, SET(M3), RESET(M4), !Q5",
        "R1 > R2 & (M1 | N(M2) & R5.3) -> MOVE(R1, R3), ADD(R3, R4, R5), Q0",
        "TRUE -> MUL(R1, R2, MR3)",
        "I0 & RTO(T3, 500ms, reset=I1)",
        "I0 & CTD(C1, 3, load=I1) -> Q0",
        "T0 & C1 & TV0 >= R1 & CV1 != IW2 -> M0",
        "I0 & TP(T4, 250ms, done=M1) -> Q0",
        "I0 & CTUD(C2, 5, down=I1, reset=I2, load=I3, done=M1, zero=M2) -> Q0",
        "GT.INT(R1, -5) & LE.REAL(R2, 3.25) -> ADD.REAL(R2, 100, R4), Q0",
        "TRUE -> MOVE.DINT(-100000, R0), CONV.INT.REAL(IW4, R10), DIV.INT(R1, 2, R3)",
        "I0 & P_TRIG() & SR(M1, reset=I1) & RS(Q3, set=M2) & N_TRIG() -> Q0",
        "TRUE -> MIN.REAL(R0, 1.5, R2), SHL(R0, 3, R1), MOD.DINT(R4, 7, R6)",
        "TRUE -> LIMIT.INT(-10, IW4, 10, R0), SEL(I0, R1, 5, R2), MUX.DINT(R9, 1, 2, R4, else=-3)",
        "TRUE -> NORM_X.INT(0, IW4, 27648, R10), SCALE_X.INT(0, R10, 100, R12)",
        "I0 & TOF(T1, 1ms, done=R7.15) -> SUB(R1, R2, R3), DIV(R1, R2, R4)",
    ] {
        assert_eq!(format_rung(&rung(text), &|_| None), text);
    }
}

#[test]
fn spelling_variants_mean_the_same() {
    for (text, plain) in [
        ("start_x&&i1->q0", "start_x"),
        ("I0 & TON(T0, 1.5s) -> Q0", "I0 & TON(T0, 1500ms) -> Q0"),
        ("i0&ton(t0,1500)->q0", "I0 & TON(T0, 1500ms) -> Q0"),
        ("Start & %I1 -> Q0", "I7 & I1 -> Q0"),
        ("-> Q0", "TRUE -> Q0"),
    ] {
        if plain != "start_x" {
            assert_eq!(format_rung(&rung(text), &|_| None), plain, "{text}");
        } else {
            assert!(error(text).message.contains("start_x"));
        }
    }
}

#[test]
fn mistakes_are_named_with_their_place() {
    for (text, column, part) in [
        ("I0 & -> Q0", 6, "expected an address"),
        ("I0 | I1 -> Q0", 4, "in parentheses"),
        ("(I0 | (I1 | I2)) -> Q0", 7, "group inside a group"),
        ("(I0 | I1 -> Q0", 10, "expected `)`"),
        ("I0", 3, "does nothing"),
        ("I0 -> ", 7, "expected an address"),
        ("I0 -> Q0 Q1", 10, "end of the network"),
        ("R1 > 70000 -> Q0", 6, "at most 65535"),
        ("R1 > 5s -> Q0", 6, "number of ms"),
        ("I0 -> MOVE(R1, 5)", 16, "the constant 5"),
        ("I0 & SET(Q0) -> Q1", 6, "after `->`"),
        ("I0 -> TON(T0, 5s)", 7, "before `->`"),
        ("I0 & TON(C0, 5s) -> Q0", 10, "T0 to T255"),
        ("I0 & TON(TV0, 5s) -> Q0", 10, "T0 to T255"),
        ("I0 & TON(T0, 0) -> Q0", 14, "at least 1"),
        ("I0 & CTU(C0, 5s) -> Q0", 14, "a count"),
        ("I0 & CTU(C0, 70000) -> Q0", 14, "65535"),
        ("I0 & CTU(C0, 5, load=I1) -> Q0", 17, "reset= or done="),
        ("I0 & CTD(C0, 5) -> Q0", 15, "load="),
        ("I0 -> MOVE(R1, IW0)", 16, "belongs to the controller"),
        ("I0 -> T0", 7, "belongs to the controller"),
        ("I0 & FOO(I1) -> Q0", 6, "no block `FOO`"),
        ("Q0.3 -> Q1", 1, "neither"),
        ("R1.16 -> Q1", 1, "neither"),
        ("I0 # I1 -> Q0", 4, "unexpected character"),
        ("I0 & TON(T0, 1.2345s) -> Q0", 14, "not a number"),
        ("", 1, "expected an address"),
    ] {
        let e = error(text);
        assert!(e.message.contains(part), "{text}: {e:?}");
        assert_eq!(e.column, column, "{text}: {e:?}");
    }
}

#[test]
fn addresses_go_both_ways() {
    for text in [
        "I0", "Q4095", "M2", "R10", "R1.5", "MR3", "MR3.0", "IW4", "T0", "T255", "TV7", "C1",
        "CV255",
    ] {
        assert_eq!(format_address(&parse_address(text).unwrap()), text);
    }
    for text in [
        "", "I", "X1", "I+1", "I0.1", "R1.", "T256", "T0.1", "R70000", "I0x", "1",
    ] {
        assert_eq!(parse_address(text), None, "{text}");
    }
}

#[test]
fn names_of_tags() {
    for name in ["Start_PB", "_x", "Pompa_główna", "Q_out", "Reset_1"] {
        assert!(is_tag_name(name), "{name}");
    }
    for name in [
        "",
        "Q0",
        "r12",
        "1x",
        "a b",
        "a-b",
        "Set",
        "TON",
        "true",
        "T5",
        "\u{41C}0",
        "a\u{3164}",
    ] {
        assert!(!is_tag_name(name), "{name}");
    }
}

/// Everything that a program does, without the ids of its elements.
fn behaviour(program: LadderProgram) -> String {
    let text = format!("{:?}", compile(program).unwrap().instructions);
    let mut plain = String::new();
    for (i, part) in text.split("_id: \"").enumerate() {
        plain.push_str(if i == 0 {
            part
        } else {
            part.split_once('"').unwrap().1
        });
    }
    plain
}

/// The programs that come with the app survive the way through text.
#[test]
fn whole_programs_come_back_with_the_same_behaviour() {
    let tank = include_str!("../../../../programs/water_tank_dual_pump.json");
    let tank: LadderProgram = serde_json::from_str(tank).unwrap();
    for program in [demo_program(), tank] {
        let mut again = program.clone();
        for (i, rung) in again.rungs.iter_mut().enumerate() {
            let text = format_rung(rung, &|_| None);
            let network = parse(&text, &format!("n{i}"), &|_| None)
                .unwrap_or_else(|e| panic!("{text}: {e:?}"));
            rung.or_branches = network.or_branches;
            rung.elements = network.elements;
        }
        assert_eq!(behaviour(again), behaviour(program));
    }
}

#[test]
fn no_text_makes_it_panic() {
    let parts = [
        "I0", "&", "|", "(", ")", "->", "!", "TON", "T0", ",", "5", "2s", "=", "done", ">", "Q0",
        "%", "é",
    ];
    let mut state = 1u64;
    for _ in 0..20_000 {
        let mut text = String::new();
        for _ in 0..12 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            text.push_str(parts[(state >> 33) as usize % parts.len()]);
            if state >> 60 > 7 {
                text.push(' ');
            }
        }
        let _ = parse(&text, "n", &|_| None);
    }
}

#[test]
fn typed_boxes_say_what_is_wrong() {
    for (text, part) in [
        ("TRUE -> ADD(R0, -1, R1)", "name a type"),
        (
            "TRUE -> ADD.INT(R0, 40000, R1)",
            "INT has no constant 40000",
        ),
        ("TRUE -> ADD.INT(R0, 1.5, R1)", "INT has no constant 1.5"),
        ("TRUE -> ADD.BYTE(R0, 1, R1)", "`BYTE` is no type"),
        ("TRUE -> CONV(R0, R1)", "write both types"),
        ("I0 & TON.INT(T0, 1s) -> Q0", "has no type"),
        ("EQ(R0, 1) -> Q0", "there is no block"),
        ("I0 & CTUD(C0, 5) -> Q0", "needs `down=`"),
        ("TRUE -> ADD.REAL(R0, 1.2.3, R1)", "is not a number"),
    ] {
        assert!(
            error(text).message.contains(part),
            "{text}: {}",
            error(text).message
        );
    }
}
