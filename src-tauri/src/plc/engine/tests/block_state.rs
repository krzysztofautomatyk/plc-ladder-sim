//! What a block keeps when the program changes in RUN.

use super::*;

fn pulse_counter(id: &str, preset: u16) -> LadderProgram {
    single_rung_program(
        "ctu",
        vec![
            LadderElement::ContactNo {
                id: "pulse".into(),
                address: Address::discrete(0),
            },
            LadderElement::Ctu {
                id: id.into(),
                preset,
                counter_index: 0,
                done_address: Some(Address::coil(0)),
                reset_address: None,
            },
        ],
    )
}

#[test]
fn new_block_does_not_inherit_the_state_of_the_one_it_replaced() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let mut scan = ScanState::default();
    eng.load_program(compile(pulse_counter("old", 1)).unwrap());
    mem.set_discrete(0, true).unwrap();
    scan.scan(&eng, 20);
    assert!(mem.get_coil(0).unwrap());

    // Loaded in RUN: another counter that took the freed number.
    mem.set_discrete(0, false).unwrap();
    eng.load_program(compile(pulse_counter("new", 1000)).unwrap());
    scan.scan(&eng, 20);
    assert!(!mem.get_coil(0).unwrap());
    assert_eq!(mem.get_holding(COUNTER_HR_BASE).unwrap(), 0);
}

#[test]
fn edited_block_keeps_its_state_when_reloaded_in_run() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let mut scan = ScanState::default();
    eng.load_program(compile(pulse_counter("c", 5)).unwrap());
    mem.set_discrete(0, true).unwrap();
    scan.scan(&eng, 20);
    mem.set_discrete(0, false).unwrap();
    eng.load_program(compile(pulse_counter("c", 7)).unwrap());
    scan.scan(&eng, 20);
    assert_eq!(mem.get_holding(COUNTER_HR_BASE).unwrap(), 1);
}

const M0: Address = Address {
    area: MemArea::MemoryBit,
    index: 0,
    bit: None,
    high: None,
};

/// Contact on the done bit latching Q0, then the block that writes that bit.
fn latch_from_done_bit(done: Address, block: LadderElement) -> LadderProgram {
    let mut prog = single_rung_program(
        "latch",
        vec![
            LadderElement::ContactNo {
                id: "done".into(),
                address: done,
            },
            LadderElement::CoilSet {
                id: "latch".into(),
                address: Address::coil(0),
            },
        ],
    );
    prog.rungs.push(Rung {
        id: "r1".into(),
        comment: String::new(),
        enabled: true,
        or_branches: vec![],
        elements: vec![
            LadderElement::ContactNo {
                id: "in".into(),
                address: Address::discrete(0),
            },
            block,
        ],
    });
    prog
}

#[test]
fn done_address_of_an_earlier_run_is_not_seen_by_the_first_scan() {
    let done = Some(M0);
    let blocks = [
        LadderElement::Ton {
            id: "b".into(),
            preset_ms: 1000,
            timer_index: 0,
            done_address: done.clone(),
        },
        LadderElement::Tof {
            id: "b".into(),
            preset_ms: 1000,
            timer_index: 0,
            done_address: done.clone(),
        },
        LadderElement::Rto {
            id: "b".into(),
            preset_ms: 1000,
            timer_index: 0,
            done_address: done.clone(),
            reset_address: None,
        },
        LadderElement::Ctu {
            id: "b".into(),
            preset: 5,
            counter_index: 0,
            done_address: done.clone(),
            reset_address: None,
        },
        LadderElement::Ctd {
            id: "b".into(),
            preset: 5,
            counter_index: 0,
            done_address: done,
            load_address: None,
        },
    ];
    for block in blocks {
        let name = format!("{block:?}");
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        eng.load_program(compile(latch_from_done_bit(M0, block)).unwrap());
        mem.set_memory_bit(0, true).unwrap(); // left by the previous run
        ScanState::default().scan(&eng, 20);
        assert!(!mem.get_coil(0).unwrap(), "{name}");
    }
}

#[test]
fn removed_or_renumbered_block_does_not_come_back_with_its_old_state() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let mut scan = ScanState::default();
    let counter = || compile(pulse_counter("c", 1)).unwrap();
    eng.load_program(counter());
    mem.set_discrete(0, true).unwrap();
    scan.scan(&eng, 20);
    assert!(mem.get_coil(0).unwrap());
    mem.set_discrete(0, false).unwrap();

    // Loaded in RUN: first without the counter, then with it again.
    let other = vec![LadderElement::Coil {
        id: "q9".into(),
        address: Address::coil(9),
    }];
    eng.load_program(compile(single_rung_program("other", other)).unwrap());
    scan.scan(&eng, 20);
    eng.load_program(counter());
    scan.scan(&eng, 20);
    assert!(!mem.get_coil(0).unwrap());
    assert_eq!(mem.get_holding(COUNTER_HR_BASE).unwrap(), 0);

    let timer = |number: u16| {
        compile(single_rung_program(
            "ton",
            vec![LadderElement::Ton {
                id: "t".into(),
                preset_ms: 40,
                timer_index: number,
                done_address: None,
            }],
        ))
        .unwrap()
    };
    eng.load_program(timer(0));
    scan.scan_n(&eng, 3, 20);
    assert_eq!(mem.get_holding(TIMER_HR_BASE).unwrap(), 40);
    eng.load_program(timer(1));
    scan.scan(&eng, 20);
    eng.load_program(timer(0));
    scan.scan_n(&eng, 2, 20);
    assert_eq!(mem.get_holding(TIMER_HR_BASE).unwrap(), 20);
}

/// A contact ahead of the block sees its done bit in every scan after the
/// first one, and removing another block in RUN does not touch it.
#[test]
fn kept_block_holds_its_state_and_done_bit_when_another_is_removed() {
    let contact = |id: &str, address: Address| LadderElement::ContactNo {
        id: id.into(),
        address,
    };
    let ton = |id: &str, number: u16, done: Option<Address>| LadderElement::Ton {
        id: id.into(),
        preset_ms: 40,
        timer_index: number,
        done_address: done,
    };
    let ctu = |id: &str, number: u16, done: Option<Address>| LadderElement::Ctu {
        id: id.into(),
        preset: 1,
        counter_index: number,
        done_address: done,
        reset_address: None,
    };
    let cases = [
        (ton("a", 0, Some(M0)), ton("b", 1, None), TIMER_HR_BASE, 40),
        (ctu("a", 0, Some(M0)), ctu("b", 1, None), COUNTER_HR_BASE, 1),
    ];
    for (kept, removed, register, value) in cases {
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        let mut scan = ScanState::default();
        let program = |blocks: Vec<LadderElement>| {
            let mut prog = single_rung_program(
                "kept",
                vec![
                    contact("done", M0),
                    LadderElement::Coil {
                        id: "q".into(),
                        address: Address::coil(0),
                    },
                ],
            );
            for (i, block) in blocks.into_iter().enumerate() {
                prog.rungs.push(Rung {
                    id: format!("block{i}"),
                    comment: String::new(),
                    enabled: true,
                    or_branches: vec![],
                    elements: vec![contact(&format!("in{i}"), Address::discrete(0)), block],
                });
            }
            compile(prog).unwrap()
        };
        eng.load_program(program(vec![kept.clone(), removed]));
        mem.set_discrete(0, true).unwrap();
        scan.scan_n(&eng, 4, 20);
        assert!(mem.get_coil(0).unwrap(), "{kept:?}");

        eng.load_program(program(vec![kept.clone()]));
        scan.scan_n(&eng, 2, 20);
        assert!(mem.get_coil(0).unwrap(), "{kept:?}");
        assert_eq!(mem.get_holding(register).unwrap(), value, "{kept:?}");
    }
}

/// A contact ahead of the block reads the done bit before the block runs.
#[test]
fn done_bit_of_an_earlier_run_is_not_seen_by_the_first_scan() {
    let timer = LadderElement::Ton {
        id: "ton".into(),
        preset_ms: 1000,
        timer_index: 0,
        done_address: None,
    };
    let counter = LadderElement::Ctu {
        id: "ctu".into(),
        preset: 5,
        counter_index: 0,
        done_address: None,
        reset_address: None,
    };
    for (done, block) in [(TIMER_HR_BASE + 1, timer), (COUNTER_HR_BASE + 1, counter)] {
        let name = format!("{block:?}");
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        let prog = latch_from_done_bit(Address::holding(done), block);
        eng.load_program(compile(prog).unwrap());
        mem.set_timer_image(0, 1000, true).unwrap();
        mem.set_counter_image(0, 5, true).unwrap();
        assert_eq!(mem.get_holding(done).unwrap(), 1, "{name}");

        // A new run: the block states start empty.
        ScanState::default().scan(&eng, 20);
        assert!(!mem.get_coil(0).unwrap(), "{name}");
    }
}

#[test]
fn new_timer_does_not_inherit_the_state_of_the_one_it_replaced() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let mut scan = ScanState::default();
    let timer = |id: &str| {
        compile(single_rung_program(
            "ton",
            vec![LadderElement::Ton {
                id: id.into(),
                preset_ms: 40,
                timer_index: 0,
                done_address: Some(Address::coil(0)),
            }],
        ))
        .unwrap()
    };
    eng.load_program(timer("old"));
    scan.scan_n(&eng, 3, 20);
    assert!(mem.get_coil(0).unwrap());

    eng.load_program(timer("new"));
    scan.scan_n(&eng, 2, 20);
    assert!(!mem.get_coil(0).unwrap());
    assert_eq!(mem.get_holding(TIMER_HR_BASE).unwrap(), 20);
}
