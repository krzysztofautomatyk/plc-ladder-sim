//! Parallel branches pass the power on as series elements do.

use super::*;

#[test]
fn inline_parallel_group_ands_with_incoming_power() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    // I0 AND (I1 OR I2) → Q0
    let prog = single_rung_program(
        "midpar",
        vec![
            LadderElement::ContactNo {
                id: "i0".into(),
                address: Address::discrete(0),
            },
            LadderElement::ParallelGroup {
                id: "pg".into(),
                branches: vec![
                    vec![LadderElement::ContactNo {
                        id: "i1".into(),
                        address: Address::discrete(1),
                    }],
                    vec![LadderElement::ContactNo {
                        id: "i2".into(),
                        address: Address::discrete(2),
                    }],
                ],
            },
            LadderElement::Coil {
                id: "q".into(),
                address: Address::coil(0),
            },
        ],
    );
    eng.load_program(compile(prog).unwrap());
    let mut s = ScanState::default();

    mem.set_discrete(0, true).unwrap(); // I0=1, I1=I2=0 ⇒ false
    s.scan(&eng, 20);
    assert!(!mem.get_coil(0).unwrap());

    mem.set_discrete(1, true).unwrap(); // I0=1, I1=1 ⇒ true
    s.scan(&eng, 20);
    assert!(mem.get_coil(0).unwrap());

    mem.set_discrete(0, false).unwrap(); // incoming false, I1=I2=1 ⇒ false
    mem.set_discrete(2, true).unwrap();
    s.scan(&eng, 20);
    assert!(
        !mem.get_coil(0).unwrap(),
        "inline OR group must AND with the incoming series power"
    );
}

#[test]
fn parallel_branch_blocks_need_incoming_power() {
    // I0 AND (MOVE R0→R1 ∥ TON→Q5)
    let ton = LadderElement::Ton {
        id: "ton".into(),
        preset_ms: 20,
        timer_index: 0,
        done_address: Some(Address::coil(5)),
    };
    let (mem, eng) = loaded(vec![
        no("i0", 0),
        group("pg", vec![vec![move_r0_r1()], vec![ton]]),
    ]);
    let mut s = ScanState::default();
    mem.set_holding(0, 7).unwrap();

    s.scan_n(&eng, 3, 20);
    assert_eq!(mem.get_holding(1).unwrap(), 0, "MOVE ran without power");
    assert!(!mem.get_coil(5).unwrap(), "TON ran without power");
    assert!(eng.last_active_elements().is_empty());

    mem.set_discrete(0, true).unwrap();
    s.scan_n(&eng, 2, 20);
    assert_eq!(mem.get_holding(1).unwrap(), 7);
    assert!(mem.get_coil(5).unwrap());

    mem.set_discrete(0, false).unwrap();
    s.scan(&eng, 20);
    assert!(!mem.get_coil(5).unwrap(), "TON must reset on power loss");
}

#[test]
fn parallel_branch_math_without_power_does_not_fault() {
    // I0 AND (I1 ∥ R2 := R0 / R1) with R1 = 0
    let div = LadderElement::Math {
        id: "div".into(),
        op: MathOp::Div,
        a: Address::holding(0),
        b: Address::holding(1),
        dest: Address::holding(2),
        data_type: NumType::Word,
    };
    let (mem, eng) = loaded(vec![
        no("i0", 0),
        group("pg", vec![vec![no("i1", 1)], vec![div]]),
    ]);
    let mut timers = HashMap::new();
    let mut counters = HashMap::new();
    let mut edges = HashMap::new();

    let idle = eng.execute_scan(20, &mut timers, &mut counters, &mut edges);
    assert!(idle.is_ok(), "MATH ran without power: {:?}", idle.err());

    mem.set_discrete(0, true).unwrap();
    let powered = eng.execute_scan(20, &mut timers, &mut counters, &mut edges);
    assert!(matches!(powered, Err(ScanError::DivideByZero)));
}

#[test]
fn parallel_branch_counters_count_incoming_edges() {
    // I0 AND (CTU→Q6 ∥ CTD(load I3)→Q7)
    let ctu = LadderElement::Ctu {
        id: "ctu".into(),
        preset: 2,
        counter_index: 0,
        done_address: Some(Address::coil(6)),
        reset_address: None,
    };
    let ctd = LadderElement::Ctd {
        id: "ctd".into(),
        preset: 1,
        counter_index: 1,
        done_address: Some(Address::coil(7)),
        load_address: Some(Address::discrete(3)),
    };
    let (mem, eng) = loaded(vec![no("i0", 0), group("pg", vec![vec![ctu], vec![ctd]])]);
    let mut s = ScanState::default();

    mem.set_discrete(3, true).unwrap(); // load CTD
    s.scan(&eng, 20);
    mem.set_discrete(3, false).unwrap();
    s.scan(&eng, 20);
    assert!(!mem.get_coil(7).unwrap());

    mem.set_discrete(0, true).unwrap(); // first edge
    s.scan(&eng, 20);
    assert!(mem.get_coil(7).unwrap(), "CTD missed the incoming edge");
    assert!(!mem.get_coil(6).unwrap(), "CTU counted more than one edge");

    mem.set_discrete(0, false).unwrap();
    s.scan(&eng, 20);
    mem.set_discrete(0, true).unwrap(); // second edge
    s.scan(&eng, 20);
    assert!(mem.get_coil(6).unwrap(), "CTU missed the incoming edge");
}

#[test]
fn parallel_branch_rto_needs_incoming_power() {
    // I0 AND (RTO→Q8 ∥ I1)
    let rto = LadderElement::Rto {
        id: "rto".into(),
        preset_ms: 40,
        timer_index: 2,
        done_address: Some(Address::coil(8)),
        reset_address: None,
    };
    let (mem, eng) = loaded(vec![
        no("i0", 0),
        group("pg", vec![vec![rto], vec![no("i1", 1)]]),
    ]);
    let mut s = ScanState::default();

    s.scan_n(&eng, 3, 20);
    assert!(!mem.get_coil(8).unwrap(), "RTO accumulated without power");

    mem.set_discrete(0, true).unwrap();
    s.scan_n(&eng, 3, 20);
    assert!(mem.get_coil(8).unwrap());
}

#[test]
fn parallel_branch_tof_delay_passes_the_group() {
    // I0 AND (TOF ∥ I1) → Q0: the group behaves like the block in series.
    let tof = LadderElement::Tof {
        id: "tof".into(),
        preset_ms: 60,
        timer_index: 1,
        done_address: None,
    };
    let (mem, eng) = loaded(vec![
        no("i0", 0),
        group("pg", vec![vec![tof], vec![no("i1", 1)]]),
        LadderElement::Coil {
            id: "q".into(),
            address: Address::coil(0),
        },
    ]);
    let mut s = ScanState::default();

    mem.set_discrete(0, true).unwrap();
    s.scan(&eng, 20);
    assert!(mem.get_coil(0).unwrap());

    mem.set_discrete(0, false).unwrap();
    s.scan_n(&eng, 3, 20);
    assert!(mem.get_coil(0).unwrap(), "off delay lost at the group end");
    s.scan(&eng, 20);
    assert!(!mem.get_coil(0).unwrap());
}

#[test]
fn parallel_branch_contacts_are_inactive_without_power() {
    // I0 AND (I1 ∥ I2) → Q0, I0 = 0
    let (mem, eng) = loaded(vec![
        no("i0", 0),
        group("pg", vec![vec![no("i1", 1)], vec![no("i2", 2)]]),
    ]);
    mem.set_discrete(1, true).unwrap();
    mem.set_discrete(2, true).unwrap();
    ScanState::default().scan(&eng, 20);
    assert!(eng.last_active_elements().is_empty());
}

#[test]
fn nested_parallel_group_restores_the_outer_incoming_power() {
    // I0 AND ((I1 AND (I2 ∥ I3)) ∥ MOVE), I0 = 1, I1 = 0
    let inner = group("inner", vec![vec![no("i2", 2)], vec![no("i3", 3)]]);
    let (mem, eng) = loaded(vec![
        no("i0", 0),
        group("outer", vec![vec![no("i1", 1), inner], vec![move_r0_r1()]]),
    ]);
    mem.set_holding(0, 7).unwrap();
    mem.set_discrete(0, true).unwrap();
    mem.set_discrete(2, true).unwrap();
    ScanState::default().scan(&eng, 20);
    assert_eq!(mem.get_holding(1).unwrap(), 7);
    let active = eng.last_active_elements();
    assert!(!active.iter().any(|id| id == "i2"), "i2 lit without power");
}

#[test]
fn leading_or_block_is_fed_from_the_left_rail() {
    // (MOVE ∥ I1) → Q0
    let mut prog = single_rung_program(
        "lead",
        vec![LadderElement::Coil {
            id: "q".into(),
            address: Address::coil(0),
        }],
    );
    prog.rungs[0].or_branches = vec![vec![move_r0_r1()], vec![no("i1", 1)]];
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    eng.load_program(compile(prog).unwrap());
    mem.set_holding(0, 7).unwrap();
    ScanState::default().scan(&eng, 20);
    assert_eq!(mem.get_holding(1).unwrap(), 7);
    assert!(mem.get_coil(0).unwrap());
}
