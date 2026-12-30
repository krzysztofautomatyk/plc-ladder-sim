//! Outputs are cleared before anybody hears of the stop.

use super::*;

#[test]
fn trace_has_every_scan_and_the_outputs_cleared_by_stop() {
    let (mem, eng) = coil_q0_engine();
    let q0 = crate::plc::trace::TracePoint {
        area: MemArea::Coil,
        index: 0,
        bit: None,
    };
    eng.trace.choose(&mem, vec![q0]).unwrap();
    let (tx, _rx) = channel();
    eng.start(Sink(tx)).unwrap();
    wait_until(|| mem.scan_count() >= 3);
    eng.stop();
    wait_idle(&eng);

    let read = eng.trace.read(0);
    let scans = mem.scan_count() as usize;
    let mut expected = vec![Some(1); scans];
    expected.push(Some(0));
    assert_eq!(read.values, vec![expected]);
    assert_eq!(read.starts, vec![0]);
    assert!(read.ms.is_sorted());

    // A second run follows a break, and STOP outside RUN adds nothing.
    eng.stop();
    assert_eq!(eng.trace.read(0).next, read.next);
    let (tx, _rx) = channel();
    eng.start(Sink(tx)).unwrap();
    wait_until(|| mem.scan_count() as usize > scans);
    eng.stop();
    assert_eq!(eng.trace.read(read.next).starts, vec![0]);
}

#[test]
fn stop_during_scan_clears_outputs() {
    let (mem, eng) = coil_q0_engine();
    let (tx, _rx) = channel();
    // The scan blocks on the program lock: inside the scan, before Q0.
    let program = eng.program.write();
    eng.start(Sink(tx)).unwrap();
    wait_until(|| eng.memory.scan_gate.is_locked());

    let stopper = {
        let eng = Arc::clone(&eng);
        std::thread::spawn(move || eng.stop())
    };
    wait_until(|| eng.stop_flag.load(Ordering::SeqCst));
    // Only holds the window open; no result is awaited with it.
    std::thread::sleep(Duration::from_millis(50));
    drop(program);
    stopper.join().unwrap();
    // Before looking at Q0: a scan running past `stop` must have finished.
    wait_idle(&eng);

    assert_eq!(mem.scan_count(), 1, "the held scan ran to its end");
    assert!(!mem.get_coil(0).unwrap());
    assert_eq!(mem.run_state(), PlcRunState::Stop);
}

#[test]
fn stop_before_scan_takes_the_gate_writes_no_output() {
    let (mem, eng) = coil_q0_engine();
    let (tx, _rx) = channel();
    let gate = eng.memory.scan_gate.lock();
    eng.start(Sink(tx)).unwrap();
    // Lets the scan thread reach the gate; no result is awaited with it.
    std::thread::sleep(Duration::from_millis(50));

    // What `stop` does, with the gate already held by the test.
    eng.stop_flag.store(true, Ordering::SeqCst);
    eng.leave_run(None);
    drop(gate);
    wait_idle(&eng);

    assert!(!mem.get_coil(0).unwrap());
    assert_eq!(mem.scan_count(), 0);
}

#[test]
fn stop_request_alone_prevents_the_next_scan() {
    let (mem, eng) = coil_q0_engine();
    let (tx, _rx) = channel();
    let gate = eng.memory.scan_gate.lock();
    eng.start(Sink(tx)).unwrap();

    // `stop` has set the flag and is still waiting for the gate.
    eng.stop_flag.store(true, Ordering::SeqCst);
    drop(gate);
    wait_idle(&eng);

    assert_eq!(mem.scan_count(), 0);
    assert_eq!(mem.run_state(), PlcRunState::Stop);
    assert!(!mem.get_coil(0).unwrap());
}

/// Stalls the clearing of Q while the engine leaves RUN, and checks that
/// neither the run state nor IR0 shows the new state yet.
fn assert_clears_before_publishing(fault: Option<(u16, String)>, expected: PlcRunState) {
    let (mem, eng) = coil_q0_engine();
    mem.set_run_state(PlcRunState::Run);
    mem.set_coil(0, true).unwrap();
    let coils = mem.hold_coils();

    let leaver = {
        let eng = Arc::clone(&eng);
        std::thread::spawn(move || {
            let _gate = eng.memory.scan_gate.lock();
            eng.leave_run(fault);
        })
    };
    wait_until(|| eng.memory.scan_gate.is_locked());
    // Only gives a wrong order time to publish; no result is awaited with it.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(mem.run_state(), PlcRunState::Run);
    assert_eq!(mem.get_input_reg(0).unwrap(), 1, "IR0 still says RUN");
    drop(coils);
    leaver.join().unwrap();

    assert!(!mem.get_coil(0).unwrap());
    assert_eq!(mem.run_state(), expected);
}

#[test]
fn stop_clears_outputs_before_publishing_the_state() {
    assert_clears_before_publishing(None, PlcRunState::Stop);
}

#[test]
fn fault_clears_outputs_before_publishing_the_state() {
    assert_clears_before_publishing(Some((3, "divide by zero".into())), PlcRunState::Fault);
}

#[test]
fn late_scan_thread_keeps_output_forced_after_stop() {
    let (mem, eng) = coil_q0_engine();
    let (stub, rx, release) = HoldOnTick::new();
    eng.start(stub).unwrap();
    next_tick(&rx);

    eng.stop();
    mem.set_coil(5, true).unwrap();
    release.send(()).unwrap();
    wait_idle(&eng);

    assert!(mem.get_coil(5).unwrap());
}

#[test]
fn stop_sends_final_tick_and_memory() {
    let (mem, eng) = coil_q0_engine();
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    next_tick(&rx);
    wait_until(|| mem.get_coil(0).unwrap());

    eng.stop();
    let events = drain(&rx);

    let [.., Ev::Tick(tick), Ev::Memory(snapshot)] = events.as_slice() else {
        panic!("the last events must be a scan tick and the memory image");
    };
    assert_eq!(tick.run_state, PlcRunState::Stop);
    assert!(tick.active_elements.is_empty());
    assert!(tick.active_rungs.is_empty());
    assert_eq!(tick.fault_code, 0);
    assert_eq!(snapshot.run_state, PlcRunState::Stop);
    assert!(snapshot.coils.iter().all(|c| !c));
}

/// I0 AND (R2 := R0 / R1) with R1 = 0: faults once the test sets I0.
fn gated_division() -> Vec<LadderElement> {
    vec![
        LadderElement::ContactNo {
            id: "gate".into(),
            address: Address::discrete(0),
        },
        LadderElement::Math {
            id: "div".into(),
            op: crate::plc::compiler::MathOp::Div,
            a: Address::holding(0),
            b: Address::holding(1),
            dest: Address::holding(2),
            data_type: NumType::Word,
        },
    ]
}

#[test]
fn fault_clears_every_output_and_keeps_other_areas() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    // The division comes first, so the faulting scan reaches nothing else.
    let program = program_of(vec![
        gated_division(),
        vec![LadderElement::CoilSet {
            id: "set".into(),
            address: Address::coil(1),
        }],
        vec![LadderElement::Ton {
            id: "ton".into(),
            preset_ms: 10,
            timer_index: 0,
            done_address: None,
        }],
        vec![LadderElement::Ctu {
            id: "ctu".into(),
            preset: 1,
            counter_index: 0,
            done_address: None,
            reset_address: None,
        }],
    ]);
    eng.load_program(compile(program).unwrap());
    mem.set_discrete(3, true).unwrap();
    mem.set_memory_bit(4, true).unwrap();
    mem.set_holding(20, 2020).unwrap();
    mem.set_memory_word(5, 505).unwrap();
    mem.set_run_state(PlcRunState::Run);

    let mut state = ScanState::default();
    let mut step = || eng.scan_step(5, &mut state.timers, &mut state.counters, &mut state.edges);
    for _ in 0..3 {
        assert!(matches!(step(), ScanStep::Scanned(_)));
    }
    let last = (COIL_COUNT - 1) as u16;
    mem.set_coil(200, true).unwrap();
    mem.set_coil(last, true).unwrap();
    assert!(mem.get_coil(1).unwrap());
    mem.set_discrete(0, true).unwrap();
    let before = mem.snapshot();
    assert_eq!((before.timer_et[0], before.timer_q[0]), (10, true));
    assert_eq!((before.counter_cv[0], before.counter_q[0]), (1, true));

    assert!(matches!(step(), ScanStep::Faulted(ScanError::DivideByZero)));

    let after = mem.snapshot();
    assert!(after.coils.iter().all(|c| !c));
    assert_eq!(after.discrete_inputs, before.discrete_inputs);
    assert_eq!(after.memory_bits, before.memory_bits);
    assert_eq!(after.holding_registers, before.holding_registers);
    assert_eq!(after.memory_words, before.memory_words);
    assert_eq!(after.timer_et, before.timer_et);
    assert_eq!(after.timer_q, before.timer_q);
    assert_eq!(after.counter_cv, before.counter_cv);
    assert_eq!(after.counter_q, before.counter_q);
    let timer_hr = TIMER_HR_BASE as usize;
    let counter_hr = COUNTER_HR_BASE as usize;
    assert_eq!(after.holding_registers[timer_hr..timer_hr + 2], [10, 1]);
    assert_eq!(after.holding_registers[counter_hr..counter_hr + 2], [1, 1]);
}

#[test]
fn fault_events_carry_cleared_outputs() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let coil = LadderElement::Coil {
        id: "q0".into(),
        address: Address::coil(0),
    };
    let program = program_of(vec![vec![coil], gated_division()]);
    mem.set_cycle_ms(5);
    eng.load_program(compile(program).unwrap());
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    wait_until(|| mem.get_coil(0).unwrap());

    mem.set_discrete(0, true).unwrap();
    let events = drain(&rx);

    let [.., Ev::Tick(tick), Ev::Memory(snapshot), Ev::Fault(fault)] = events.as_slice() else {
        panic!("the last events must be a scan tick, the memory image and the fault");
    };
    for event in [tick, fault] {
        assert_eq!(event.run_state, PlcRunState::Fault);
        assert!(event.active_elements.is_empty());
        assert!(event.active_rungs.is_empty());
        assert_eq!(event.fault_code, 3);
        assert_eq!(event.fault_message, "divide by zero");
    }
    assert_eq!(snapshot.run_state, PlcRunState::Fault);
    assert_eq!(snapshot.fault_code, 3);
    assert!(snapshot.coils.iter().all(|c| !c));
}

#[test]
fn output_forced_after_stop_survives_second_stop_and_run() {
    let (mem, eng) = coil_q0_engine();
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    next_tick(&rx);
    eng.stop();
    wait_idle(&eng);

    mem.set_coil(5, true).unwrap();
    eng.stop();
    assert!(mem.get_coil(5).unwrap(), "STOP while stopped");

    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    let first = next_tick(&rx).scan_count;
    while next_tick(&rx).scan_count < first + 3 {}
    let Ok(Ev::Memory(snapshot)) = rx.recv_timeout(WAIT) else {
        panic!("a scan tick is followed by the memory image");
    };
    assert!(snapshot.coils[5], "forced output in the image sent in RUN");
    assert!(mem.get_coil(5).unwrap(), "forced output in RUN");

    eng.stop();
    assert!(
        !mem.get_coil(5).unwrap(),
        "the next exit from RUN clears it"
    );
    wait_idle(&eng);
}

#[test]
fn stop_after_fault_keeps_fault_and_forced_output() {
    let (mem, eng) = divide_by_zero_engine();
    fault_and_wait(&mem, &eng, 3);
    mem.set_coil(5, true).unwrap();

    eng.stop();

    assert_eq!(mem.run_state(), PlcRunState::Fault);
    assert_eq!(mem.fault_code(), 3);
    assert_eq!(mem.snapshot().fault_message, "divide by zero");
    assert!(mem.get_coil(5).unwrap());
}

#[test]
fn stop_without_program_clears_outputs() {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let empty = compile(program_of(Vec::new())).unwrap();
    for program in [None, Some(empty)] {
        if let Some(program) = program {
            eng.load_program(program);
        }
        let (tx, rx) = channel();
        eng.start(Sink(tx)).unwrap();
        next_tick(&rx);
        mem.set_coil(7, true).unwrap();

        eng.stop();

        assert!(!mem.get_coil(7).unwrap());
        assert_eq!(mem.run_state(), PlcRunState::Stop);
        wait_idle(&eng);
    }
}

/// A force of Q does not outlast the run; the other forces do.
fn assert_run_end_releases_q(program: LadderProgram, end: impl FnOnce(&PlcMemory, &PlcEngine)) {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    mem.set_cycle_ms(5);
    eng.load_program(compile(program).unwrap());
    let told = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let list = Arc::clone(&told);
    eng.on_forces_released(move |forces| list.lock().extend_from_slice(forces));
    mem.set_force(MemArea::Coil, 9, None, 1).unwrap();
    mem.set_force(MemArea::MemoryBit, 3, None, 1).unwrap();
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    next_tick(&rx);
    assert!(mem.get_coil(9).unwrap(), "forced in RUN");

    end(&mem, &eng);
    wait_idle(&eng);

    assert!(!mem.get_coil(9).unwrap());
    assert!(mem.snapshot().coils.iter().all(|c| !c));
    assert!(mem.get_memory_bit(3).unwrap());
    let told = told.lock();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((told[0].area, told[0].index), (MemArea::Coil, 9));

    // Out of RUN the user can force it again.
    mem.set_force(MemArea::Coil, 9, None, 1).unwrap();
    eng.stop();
    assert!(mem.get_coil(9).unwrap());
}

#[test]
fn stop_releases_the_forces_of_outputs() {
    assert_run_end_releases_q(program_of(vec![vec![no("i5", 5)]]), |_, eng| eng.stop());
}

#[test]
fn fault_releases_the_forces_of_outputs() {
    assert_run_end_releases_q(program_of(vec![gated_division()]), |mem, _| {
        mem.set_discrete(0, true).unwrap();
        wait_until(|| mem.run_state() == PlcRunState::Fault);
    });
}
