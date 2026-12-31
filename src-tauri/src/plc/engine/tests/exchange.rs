//! A program that takes the place of a running one.

use super::*;

fn coil(id: &str, index: u16) -> LadderElement {
    LadderElement::Coil {
        id: id.into(),
        address: Address::coil(index),
    }
}

fn timer(preset_ms: u32) -> LadderElement {
    LadderElement::Ton {
        id: "ton".into(),
        preset_ms,
        timer_index: 0,
        done_address: None,
    }
}

/// `R1 := R1 / R2` behind the contact I0.
fn divide() -> Vec<LadderElement> {
    vec![
        no("gate", 0),
        LadderElement::Math {
            id: "div".into(),
            op: MathOp::Div,
            a: Address::holding(1),
            b: Address::holding(2),
            dest: Address::holding(1),
            data_type: NumType::Word,
        },
    ]
}

fn plc(rungs: Vec<Vec<LadderElement>>) -> (Arc<PlcMemory>, Arc<PlcEngine>) {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    eng.load_program(compile(program_of(rungs)).unwrap());
    mem.set_run_state(PlcRunState::Run);
    (mem, eng)
}

fn step(eng: &PlcEngine, n: usize) {
    for _ in 0..n {
        assert!(matches!(eng.scan_step(10), ScanStep::Scanned(_)));
    }
}

#[test]
fn a_program_that_would_stop_the_plc_changes_nothing() {
    let (mem, eng) = plc(vec![vec![timer(1000), coil("q", 0)]]);
    mem.set_discrete(0, true).unwrap();
    mem.set_force(MemArea::Coil, 7, None, 1).unwrap();
    step(&eng, 5);
    let (hash, before) = (mem.program_hash(), mem.snapshot());
    let et = before.timer_et[0];
    assert!(et > 0);
    let bad = compile(program_of(vec![vec![timer(1000), coil("q", 3)], divide()])).unwrap();
    let refused = eng.exchange_program(bad.clone()).unwrap_err();
    assert!(matches!(refused.0, ScanError::DivideByZero));
    let after = mem.snapshot();
    assert_eq!(mem.program_hash(), hash);
    assert_eq!(
        (after.coils, after.timer_et[0]),
        (before.coils, before.timer_et[0])
    );
    assert_eq!(after.scan_count, before.scan_count);
    assert_eq!(mem.run_state(), PlcRunState::Run);
    // The old one goes on where it was.
    step(&eng, 1);
    assert_eq!(mem.snapshot().timer_et[0], et + 10);
    // With a divisor the same program is good, and the timer runs on.
    mem.set_holding(2, 5).unwrap();
    eng.exchange_program(bad).unwrap();
    assert_ne!(mem.program_hash(), hash);
    assert_eq!(
        mem.snapshot().timer_et[0],
        et + 10,
        "the trial counts on a copy"
    );
    step(&eng, 1);
    assert_eq!(mem.snapshot().timer_et[0], et + 20);
}

/// The trial runs on for a while, so an error that comes a few scans later is met as well.
#[test]
fn an_error_of_a_later_scan_is_met() {
    let (mem, eng) = plc(vec![vec![coil("q", 0)]]);
    mem.set_discrete(0, true).unwrap();
    mem.set_cycle_ms(10);
    let mut late = vec![timer(50)];
    late.extend(divide());
    let late = compile(program_of(vec![late])).unwrap();
    assert!(eng.exchange_program(late).is_err());
}

/// Without a run there is nothing to protect: the program is loaded, and RUN will tell.
#[test]
fn a_stopped_plc_takes_every_program() {
    let (mem, eng) = plc(vec![vec![coil("q", 0)]]);
    mem.set_discrete(0, true).unwrap();
    mem.set_run_state(PlcRunState::Stop);
    let bad = compile(program_of(vec![divide()])).unwrap();
    let hash = bad.hash.clone();
    assert!(eng.exchange_program(bad).is_ok());
    assert_eq!(mem.program_hash(), hash);
}

/// With the real thread: values from outside that come during an exchange are not lost, and
/// the run does not end.
#[test]
fn an_exchange_under_the_running_thread() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    mem.set_cycle_ms(5);
    let program = |preset| {
        compile(program_of(vec![vec![
            no("i", 0),
            timer(preset),
            coil("q", 0),
        ]]))
    };
    eng.load_program(program(60_000).unwrap());
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    next_tick(&rx);
    for n in 0..30u16 {
        mem.set_discrete(n, true).unwrap();
        eng.exchange_program(program(60_000 - u32::from(n)).unwrap())
            .unwrap();
        assert!(mem.get_discrete(n).unwrap());
    }
    assert_eq!(mem.run_state(), PlcRunState::Run);
    let bad = compile(program_of(vec![divide()])).unwrap();
    assert!(eng.exchange_program(bad).is_err());
    assert_eq!(mem.run_state(), PlcRunState::Run);
    eng.stop();
}
