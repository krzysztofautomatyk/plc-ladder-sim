//! Tests of `engine`.

mod block_state;
mod block_steps;
mod bounds;
mod boxes;
mod exchange;
mod faults;
mod fuzz;
mod malformed;
mod operands;
mod outputs;
mod parallel;
mod pump_network;
mod restart;
mod samples;
mod timing;
mod typed;

use super::*;
use crate::plc::compiler::{
    compile, demo_program, export_bytecode, import_bytecode, Address, BistableOp, EdgeOp,
    LadderElement, LadderProgram, Rung,
};
use crate::plc::memory::{
    COIL_COUNT, COUNTER_INSTANCE_COUNT, DISCRETE_INPUT_COUNT, HOLDING_REGISTER_COUNT,
    INPUT_REGISTER_COUNT, MEMORY_BIT_COUNT, MEMORY_WORD_COUNT, TIMER_INSTANCE_COUNT,
};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};

/// Upper bound for anything the tests wait for on the real scan thread.
const WAIT: Duration = Duration::from_secs(5);

enum Ev {
    Tick(ScanTickEvent),
    Memory(Box<MemorySnapshot>),
    Fault(ScanTickEvent),
}

struct Sink(Sender<Ev>);

impl ScanEvents for Sink {
    fn scan_tick(&self, tick: &ScanTickEvent) {
        let _ = self.0.send(Ev::Tick(tick.clone()));
    }

    fn memory(&self, snapshot: &MemorySnapshot) {
        let _ = self.0.send(Ev::Memory(Box::new(snapshot.clone())));
    }

    fn fault(&self, tick: &ScanTickEvent) {
        let _ = self.0.send(Ev::Fault(tick.clone()));
    }
}

fn next_tick(rx: &Receiver<Ev>) -> ScanTickEvent {
    loop {
        if let Ev::Tick(tick) = rx.recv_timeout(WAIT).expect("tick event") {
            return tick;
        }
    }
}

fn next_fault(rx: &Receiver<Ev>) -> ScanTickEvent {
    loop {
        if let Ev::Fault(tick) = rx.recv_timeout(WAIT).expect("fault event") {
            return tick;
        }
    }
}

fn wait_idle(engine: &PlcEngine) {
    let end = Instant::now() + WAIT;
    while engine.is_running() {
        assert!(Instant::now() < end, "scan thread did not exit");
        std::thread::yield_now();
    }
}

/// One rung: NO contact on I0, then `element`. The element gets power only
/// after the test sets I0, so the engine is observed in RUN first.
fn gated_engine(element: LadderElement) -> (Arc<PlcMemory>, Arc<PlcEngine>) {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let gate = LadderElement::ContactNo {
        id: "gate".into(),
        address: Address::discrete(0),
    };
    let prog = single_rung_program("gated", vec![gate, element]);
    mem.set_cycle_ms(5);
    eng.load_program(compile(prog).unwrap());
    (mem, eng)
}

/// R2 := R0 / R1, with R0 = 10 and R1 = 0.
fn divide_by_zero_engine() -> (Arc<PlcMemory>, Arc<PlcEngine>) {
    let (mem, eng) = gated_engine(LadderElement::Math {
        id: "div".into(),
        op: crate::plc::compiler::MathOp::Div,
        a: Address::holding(0),
        b: Address::holding(1),
        dest: Address::holding(2),
        data_type: NumType::Word,
    });
    mem.set_holding(0, 10).unwrap();
    (mem, eng)
}

/// Start a gated engine with the gate powered and wait until it has faulted
/// and its scan thread has exited.
fn fault_and_wait(mem: &PlcMemory, eng: &Arc<PlcEngine>, code: u16) {
    let (tx, rx) = channel();
    mem.set_discrete(0, true).unwrap();
    eng.start(Sink(tx)).unwrap();
    assert_eq!(next_fault(&rx).fault_code, code);
    wait_idle(eng);
}

/// Poll `ready` until it holds, at most `WAIT`.
fn wait_until(mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while !ready() {
        assert!(Instant::now() < end, "condition not reached");
        std::thread::yield_now();
    }
}

/// One rung: an always powered coil Q0.
fn coil_q0_engine() -> (Arc<PlcMemory>, Arc<PlcEngine>) {
    let (mem, eng) = loaded(vec![LadderElement::Coil {
        id: "q0".into(),
        address: Address::coil(0),
    }]);
    mem.set_cycle_ms(5);
    (mem, eng)
}

/// Like `Sink`, but keeps the scan thread inside the first `scan_tick`
/// until released.
struct HoldOnTick {
    events: Sender<Ev>,
    release: parking_lot::Mutex<Option<Receiver<()>>>,
}
impl HoldOnTick {
    fn new() -> (Self, Receiver<Ev>, Sender<()>) {
        let (events, rx) = channel();
        let (release_tx, release) = channel();
        let stub = Self {
            events,
            release: parking_lot::Mutex::new(Some(release)),
        };
        (stub, rx, release_tx)
    }
}

impl ScanEvents for HoldOnTick {
    fn scan_tick(&self, tick: &ScanTickEvent) {
        let _ = self.events.send(Ev::Tick(tick.clone()));
        let held = self.release.lock().take();
        if let Some(release) = held {
            let _ = release.recv_timeout(WAIT);
        }
    }

    fn memory(&self, snapshot: &MemorySnapshot) {
        let _ = self.events.send(Ev::Memory(Box::new(snapshot.clone())));
    }

    fn fault(&self, tick: &ScanTickEvent) {
        let _ = self.events.send(Ev::Fault(tick.clone()));
    }
}

/// Every event still to come, until the scan thread drops its stub.
fn drain(rx: &Receiver<Ev>) -> Vec<Ev> {
    let mut events = Vec::new();
    loop {
        match rx.recv_timeout(WAIT) {
            Ok(event) => events.push(event),
            Err(RecvTimeoutError::Disconnected) => return events,
            Err(RecvTimeoutError::Timeout) => panic!("event channel did not close"),
        }
    }
}

/// Rungs that are all powered from the left rail unless they hold a gate.
fn program_of(rungs: Vec<Vec<LadderElement>>) -> LadderProgram {
    let mut program = single_rung_program("rungs", Vec::new());
    program.rungs = rungs
        .into_iter()
        .enumerate()
        .map(|(i, elements)| Rung {
            id: format!("r{i}"),
            comment: String::new(),
            enabled: true,
            or_branches: vec![],
            elements,
        })
        .collect();
    program
}

fn run_n(engine: &PlcEngine, n: u32, cycle_ms: u32) {
    let mut timers = HashMap::new();
    let mut counters = HashMap::new();
    let mut edges = HashMap::new();
    for _ in 0..n {
        engine
            .execute_scan(cycle_ms, &mut timers, &mut counters, &mut edges)
            .expect("scan");
    }
}

fn single_rung_program(name: &str, elements: Vec<LadderElement>) -> LadderProgram {
    LadderProgram {
        name: name.into(),
        version: "1".into(),
        description: String::new(),
        metadata: BTreeMap::new(),
        rungs: vec![Rung {
            id: "r0".into(),
            comment: String::new(),
            enabled: true,
            or_branches: vec![],
            elements,
        }],
    }
}

#[derive(Default)]
struct ScanState {
    timers: HashMap<u16, TimerState>,
    counters: HashMap<u16, CounterState>,
    edges: EdgeStates,
}
impl ScanState {
    fn scan(&mut self, engine: &PlcEngine, cycle_ms: u32) {
        engine
            .execute_scan(
                cycle_ms,
                &mut self.timers,
                &mut self.counters,
                &mut self.edges,
            )
            .expect("scan");
    }

    fn scan_n(&mut self, engine: &PlcEngine, n: u32, cycle_ms: u32) {
        for _ in 0..n {
            self.scan(engine, cycle_ms);
        }
    }
}

fn no(id: &str, index: u16) -> LadderElement {
    LadderElement::ContactNo {
        id: id.into(),
        address: Address::discrete(index),
    }
}

fn group(id: &str, branches: Vec<Vec<LadderElement>>) -> LadderElement {
    LadderElement::ParallelGroup {
        id: id.into(),
        branches,
    }
}

fn move_r0_r1() -> LadderElement {
    LadderElement::Move {
        id: "mv".into(),
        source: Address::holding(0),
        dest: Address::holding(1),
        data_type: NumType::Word,
    }
}

fn loaded(elements: Vec<LadderElement>) -> (Arc<PlcMemory>, Arc<PlcEngine>) {
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    eng.load_program(compile(single_rung_program("par", elements)).unwrap());
    (mem, eng)
}

/// Deterministic generator for the fuzz tests (no external RNG).
fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

/// Value in `0..n`, taken from the high bits: the low bits of this LCG have
/// short periods (the lowest one just alternates).
fn pick(state: &mut u64, n: u64) -> u64 {
    (lcg(state) >> 33) % n
}

/// Every memory area with its size and its name in error messages.
const AREAS: [(MemArea, u16, &str); 6] = [
    (MemArea::Coil, COIL_COUNT as u16, "coil"),
    (
        MemArea::Discrete,
        DISCRETE_INPUT_COUNT as u16,
        "discrete_input",
    ),
    (
        MemArea::Holding,
        HOLDING_REGISTER_COUNT as u16,
        "holding_register",
    ),
    (
        MemArea::InputReg,
        INPUT_REGISTER_COUNT as u16,
        "input_register",
    ),
    (MemArea::MemoryBit, MEMORY_BIT_COUNT as u16, "memory_bit"),
    (MemArea::MemoryWord, MEMORY_WORD_COUNT as u16, "memory_word"),
];

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}
