//! Timers, counters, latches and edges, scan by scan.

use super::*;

#[test]
fn rto_retains_et() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = LadderProgram {
        name: "rto".into(),
        version: "1".into(),
        description: String::new(),
        metadata: BTreeMap::new(),
        rungs: vec![Rung {
            id: "r0".into(),
            comment: String::new(),
            enabled: true,
            or_branches: vec![],
            elements: vec![
                LadderElement::ContactNo {
                    id: "c".into(),
                    address: Address::discrete(0),
                },
                LadderElement::Rto {
                    id: "rto".into(),
                    preset_ms: 100,
                    timer_index: 5,
                    done_address: Some(Address::coil(7)),
                    reset_address: Some(Address::discrete(1)),
                },
            ],
        }],
    };
    eng.load_program(compile(prog).unwrap());
    let mut timers = HashMap::new();
    let mut counters = HashMap::new();
    let mut edges = HashMap::new();
    mem.set_discrete(0, true).unwrap();
    for _ in 0..4 {
        eng.execute_scan(20, &mut timers, &mut counters, &mut edges)
            .unwrap();
    }
    let et_addr = TIMER_HR_BASE + 5 * 2;
    let et_mid = mem.get_holding(et_addr).unwrap();
    assert!(et_mid >= 60);
    mem.set_discrete(0, false).unwrap();
    eng.execute_scan(20, &mut timers, &mut counters, &mut edges)
        .unwrap();
    let et_hold = mem.get_holding(et_addr).unwrap();
    assert_eq!(et_hold, et_mid, "RTO must retain ET when IN drops");
}

#[test]
fn rising_edge_contact_fires_for_one_scan() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "edge",
        vec![
            LadderElement::ContactRising {
                id: "edge".into(),
                address: Address::discrete(0),
            },
            LadderElement::Coil {
                id: "q".into(),
                address: Address::coil(0),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());

    let mut timers = HashMap::new();
    let mut counters = HashMap::new();
    let mut edges = HashMap::new();

    mem.set_discrete(0, false).unwrap();
    eng.execute_scan(20, &mut timers, &mut counters, &mut edges)
        .unwrap();
    assert!(!mem.get_coil(0).unwrap());

    mem.set_discrete(0, true).unwrap();
    eng.execute_scan(20, &mut timers, &mut counters, &mut edges)
        .unwrap();
    assert!(mem.get_coil(0).unwrap(), "rising edge should pulse once");

    eng.execute_scan(20, &mut timers, &mut counters, &mut edges)
        .unwrap();
    assert!(!mem.get_coil(0).unwrap(), "held input must not retrigger");
}

#[test]
fn set_reset_latch_holds_until_reset() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = LadderProgram {
        name: "set_reset".into(),
        version: "1".into(),
        description: String::new(),
        metadata: BTreeMap::new(),
        rungs: vec![
            Rung {
                id: "set".into(),
                comment: String::new(),
                enabled: true,
                or_branches: vec![],
                elements: vec![
                    LadderElement::ContactNo {
                        id: "set_in".into(),
                        address: Address::discrete(0),
                    },
                    LadderElement::CoilSet {
                        id: "set_q".into(),
                        address: Address::coil(0),
                    },
                ],
            },
            Rung {
                id: "reset".into(),
                comment: String::new(),
                enabled: true,
                or_branches: vec![],
                elements: vec![
                    LadderElement::ContactNo {
                        id: "reset_in".into(),
                        address: Address::discrete(1),
                    },
                    LadderElement::CoilReset {
                        id: "reset_q".into(),
                        address: Address::coil(0),
                    },
                ],
            },
        ],
    };
    eng.load_program(compile(prog).unwrap());

    mem.set_discrete(0, true).unwrap();
    run_n(&eng, 1, 20);
    assert!(mem.get_coil(0).unwrap());

    mem.set_discrete(0, false).unwrap();
    run_n(&eng, 1, 20);
    assert!(mem.get_coil(0).unwrap(), "SET coil should retain state");

    mem.set_discrete(1, true).unwrap();
    run_n(&eng, 1, 20);
    assert!(!mem.get_coil(0).unwrap(), "RESET coil should clear latch");
}

#[test]
fn ton_waits_until_preset() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "ton",
        vec![
            LadderElement::ContactNo {
                id: "in".into(),
                address: Address::discrete(0),
            },
            LadderElement::Ton {
                id: "ton".into(),
                preset_ms: 60,
                timer_index: 0,
                done_address: Some(Address::coil(1)),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    mem.set_discrete(0, true).unwrap();
    let mut scan = ScanState::default();

    // The scan of the edge starts the timer: ET is 0 there.
    scan.scan(&eng, 20);
    assert_eq!(mem.get_holding(TIMER_HR_BASE).unwrap(), 0);
    scan.scan_n(&eng, 2, 20);
    assert!(!mem.get_coil(1).unwrap());
    scan.scan(&eng, 20);
    assert!(mem.get_coil(1).unwrap());
}

#[test]
fn tof_delays_drop_after_input_falls() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "tof",
        vec![
            LadderElement::ContactNo {
                id: "in".into(),
                address: Address::discrete(0),
            },
            LadderElement::Tof {
                id: "tof".into(),
                preset_ms: 60,
                timer_index: 0,
                done_address: Some(Address::coil(1)),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    let mut scan = ScanState::default();

    mem.set_discrete(0, true).unwrap();
    scan.scan(&eng, 20);
    assert!(mem.get_coil(1).unwrap());

    mem.set_discrete(0, false).unwrap();
    scan.scan_n(&eng, 3, 20);
    assert!(mem.get_coil(1).unwrap());
    scan.scan(&eng, 20);
    assert!(!mem.get_coil(1).unwrap());
}

#[test]
fn ctu_counts_rising_edges_and_reset_clears() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "ctu",
        vec![
            LadderElement::ContactNo {
                id: "pulse".into(),
                address: Address::discrete(0),
            },
            LadderElement::Ctu {
                id: "ctu".into(),
                preset: 3,
                counter_index: 0,
                done_address: Some(Address::coil(2)),
                reset_address: Some(Address::discrete(1)),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    let mut scan = ScanState::default();

    for _ in 0..3 {
        mem.set_discrete(0, true).unwrap();
        scan.scan(&eng, 20);
        mem.set_discrete(0, false).unwrap();
        scan.scan(&eng, 20);
    }
    assert!(mem.get_coil(2).unwrap());
    assert_eq!(mem.get_holding(COUNTER_HR_BASE).unwrap(), 3);

    mem.set_discrete(1, true).unwrap();
    scan.scan(&eng, 20);
    assert!(!mem.get_coil(2).unwrap());
    assert_eq!(mem.get_holding(COUNTER_HR_BASE).unwrap(), 0);
}

#[test]
fn ctd_loads_and_counts_down_to_done() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "ctd",
        vec![
            LadderElement::ContactNo {
                id: "pulse".into(),
                address: Address::discrete(0),
            },
            LadderElement::Ctd {
                id: "ctd".into(),
                preset: 2,
                counter_index: 2,
                done_address: Some(Address::coil(3)),
                load_address: Some(Address::discrete(1)),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    let mut scan = ScanState::default();

    mem.set_discrete(1, true).unwrap();
    scan.scan(&eng, 20);
    mem.set_discrete(1, false).unwrap();
    let c2 = COUNTER_HR_BASE + 2 * 2;
    assert_eq!(mem.get_holding(c2).unwrap(), 2);

    for _ in 0..2 {
        mem.set_discrete(0, true).unwrap();
        scan.scan(&eng, 20);
        mem.set_discrete(0, false).unwrap();
        scan.scan(&eng, 20);
    }
    assert!(mem.get_coil(3).unwrap());
    assert_eq!(mem.get_holding(c2).unwrap(), 0);
}

#[test]
fn falling_edge_contact_fires_one_scan() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "fall",
        vec![
            LadderElement::ContactFalling {
                id: "f".into(),
                address: Address::discrete(0),
            },
            LadderElement::Coil {
                id: "q".into(),
                address: Address::coil(0),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    let mut s = ScanState::default();
    mem.set_discrete(0, true).unwrap();
    s.scan(&eng, 20); // establish high level
    assert!(!mem.get_coil(0).unwrap());
    mem.set_discrete(0, false).unwrap();
    s.scan(&eng, 20); // 1→0 transition fires
    assert!(mem.get_coil(0).unwrap());
    s.scan(&eng, 20); // one-shot: no longer firing
    assert!(!mem.get_coil(0).unwrap());
}

#[test]
fn coil_negated_writes_inverse_of_power() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let prog = single_rung_program(
        "neg",
        vec![
            LadderElement::ContactNo {
                id: "c".into(),
                address: Address::discrete(0),
            },
            LadderElement::CoilNegated {
                id: "q".into(),
                address: Address::coil(0),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    run_n(&eng, 1, 20); // power false ⇒ negated coil TRUE
    assert!(mem.get_coil(0).unwrap());
    mem.set_discrete(0, true).unwrap();
    run_n(&eng, 1, 20); // power true ⇒ negated coil FALSE
    assert!(!mem.get_coil(0).unwrap());
}

#[test]
fn a_stall_before_the_edge_is_not_counted_as_timer_time() {
    // The scan that sees the edge took 5 s: no part of it belongs to a timer.
    let block = |kind: &str| match kind {
        "ton" => LadderElement::Ton {
            id: "t".into(),
            preset_ms: 1000,
            timer_index: 0,
            done_address: Some(Address::coil(1)),
        },
        _ => LadderElement::Rto {
            id: "t".into(),
            preset_ms: 1000,
            timer_index: 0,
            done_address: Some(Address::coil(1)),
            reset_address: None,
        },
    };
    for kind in ["ton", "rto"] {
        let (mem, eng) = loaded(vec![no("i0", 0), block(kind)]);
        let mut s = ScanState::default();
        s.scan(&eng, 20);
        mem.set_discrete(0, true).unwrap();
        s.scan(&eng, 5000);
        assert!(!mem.get_coil(1).unwrap(), "{kind}");
        assert_eq!(mem.get_holding(TIMER_HR_BASE).unwrap(), 0, "{kind}");
        s.scan(&eng, 1000);
        assert!(mem.get_coil(1).unwrap(), "{kind}");
    }
}

#[test]
fn counters_compare_with_the_preset_in_every_scan() {
    let ctu = |preset: u16| {
        compile(single_rung_program(
            "ctu",
            vec![
                no("i0", 0),
                LadderElement::Ctu {
                    id: "c".into(),
                    preset,
                    counter_index: 0,
                    done_address: Some(Address::coil(1)),
                    reset_address: None,
                },
            ],
        ))
        .unwrap()
    };
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let mut s = ScanState::default();
    eng.load_program(ctu(3));
    mem.set_discrete(0, true).unwrap();
    s.scan(&eng, 20);
    assert!(!mem.get_coil(1).unwrap());
    // The preset goes down to the count while the input stays on.
    eng.load_program(ctu(1));
    s.scan(&eng, 20);
    assert!(mem.get_coil(1).unwrap());
}

#[test]
fn ctd_is_done_at_zero_even_when_it_was_never_loaded() {
    let (mem, eng) = loaded(vec![
        no("i0", 0),
        LadderElement::Ctd {
            id: "c".into(),
            preset: 3,
            counter_index: 0,
            done_address: Some(Address::coil(1)),
            load_address: Some(Address::discrete(1)),
        },
    ]);
    let mut s = ScanState::default();
    s.scan(&eng, 20);
    assert!(mem.get_coil(1).unwrap(), "CV is 0");
    mem.set_discrete(1, true).unwrap();
    s.scan(&eng, 20);
    assert!(!mem.get_coil(1).unwrap(), "CV is 3");
}

/// As the counters of S7: below zero, down to the smallest INT.
#[test]
fn ctd_and_ctud_count_below_zero() {
    let ctd = |preset| LadderElement::Ctd {
        id: "c".into(),
        preset,
        counter_index: 0,
        done_address: Some(Address::coil(1)),
        load_address: Some(Address::discrete(1)),
    };
    let ctud = |preset| LadderElement::Ctud {
        id: "c".into(),
        preset,
        counter_index: 0,
        down_address: Some(Address::discrete(2)),
        reset_address: None,
        load_address: Some(Address::discrete(1)),
        done_address: None,
        zero_address: Some(Address::coil(1)),
    };
    // The input that counts down, and the block.
    for (input, block) in [(0, ctd(3)), (2, ctud(3))] {
        let (mem, eng) = loaded(vec![no("i0", 0), block]);
        let mut s = ScanState::default();
        let mut pulse = |input: u16, times: usize| {
            for on in [true, false].repeat(times) {
                mem.set_discrete(input, on).unwrap();
                s.scan(&eng, 20);
            }
            (
                mem.get_holding(COUNTER_HR_BASE).unwrap() as i16,
                mem.get_coil(1).unwrap(),
            )
        };
        assert_eq!(pulse(input, 2), (-2, true));
        // Two that went out unseen are missing when the next one comes in.
        if input == 2 {
            assert_eq!(pulse(0, 1), (-1, true));
        }
        assert_eq!(pulse(1, 1), (3, false));
        assert_eq!(pulse(input, 40_000), (i16::MIN, true), "no turn over");
    }
}

/// A preset that no INT has makes it a counter without a sign, as CTU_UINT.
#[test]
fn a_counter_has_the_range_of_its_preset() {
    let mut up = CounterState::default();
    for (preset, top) in [(5, 32_767), (40_000, 65_535)] {
        for n in 0..140_000 {
            up.up_and_down(preset, n % 2 == 0, false, false, false);
        }
        assert_eq!(up.cv, top, "{preset}");
    }
    let mut down = CounterState::default();
    for n in 0..10 {
        down.up_and_down(40_000, false, n % 2 == 0, false, false);
    }
    assert_eq!(down.cv, 0);
}
