//! Words, bits and constants as operands.

use super::*;

#[test]
fn holding_bit_addressing_roundtrips() {
    let addr = Address {
        area: MemArea::Holding,
        index: 1,
        bit: Some(3),
        high: None,
    };
    let c = compile(single_rung(vec![
        LadderElement::ContactNo {
            id: "c".into(),
            address: addr,
        },
        LadderElement::Coil {
            id: "q".into(),
            address: Address::coil(0),
        },
    ]))
    .unwrap();
    assert!(c.instructions.iter().any(|i| matches!(
        i,
        Instruction::LoadNo {
            area: MemArea::Holding,
            index: 1,
            bit: Some(3)
        }
    )));

    // Bit survives a bytecode round-trip.
    let c2 = import_bytecode(&export_bytecode(&c).unwrap()).unwrap();
    assert_eq!(c.instructions, c2.instructions);
}

#[test]
fn word_operand_with_bit_is_rejected() {
    let plain = || word(MemArea::Holding, 0);
    let math = |a, b, dest| LadderElement::Math {
        id: "math".into(),
        op: MathOp::Add,
        a,
        b,
        dest,
        data_type: NumType::Word,
    };
    let mv = |source, dest| LadderElement::Move {
        id: "mv".into(),
        source,
        dest,
        data_type: NumType::Word,
    };
    let cmp = |a, b| LadderElement::Compare {
        id: "cmp".into(),
        op: CmpOp::Eq,
        a,
        b,
        data_type: NumType::Word,
    };
    // Where a case has more than one bit address, the first operand is named.
    let cases = [
        (
            math(
                bit_of(MemArea::MemoryWord, 1, 3),
                bit_of(MemArea::Holding, 5, 0),
                bit_of(MemArea::Holding, 6, 0),
            ),
            "bit address MR1.3 used as word: network 0, element math (MATH a)",
        ),
        (
            math(
                plain(),
                bit_of(MemArea::InputReg, 4, 2),
                bit_of(MemArea::Holding, 6, 0),
            ),
            "bit address IW4.2 used as word: network 0, element math (MATH b)",
        ),
        (
            math(plain(), plain(), bit_of(MemArea::Coil, 0, 1)),
            "bit address Q0.1 used as word: network 0, element math (MATH dest)",
        ),
        (
            mv(
                bit_of(MemArea::Discrete, 2, 0),
                bit_of(MemArea::Holding, 1, 3),
            ),
            "bit address I2.0 used as word: network 0, element mv (MOVE source)",
        ),
        (
            mv(plain(), bit_of(MemArea::Holding, 1, 3)),
            "bit address R1.3 used as word: network 0, element mv (MOVE dest)",
        ),
        (
            cmp(
                bit_of(MemArea::MemoryBit, 3, 15),
                bit_of(MemArea::Holding, 1, 3),
            ),
            "bit address M3.15 used as word: network 0, element cmp (CMP a)",
        ),
        // A register of the timer bank keeps the R form when it has a bit.
        (
            cmp(plain(), bit_of(MemArea::Holding, 2048, 0)),
            "bit address R2048.0 used as word: network 0, element cmp (CMP b)",
        ),
    ];

    for (element, expected) in cases {
        assert_eq!(compile_error(single_rung(vec![element])), expected);
    }
}

#[test]
fn word_operand_with_bit_in_branches_is_rejected() {
    let bad = || move_to("mv", bit_of(MemArea::Holding, 1, 3));
    let contact = |id: &str| LadderElement::ContactNo {
        id: id.into(),
        address: Address::discrete(0),
    };
    let group = |id: &str, branches| LadderElement::ParallelGroup {
        id: id.into(),
        branches,
    };
    let expected = "bit address R1.3 used as word: network 1, element mv (MOVE dest)";

    let mut in_or_branch = network("r1", vec![contact("c")]);
    in_or_branch.or_branches = vec![vec![contact("a")], vec![bad()]];
    let in_nested_group = network(
        "r1",
        vec![group(
            "outer",
            vec![
                vec![contact("a")],
                vec![group("inner", vec![vec![contact("b")], vec![bad()]])],
            ],
        )],
    );

    for second in [in_or_branch, in_nested_group] {
        let program = networks(vec![network("r0", vec![contact("first")]), second]);
        assert_eq!(compile_error(program), expected);
    }
}

#[test]
fn word_operand_error_counts_disabled_networks() {
    let mut off = network("r0", vec![move_to("off", bit_of(MemArea::Holding, 1, 3))]);
    off.enabled = false;
    let program = networks(vec![
        off,
        network("r1", vec![move_to("mv", bit_of(MemArea::Holding, 1, 3))]),
    ]);

    assert_eq!(
        compile_error(program),
        "bit address R1.3 used as word: network 1, element mv (MOVE dest)"
    );
}

#[test]
fn bit_addresses_outside_word_operands_still_compile() {
    let r1_3 = || bit_of(MemArea::Holding, 1, 3);
    let c = compile(single_rung(vec![
        LadderElement::ContactNo {
            id: "c".into(),
            address: r1_3(),
        },
        LadderElement::Rto {
            id: "rto".into(),
            preset_ms: 100,
            timer_index: 1,
            done_address: Some(r1_3()),
            reset_address: Some(r1_3()),
        },
        LadderElement::Ctu {
            id: "ctu".into(),
            preset: 1,
            counter_index: 1,
            done_address: Some(r1_3()),
            reset_address: Some(r1_3()),
        },
        LadderElement::Ctd {
            id: "ctd".into(),
            preset: 1,
            counter_index: 2,
            done_address: Some(r1_3()),
            load_address: Some(r1_3()),
        },
        LadderElement::Coil {
            id: "q".into(),
            address: r1_3(),
        },
    ]))
    .unwrap();

    assert!(c.instructions.iter().any(|i| matches!(
        i,
        Instruction::Rto {
            done: Some((MemArea::Holding, 1, Some(3))),
            reset: Some((MemArea::Holding, 1, Some(3))),
            ..
        }
    )));
    assert!(c.instructions.iter().any(|i| matches!(
        i,
        Instruction::StoreCoil {
            area: MemArea::Holding,
            index: 1,
            bit: Some(3)
        }
    )));
}

#[test]
fn a_32_bit_number_needs_two_registers() {
    let program = |text: &str| {
        let network = crate::plc::notation::parse(text, "n", &|_| None).unwrap();
        let mut program = demo_program();
        program.rungs.truncate(1);
        program.rungs[0].or_branches = network.or_branches;
        program.rungs[0].elements = network.elements;
        program
    };
    for text in [
        "TRUE -> MOVE.REAL(1, Q0)",
        "TRUE -> ADD.DINT(M0, 1, R0)",
        "GT.DINT(TV0, 5) -> Q0",
        "TRUE -> CONV.INT.REAL(R0, R2047)",
    ] {
        let error = compile(program(text)).unwrap_err();
        assert!(
            matches!(error, CompileError::NotTwoWords { .. }),
            "{text}: {error}"
        );
    }
    assert!(compile(program("GT.INT(TV0, 5) -> Q0")).is_ok());
}

/// The hash names a program in the audit log, so an old program must keep its own.
#[test]
fn a_program_without_types_keeps_its_file_and_its_instructions() {
    let text = serde_json::to_string(&demo_program()).unwrap();
    assert!(!text.contains("data_type") && !text.contains("high"));
    let compiled = compile(demo_program()).unwrap();
    assert!(!compiled.instructions.iter().any(|i| matches!(
        i,
        Instruction::MathTyped { .. }
            | Instruction::CompareTyped { .. }
            | Instruction::Convert { .. }
    )));
}

/// The window codes constants on its own: `numberTypes.test.ts` has the same table.
#[test]
fn constants_have_the_bits_that_the_window_gives_them() {
    let bits = |t: NumType, text| t.parse_constant(text).map(|a| (a.high, a.index));
    assert_eq!(bits(NumType::Real, "3.5"), Some((Some(0x4060), 0)));
    assert_eq!(bits(NumType::Int, "-100"), Some((None, 65436)));
    assert_eq!(bits(NumType::DInt, "-2"), Some((Some(0xFFFF), 0xFFFE)));
}

#[test]
fn inputs_and_the_registers_of_blocks_cannot_be_written() {
    let mv = |dest| LadderElement::Move {
        id: "x".into(),
        source: word(MemArea::Holding, 0),
        dest,
        data_type: NumType::Word,
    };
    let coil = |address| LadderElement::Coil {
        id: "x".into(),
        address,
    };
    let ton = LadderElement::Ton {
        id: "x".into(),
        preset_ms: 10,
        timer_index: 0,
        done_address: Some(Address::discrete(3)),
    };
    let bit = |area, index, bit| Address {
        bit: Some(bit),
        ..word(area, index)
    };
    for (element, address, reason) in [
        (coil(Address::discrete(3)), "I3", "it is an input"),
        (
            coil(bit(MemArea::InputReg, 9, 1)),
            "IW9.1",
            "it is an input",
        ),
        (ton, "I3", "it is an input"),
        (mv(word(MemArea::InputReg, 9)), "IW9", "it is an input"),
        (
            mv(word(MemArea::Holding, 2048)),
            "TV0",
            "it belongs to the timers and counters",
        ),
        (
            coil(bit(MemArea::Holding, 3583, 0)),
            "R3583.0",
            "it belongs to the timers and counters",
        ),
    ] {
        assert_eq!(
            compile_error(single_rung(vec![element])),
            format!("{address} cannot be written: network 0, element x; {reason}")
        );
    }
    for index in [2047, 3584] {
        compile(single_rung(vec![mv(word(MemArea::Holding, index))])).unwrap();
    }
}

#[test]
fn a_coil_stands_on_the_rail_and_not_in_a_branch() {
    let coil = || LadderElement::CoilSet {
        id: "s".into(),
        address: Address::coil(0),
    };
    let contact = |id: &str| LadderElement::ContactNo {
        id: id.into(),
        address: Address::discrete(0),
    };
    let group = |branches| LadderElement::ParallelGroup {
        id: "g".into(),
        branches,
    };
    let said = "a coil inside a parallel branch: network 0, element s; \
                coils stand at the end of the network";
    let inner = group(vec![vec![contact("a"), coil()]]);
    let nested = single_rung(vec![group(vec![vec![inner], vec![contact("b")]])]);
    assert_eq!(compile_error(nested), said);
    let mut leading = single_rung(vec![contact("c")]);
    leading.rungs[0].or_branches = vec![vec![coil()]];
    assert_eq!(compile_error(leading), said);
}
