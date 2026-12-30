//! Addresses, constants and arithmetic in a scan.

use super::*;

#[test]
fn or_seal_in_holds_q0() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    eng.load_program(compile(demo_program()).unwrap());

    mem.set_discrete(0, true).unwrap(); // start
    mem.set_discrete(1, false).unwrap();
    run_n(&eng, 2, 20);
    assert!(mem.get_coil(0).unwrap(), "Q0 should set on start");

    mem.set_discrete(0, false).unwrap(); // release start — seal via OR Q0
    run_n(&eng, 2, 20);
    assert!(mem.get_coil(0).unwrap(), "Q0 should seal-in");

    mem.set_discrete(1, true).unwrap(); // stop
    run_n(&eng, 2, 20);
    assert!(!mem.get_coil(0).unwrap(), "Q0 should drop on stop");
}

#[test]
fn internal_memory_bit_drives_coil() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "mbit",
        vec![
            LadderElement::ContactNo {
                id: "c0".into(),
                address: Address {
                    area: MemArea::MemoryBit,
                    index: 5,
                    bit: None,
                    high: None,
                },
            },
            LadderElement::Coil {
                id: "q0".into(),
                address: Address::coil(0),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());

    mem.set_memory_bit(5, true).unwrap();
    run_n(&eng, 1, 20);
    assert!(mem.get_coil(0).unwrap(), "Q0 follows internal marker M5");

    mem.set_memory_bit(5, false).unwrap();
    run_n(&eng, 1, 20);
    assert!(!mem.get_coil(0).unwrap(), "Q0 clears when M5 clears");
}

#[test]
fn internal_memory_register_moves_both_ways() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));

    // MR0 → R7 (read internal register as source)
    let prog = single_rung_program(
        "mr_read",
        vec![LadderElement::Move {
            id: "m".into(),
            source: Address {
                area: MemArea::MemoryWord,
                index: 0,
                bit: None,
                high: None,
            },
            dest: Address::holding(7),
            data_type: NumType::Word,
        }],
    );
    eng.load_program(compile(prog).unwrap());
    mem.set_memory_word(0, 4321).unwrap();
    run_n(&eng, 1, 20);
    assert_eq!(mem.get_holding(7).unwrap(), 4321, "MR0 usable as source");

    // R8 → MR3 (write internal register as destination)
    let prog2 = single_rung_program(
        "mr_write",
        vec![LadderElement::Move {
            id: "m2".into(),
            source: Address::holding(8),
            dest: Address {
                area: MemArea::MemoryWord,
                index: 3,
                bit: None,
                high: None,
            },
            data_type: NumType::Word,
        }],
    );
    eng.load_program(compile(prog2).unwrap());
    mem.set_holding(8, 777).unwrap();
    run_n(&eng, 1, 20);
    assert_eq!(mem.get_memory_word(3).unwrap(), 777, "MR3 usable as dest");
}

/// `R0 > 100 -> MOVE(7, R1), ADD(R0, 5, R2)`
#[test]
fn constants_are_read_as_words_and_never_written() {
    let rung = |logic: &str| {
        let net = crate::plc::notation::parse(logic, "e", &|_| None).unwrap();
        let rung = Rung {
            id: "r".into(),
            comment: String::new(),
            elements: net.elements,
            or_branches: net.or_branches,
            enabled: true,
        };
        LadderProgram {
            rungs: vec![rung],
            ..LadderProgram::default()
        }
    };
    let program = rung("R0 > 100 -> MOVE(7, R1), ADD(R0, 65000, R2)");
    let mut run = OfflineRun::new(compile(program).unwrap());
    let word = |run: &OfflineRun, i| run.memory().get_holding(i).unwrap();
    run.put(MemArea::Holding, 0, 100);
    run.scan(10).unwrap();
    assert_eq!(word(&run, 1), 0);
    run.put(MemArea::Holding, 0, 101);
    run.scan(10).unwrap();
    assert_eq!((word(&run, 1), word(&run, 2)), (7, 65_101));
    // An overflow with a constant is a fault like any other.
    run.put(MemArea::Holding, 0, 1000);
    assert!(matches!(run.scan(10), Err(ScanError::ArithmeticOverflow)));

    let constant = Address {
        area: MemArea::Constant,
        index: 5,
        bit: None,
        high: None,
    };
    for element in [
        LadderElement::ContactNo {
            id: "x".into(),
            address: constant.clone(),
        },
        LadderElement::Coil {
            id: "x".into(),
            address: constant.clone(),
        },
        LadderElement::Move {
            id: "x".into(),
            source: Address::holding(0),
            dest: constant,
            data_type: NumType::Word,
        },
    ] {
        let mut program = rung("I0 -> Q0");
        program.rungs[0].elements.push(element);
        let error = compile(program).unwrap_err().to_string();
        assert!(error.contains("constant 5 cannot be"), "{error}");
    }
}

#[test]
fn compare_and_move() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    eng.load_program(compile(demo_program()).unwrap());
    mem.set_holding(40, 100).unwrap();
    mem.set_holding(41, 50).unwrap();
    run_n(&eng, 1, 20);
    assert_eq!(mem.get_holding(42).unwrap(), 100);
    assert!(mem.get_coil(3).unwrap());
}

#[test]
fn divide_by_zero_faults() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = LadderProgram {
        name: "div0".into(),
        version: "1".into(),
        description: String::new(),
        metadata: BTreeMap::new(),
        rungs: vec![Rung {
            id: "r0".into(),
            comment: String::new(),
            enabled: true,
            or_branches: vec![],
            elements: vec![LadderElement::Math {
                id: "m".into(),
                op: crate::plc::compiler::MathOp::Div,
                a: Address::holding(0),
                b: Address::holding(1),
                dest: Address::holding(2),
                data_type: NumType::Word,
            }],
        }],
    };
    eng.load_program(compile(prog).unwrap());
    mem.set_holding(0, 10).unwrap();
    mem.set_holding(1, 0).unwrap();
    let mut timers = HashMap::new();
    let mut counters = HashMap::new();
    let mut edges = HashMap::new();
    let err = eng.execute_scan(20, &mut timers, &mut counters, &mut edges);
    assert!(err.is_err());
}

#[test]
fn discrete_inputs_are_snapshotted_for_current_scan() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = LadderProgram {
        name: "input_snapshot".into(),
        version: "1".into(),
        description: String::new(),
        metadata: BTreeMap::new(),
        rungs: vec![
            Rung {
                id: "write_input".into(),
                comment: String::new(),
                enabled: true,
                or_branches: vec![],
                elements: vec![
                    LadderElement::ContactNo {
                        id: "trigger".into(),
                        address: Address::discrete(0),
                    },
                    LadderElement::Coil {
                        id: "write_i1".into(),
                        address: Address::coil(1),
                    },
                ],
            },
            Rung {
                id: "read_input".into(),
                comment: String::new(),
                enabled: true,
                or_branches: vec![],
                elements: vec![
                    LadderElement::ContactNo {
                        id: "read_i1".into(),
                        address: Address::discrete(1),
                    },
                    LadderElement::Coil {
                        id: "q".into(),
                        address: Address::coil(0),
                    },
                ],
            },
        ],
    };
    // The compiler refuses to write an input. Here it stands for a client that changes I1 in
    // the middle of the scan.
    let mut compiled = compile(prog).unwrap();
    for instruction in &mut compiled.instructions {
        if let Instruction::StoreCoil { area, index: 1, .. } = instruction {
            *area = MemArea::Discrete;
        }
    }
    eng.load_program(compiled);

    mem.set_discrete(0, true).unwrap();
    run_n(&eng, 1, 20);
    assert!(mem.get_discrete(1).unwrap());
    assert!(
        !mem.get_coil(0).unwrap(),
        "same-scan reads must use the frozen input image"
    );

    run_n(&eng, 1, 20);
    assert!(mem.get_coil(0).unwrap());
}

#[test]
fn math_overflow_faults() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "ovf",
        vec![LadderElement::Math {
            id: "m".into(),
            op: crate::plc::compiler::MathOp::Add,
            a: Address::holding(0),
            b: Address::holding(1),
            dest: Address::holding(2),
            data_type: NumType::Word,
        }],
    );
    eng.load_program(compile(prog).unwrap());
    mem.set_holding(0, u16::MAX).unwrap();
    mem.set_holding(1, 1).unwrap();
    let mut t = HashMap::new();
    let mut c = HashMap::new();
    let mut e = HashMap::new();
    assert!(
        eng.execute_scan(20, &mut t, &mut c, &mut e).is_err(),
        "u16 overflow must fault, not wrap or panic"
    );
}

#[test]
fn holding_bit_write_preserves_other_bits() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let addr = Address {
        area: crate::plc::compiler::MemArea::Holding,
        index: 5,
        bit: Some(3),
        high: None,
    };
    let prog = single_rung_program(
        "bit",
        vec![
            LadderElement::ContactNo {
                id: "c".into(),
                address: Address::discrete(0),
            },
            LadderElement::Coil {
                id: "q".into(),
                address: addr,
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    mem.set_holding(5, 0b0000_0001).unwrap(); // preset bit 0
    mem.set_discrete(0, true).unwrap();
    run_n(&eng, 1, 20);
    let v = mem.get_holding(5).unwrap();
    assert_eq!(v & (1 << 3), 1 << 3, "bit 3 set by masked write");
    assert_eq!(v & 1, 1, "bit 0 must be preserved");
}
