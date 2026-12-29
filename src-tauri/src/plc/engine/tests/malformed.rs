//! Damaged bytecode never makes the scan panic.

use super::*;

/// Scans three times with changing inputs. A tick and a `ScanError` are both
/// acceptable, a panic is not. Returns the number of successful scans.
fn scan_any(engine: &PlcEngine, state: &mut ScanState, rng: &mut u64) -> u64 {
    let mut ok_scans = 0;
    for _ in 0..3 {
        for i in 0..4 {
            engine.memory.set_discrete(i, pick(rng, 2) == 0).unwrap();
        }
        let result =
            engine.execute_scan(20, &mut state.timers, &mut state.counters, &mut state.edges);
        ok_scans += u64::from(result.is_ok());
    }
    ok_scans
}

/// One random structural change: remove, repeat, swap or insert.
fn mutate(instructions: &mut Vec<Instruction>, rng: &mut u64) {
    let len = instructions.len() as u64;
    match pick(rng, 4) {
        0 if len > 0 => {
            instructions.remove(pick(rng, len) as usize);
        }
        1 if len > 0 => {
            let copy = instructions[pick(rng, len) as usize].clone();
            instructions.insert(pick(rng, len + 1) as usize, copy);
        }
        2 if len > 0 => {
            instructions.swap(pick(rng, len) as usize, pick(rng, len) as usize);
        }
        _ => {
            let extra = match pick(rng, 5) {
                0 => Instruction::OrBegin,
                1 => Instruction::OrAlt,
                2 => Instruction::OrEnd,
                3 => Instruction::EndRung {
                    rung_id: "extra".into(),
                },
                _ => Instruction::Nop,
            };
            instructions.insert(pick(rng, len + 1) as usize, extra);
        }
    }
}

// Bytecode import does not check the instruction structure, so a user's file
// can hold the instructions in any order.
#[test]
fn malformed_bytecode_scan_never_panics() {
    let load = || Instruction::LoadNo {
        area: MemArea::Discrete,
        index: 0,
        bit: None,
    };
    let store = || Instruction::StoreCoil {
        area: MemArea::Coil,
        index: 0,
        bit: None,
    };
    let end = || Instruction::EndRung {
        rung_id: "r0".into(),
    };
    let demo = compile(demo_program()).unwrap();
    let mut rng = 0x9E37_79B9_7F4A_7C15;

    type Case = (&'static str, Vec<Instruction>, Vec<(&'static str, usize)>);
    let cases: Vec<Case> = vec![
        ("empty instruction list", vec![], vec![]),
        ("lone OrEnd", vec![Instruction::OrEnd], vec![]),
        (
            "OrAlt without OrBegin",
            vec![load(), Instruction::OrAlt, store(), end()],
            vec![],
        ),
        (
            "OrBegin without OrEnd",
            vec![Instruction::OrBegin, load(), store(), end()],
            vec![],
        ),
        ("missing EndRung", vec![load(), store()], vec![]),
        (
            "debug_map past the end",
            vec![load(), store(), end()],
            vec![("past", 3), ("max", usize::MAX)],
        ),
    ];
    for (name, instructions, debug_map) in cases {
        let empty = instructions.is_empty();
        let mut program = demo.clone();
        program.instructions = instructions;
        program.debug_map = debug_map
            .into_iter()
            .map(|(id, index)| (id.to_string(), index))
            .collect();
        // The same way a user's file gets in.
        let imported = import_bytecode(&export_bytecode(&program).unwrap()).unwrap();
        assert_eq!(imported.instructions, program.instructions, "{name}");
        assert_eq!(imported.debug_map, program.debug_map, "{name}");

        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        eng.load_program(imported);
        let ok_scans = scan_any(&eng, &mut ScanState::default(), &mut rng);
        assert_eq!(mem.scan_count(), ok_scans, "{name}");
        if empty {
            assert_eq!(ok_scans, 3, "{name}");
        }
    }

    // 100 chains of 5 accumulating mutations of the demo program.
    let mut all_ok_scans = 0;
    for chain in 0..100 {
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        let mut state = ScanState::default();
        let mut program = demo.clone();
        let mut ok_scans = 0;
        for _ in 0..5 {
            mutate(&mut program.instructions, &mut rng);
            eng.load_program(program.clone());
            ok_scans += scan_any(&eng, &mut state, &mut rng);
        }
        // A failed scan does not advance the counter.
        assert_eq!(mem.scan_count(), ok_scans, "chain {chain}");
        all_ok_scans += ok_scans;
    }
    assert!(all_ok_scans > 0, "no mutated program ever ran");
}
