//! Start, stop and start again, also when a thread hangs or never came.

use super::*;

#[test]
fn divide_by_zero_faults_engine() {
    let (mem, eng) = divide_by_zero_engine();
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();

    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);
    assert!(matches!(rx.recv_timeout(WAIT), Ok(Ev::Memory(_))));

    mem.set_discrete(0, true).unwrap();
    let mut before_fault = Vec::new();
    let fault = loop {
        match rx.recv_timeout(WAIT).expect("fault event") {
            Ev::Fault(tick) => break tick,
            other => before_fault.push(other),
        }
    };
    let [.., Ev::Tick(tick), Ev::Memory(snapshot)] = before_fault.as_slice() else {
        panic!("fault event must follow a scan tick and the memory image");
    };
    assert_eq!(snapshot.run_state, PlcRunState::Fault);
    assert_eq!(tick.run_state, PlcRunState::Fault);
    assert_eq!(tick.fault_code, fault.fault_code);
    assert_eq!(fault.fault_code, 3);
    assert_eq!(fault.fault_message, "divide by zero");

    assert_eq!(mem.run_state(), PlcRunState::Fault);
    assert_eq!(mem.fault_code(), 3);
    assert_eq!(mem.snapshot().fault_message, "divide by zero");
    assert_eq!(mem.get_input_reg(0).unwrap(), 2);
    assert_eq!(mem.get_input_reg(5).unwrap(), 3);

    wait_idle(&eng);
    assert_eq!(mem.run_state(), PlcRunState::Fault);
}

/// Thread creation that is refused by the "system".
fn refuse_spawn(_job: ScanJob) -> std::io::Result<()> {
    Err(std::io::Error::other("boom"))
}

#[test]
fn spawn_failure_leaves_engine_stopped_and_restartable() {
    let (mem, eng) = divide_by_zero_engine();
    let (tx, rx) = channel();

    let result = eng.start_with(Sink(tx), refuse_spawn);

    assert!(matches!(result, Err(EngineError::Spawn(msg)) if msg.contains("boom")));
    assert!(!eng.is_running(), "failed start must not look running");
    assert_eq!(mem.run_state(), PlcRunState::Stop);
    assert!(rx.try_recv().is_err(), "no event without a scan thread");

    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);

    eng.stop();
    wait_idle(&eng);
}

#[test]
fn spawn_failure_after_fault_ends_in_stop() {
    let (mem, eng) = divide_by_zero_engine();
    let (tx, rx) = channel();
    mem.set_discrete(0, true).unwrap();
    eng.start(Sink(tx)).unwrap();
    assert_eq!(next_fault(&rx).fault_code, 3);
    wait_idle(&eng);

    let (tx, _rx) = channel();
    let result = eng.start_with(Sink(tx), refuse_spawn);

    assert!(matches!(result, Err(EngineError::Spawn(_))));
    assert_eq!(mem.run_state(), PlcRunState::Stop);
    assert_eq!(mem.fault_code(), 0);
    assert_eq!(mem.snapshot().fault_message, "");
    assert_eq!(mem.get_input_reg(0).unwrap(), 0);
    assert_eq!(mem.get_input_reg(5).unwrap(), 0);
    wait_idle(&eng);
}

#[test]
fn exiting_thread_does_not_overwrite_run_of_the_next_start() {
    let (mem, eng) = divide_by_zero_engine();
    // An exiting scan thread after STOP: the state is set, `running` still held.
    eng.running.store(true, Ordering::SeqCst);

    eng.finish_scan_thread(|| {
        eng.running.store(false, Ordering::SeqCst);
        // The next start arrives as soon as `running` is free.
        let (tx, _rx) = channel();
        eng.start_with(Sink(tx), |_job| Ok(())).unwrap();
    });

    assert_eq!(mem.run_state(), PlcRunState::Run);
}

#[test]
fn start_while_running_is_rejected_without_stopping() {
    let (mem, eng) = divide_by_zero_engine();
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);

    let (other_tx, _other_rx) = channel();
    let result = eng.start(Sink(other_tx));

    assert!(matches!(result, Err(EngineError::AlreadyRunning)));
    assert_eq!(mem.run_state(), PlcRunState::Run);
    let seen = mem.scan_count();
    while next_tick(&rx).scan_count <= seen {}

    eng.stop();
    wait_idle(&eng);
}

/// Like `Sink`, but keeps the scan thread inside `fault` until released, so
/// the thread is still running while the test reacts to the fault event.
struct HoldOnFault {
    pub(super) events: Sender<Ev>,
    pub(super) release: parking_lot::Mutex<Receiver<()>>,
}

impl ScanEvents for HoldOnFault {
    fn scan_tick(&self, tick: &ScanTickEvent) {
        let _ = self.events.send(Ev::Tick(tick.clone()));
    }

    fn memory(&self, snapshot: &MemorySnapshot) {
        let _ = self.events.send(Ev::Memory(Box::new(snapshot.clone())));
    }

    fn fault(&self, tick: &ScanTickEvent) {
        let _ = self.events.send(Ev::Fault(tick.clone()));
        let _ = self.release.lock().recv_timeout(WAIT);
    }
}

/// Divide-by-zero engine that has faulted and whose scan thread is held.
fn held_in_fault() -> (Arc<PlcMemory>, Arc<PlcEngine>, Sender<()>) {
    let (mem, eng) = divide_by_zero_engine();
    let (events, rx) = channel();
    let (release_tx, release) = channel();
    mem.set_discrete(0, true).unwrap();
    eng.start(HoldOnFault {
        events,
        release: parking_lot::Mutex::new(release),
    })
    .unwrap();
    assert_eq!(next_fault(&rx).fault_code, 3);
    (mem, eng, release_tx)
}

#[test]
fn start_right_after_fault_event_returns_to_run() {
    let (mem, eng, release) = held_in_fault();
    mem.set_holding(1, 2).unwrap();

    let (tx, rx) = channel();
    let (entered_tx, entered) = channel();
    let restart = {
        let eng = Arc::clone(&eng);
        // The same sequence as the `start_simulation` command.
        std::thread::spawn(move || {
            entered_tx.send(()).unwrap();
            if eng.is_running() {
                Err(EngineError::AlreadyRunning)
            } else {
                eng.start(Sink(tx))
            }
        })
    };
    // Waiting for the restart thread first keeps a slow thread start from
    // letting the scan thread exit before the restart is attempted. The
    // delay only holds that window open; no result is awaited with it.
    entered.recv_timeout(WAIT).expect("restart thread");
    std::thread::sleep(Duration::from_millis(50));
    release.send(()).unwrap();

    let result = restart.join().unwrap();
    assert!(result.is_ok(), "restart rejected: {result:?}");
    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);
    assert_eq!(mem.fault_code(), 0);

    eng.stop();
    wait_idle(&eng);
}

#[test]
fn start_after_fault_is_rejected_when_thread_hangs() {
    let (mem, eng, release) = held_in_fault();
    mem.set_holding(1, 2).unwrap();

    let (tx, rx) = channel();
    let result = eng.start(Sink(tx));

    assert!(matches!(result, Err(EngineError::AlreadyRunning)));
    assert_eq!(mem.run_state(), PlcRunState::Fault);
    assert_eq!(mem.fault_code(), 3);
    assert!(rx.try_recv().is_err(), "no event for a rejected start");

    release.send(()).unwrap();
    wait_idle(&eng);
}

#[test]
fn is_running_is_false_right_after_stop() {
    let (mem, eng) = coil_q0_engine();
    mem.set_cycle_ms(100);
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    next_tick(&rx);

    eng.stop();

    assert!(!eng.is_running());
}

#[test]
fn start_right_after_stop_returns_to_run() {
    let (mem, eng) = coil_q0_engine();
    let (stub, rx, release) = HoldOnTick::new();
    eng.start(stub).unwrap();
    next_tick(&rx);
    eng.stop();

    let (tx, rx) = channel();
    let (entered_tx, entered) = channel();
    let restart = {
        let eng = Arc::clone(&eng);
        // The same sequence as the `start_simulation` command.
        std::thread::spawn(move || {
            entered_tx.send(()).unwrap();
            if eng.is_running() {
                Err(EngineError::AlreadyRunning)
            } else {
                eng.start(Sink(tx))
            }
        })
    };
    // As after a fault: the delay only holds the window open.
    entered.recv_timeout(WAIT).expect("restart thread");
    std::thread::sleep(Duration::from_millis(50));
    release.send(()).unwrap();

    let result = restart.join().unwrap();
    assert!(result.is_ok(), "restart rejected: {result:?}");
    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);
    assert_eq!(mem.run_state(), PlcRunState::Run);

    eng.stop();
    wait_idle(&eng);
}

#[test]
fn start_after_stop_is_rejected_when_thread_hangs() {
    let (mem, eng) = coil_q0_engine();
    let (stub, rx, release) = HoldOnTick::new();
    eng.start(stub).unwrap();
    next_tick(&rx);
    eng.stop();

    let (tx, rx) = channel();
    let asked = Instant::now();
    let result = eng.start(Sink(tx));

    assert!(matches!(result, Err(EngineError::AlreadyRunning)));
    assert!(
        asked.elapsed() >= Duration::from_millis(500),
        "the start must wait for the exiting thread first"
    );
    assert_eq!(mem.run_state(), PlcRunState::Stop);
    assert!(rx.try_recv().is_err(), "no event for a rejected start");

    release.send(()).unwrap();
    wait_idle(&eng);
}

/// Engine that is in RUN with Q0 set, on behalf of a scan thread that the
/// test has to play itself.
fn run_without_thread() -> (Arc<PlcMemory>, Arc<PlcEngine>) {
    let (mem, eng) = coil_q0_engine();
    let (tx, _rx) = channel();
    eng.start_with(Sink(tx), |_job| Ok(())).unwrap();
    mem.set_coil(0, true).unwrap();
    (mem, eng)
}

fn no_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    Err(std::io::Error::other("boom"))
}

#[test]
fn runtime_build_failure_faults_and_clears_outputs() {
    let (mem, eng) = run_without_thread();
    let (tx, rx) = channel();

    Arc::clone(&eng).run_scan_thread(Sink(tx), no_runtime());

    let events = drain(&rx);
    let [Ev::Tick(tick), Ev::Memory(snapshot), Ev::Fault(fault)] = events.as_slice() else {
        panic!("expected a scan tick, the memory image and the fault");
    };
    for event in [tick, fault] {
        assert_eq!(event.run_state, PlcRunState::Fault);
        assert_eq!(event.fault_code, 100);
        assert_eq!(event.fault_message, "runtime: boom");
    }
    assert_eq!(snapshot.run_state, PlcRunState::Fault);
    assert!(snapshot.coils.iter().all(|c| !c));
    assert!(!mem.get_coil(0).unwrap());
    assert_eq!(mem.get_input_reg(5).unwrap(), 100);

    assert!(!eng.is_running());
    let (tx, rx) = channel();
    eng.start(Sink(tx)).unwrap();
    assert_eq!(next_tick(&rx).run_state, PlcRunState::Run);
    eng.stop();
    wait_idle(&eng);
}

#[test]
fn stop_before_runtime_build_failure_keeps_stop() {
    let (mem, eng) = run_without_thread();
    eng.stop();
    let (tx, rx) = channel();

    Arc::clone(&eng).run_scan_thread(Sink(tx), no_runtime());

    let events = drain(&rx);
    let [Ev::Tick(tick), Ev::Memory(snapshot)] = events.as_slice() else {
        panic!("expected a scan tick and the memory image, without a fault");
    };
    assert_eq!(tick.run_state, PlcRunState::Stop);
    assert_eq!(snapshot.run_state, PlcRunState::Stop);
    assert_eq!(mem.run_state(), PlcRunState::Stop);
    assert_eq!(mem.fault_code(), 0);
    assert!(!eng.is_running());
}

#[test]
fn spawn_failure_keeps_forced_output() {
    let (mem, eng) = coil_q0_engine();
    mem.set_coil(5, true).unwrap();
    let (tx, _rx) = channel();

    let result = eng.start_with(Sink(tx), refuse_spawn);

    assert!(matches!(result, Err(EngineError::Spawn(_))));
    assert!(mem.get_coil(5).unwrap());
}

/// An edge contact that gets another address in RUN does not compare it with the old one.
#[test]
fn edge_contact_with_a_new_address_forgets_the_old_level() {
    let program = |index| {
        compile(single_rung_program(
            "edge",
            vec![
                LadderElement::ContactFalling {
                    id: "n".into(),
                    address: Address::discrete(index),
                },
                LadderElement::CoilSet {
                    id: "q".into(),
                    address: Address::coil(0),
                },
            ],
        ))
        .unwrap()
    };
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    eng.load_program(program(0));
    mem.set_discrete(0, true).unwrap();
    let mut state = ScanState::default();
    state.scan_n(&eng, 2, 20);
    // I1 has always been 0, so nothing falls.
    eng.load_program(program(1));
    state.scan_n(&eng, 2, 20);
    assert!(!mem.get_coil(0).unwrap());
    // At the new address it works as before.
    mem.set_discrete(1, true).unwrap();
    state.scan(&eng, 20);
    mem.set_discrete(1, false).unwrap();
    state.scan(&eng, 20);
    assert!(mem.get_coil(0).unwrap());
}
