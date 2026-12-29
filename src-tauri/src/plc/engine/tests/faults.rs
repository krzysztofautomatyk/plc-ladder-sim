//! A fault stops the engine and says why.

use super::*;

/// Start a gated engine, see it in RUN, then power the gate and check that
/// it ends in FAULT with exactly this code and message.
fn assert_faults_running_engine(mem: &PlcMemory, eng: &Arc<PlcEngine>, code: u16, message: &str) {
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);

    mem.set_discrete(0, true).unwrap();
    let fault = next_fault(&rx);
    assert_eq!(fault.fault_code, code);
    assert_eq!(fault.fault_message, message);

    assert_eq!(mem.run_state(), PlcRunState::Fault);
    assert_eq!(mem.fault_code(), code);
    assert_eq!(mem.snapshot().fault_message, message);
    assert_eq!(mem.get_input_reg(0).unwrap(), 2);
    assert_eq!(mem.get_input_reg(5).unwrap(), code);

    wait_idle(eng);
    assert_eq!(mem.run_state(), PlcRunState::Fault);
}

fn move_r0_to(index: u16) -> LadderElement {
    LadderElement::Move {
        id: "mov".into(),
        source: Address::holding(0),
        dest: Address::holding(index),
        data_type: NumType::Word,
    }
}

#[test]
fn out_of_range_address_faults_engine() {
    // A `Move`, not a coil: a coil touches its address even without power.
    let (mem, eng) = gated_engine(move_r0_to(5000));
    assert_faults_running_engine(
        &mem,
        &eng,
        1,
        "memory error: address out of range in holding_register: 5000",
    );
}

#[test]
fn arithmetic_overflow_faults_engine() {
    let (mem, eng) = gated_engine(LadderElement::Math {
        id: "add".into(),
        op: crate::plc::compiler::MathOp::Add,
        a: Address::holding(0),
        b: Address::holding(1),
        dest: Address::holding(2),
        data_type: NumType::Word,
    });
    mem.set_holding(0, u16::MAX).unwrap();
    mem.set_holding(1, 1).unwrap();
    assert_faults_running_engine(&mem, &eng, 2, "arithmetic overflow");
}

fn assert_fault_cleared(mem: &PlcMemory) {
    assert_eq!(mem.run_state(), PlcRunState::Run);
    assert_eq!(mem.fault_code(), 0);
    assert_eq!(mem.snapshot().fault_message, "");
    assert_eq!(mem.get_input_reg(5).unwrap(), 0);
}

#[test]
fn restart_after_fault_returns_to_run() {
    let (mem, eng) = divide_by_zero_engine();
    mem.set_memory_word(7, 1234).unwrap();
    fault_and_wait(&mem, &eng, 3);
    let scans_at_fault = mem.scan_count();

    mem.set_holding(1, 2).unwrap();
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();

    let first = next_tick(&rx);
    assert_eq!(first.run_state, PlcRunState::Run);
    assert!(first.scan_count > scans_at_fault);
    assert!(next_tick(&rx).scan_count > first.scan_count);
    assert_fault_cleared(&mem);
    assert_eq!(mem.get_holding(2).unwrap(), 5);
    assert_eq!(mem.get_memory_word(7).unwrap(), 1234);

    eng.stop();
    wait_idle(&eng);
}

#[test]
fn restart_after_program_fix_returns_to_run() {
    let (mem, eng) = gated_engine(move_r0_to(5000));
    mem.set_holding(0, 42).unwrap();
    fault_and_wait(&mem, &eng, 1);
    let scans_at_fault = mem.scan_count();

    let gate = LadderElement::ContactNo {
        id: "gate".into(),
        address: Address::discrete(0),
    };
    let fixed = single_rung_program("fixed", vec![gate, move_r0_to(10)]);
    eng.load_program(compile(fixed).unwrap());
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();

    let first = next_tick(&rx);
    assert_eq!(first.run_state, PlcRunState::Run);
    assert!(first.scan_count > scans_at_fault);
    assert_fault_cleared(&mem);
    assert_eq!(mem.get_holding(10).unwrap(), 42);

    eng.stop();
    wait_idle(&eng);
}

#[test]
fn restart_with_cause_present_faults_again() {
    let (mem, eng) = divide_by_zero_engine();
    fault_and_wait(&mem, &eng, 3);

    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();

    let Ok(Ev::Tick(tick)) = rx.recv_timeout(WAIT) else {
        panic!("first event must be a scan tick");
    };
    assert_eq!(tick.run_state, PlcRunState::Fault);
    assert_eq!(next_fault(&rx).fault_code, 3);
    wait_idle(&eng);
    assert_eq!(mem.run_state(), PlcRunState::Fault);
}

#[test]
fn fault_does_not_resume_by_itself() {
    let (mem, eng) = divide_by_zero_engine();
    let (tx, rx) = channel();
    mem.set_discrete(0, true).unwrap();
    eng.start(Sink(tx)).unwrap();
    assert_eq!(next_fault(&rx).fault_code, 3);
    wait_idle(&eng);
    let scans_at_fault = mem.scan_count();

    // Remove the cause and reload the program, but do not press RUN.
    mem.set_holding(1, 2).unwrap();
    eng.load_program(eng.program_snapshot().expect("program"));

    // The stub is dropped with the scan thread, so nothing can scan again.
    assert!(matches!(
        rx.recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected)
    ));
    assert_eq!(mem.run_state(), PlcRunState::Fault);
    assert_eq!(mem.fault_code(), 3);
    assert!(!eng.is_running());
    assert_eq!(mem.scan_count(), scans_at_fault);
}
