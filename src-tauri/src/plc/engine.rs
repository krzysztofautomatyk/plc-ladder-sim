//! =============================================================================
//! PLC Scan Engine — deterministic cyclic execution on a dedicated thread.
//! High thread priority, checked arithmetic, faults → STOP (no panic).
//! Emits live debug events for active element highlighting.
//! =============================================================================

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::compiler::{CmpOp, CompiledProgram, Instruction, MathOp, MemArea};
use super::memory::{MemorySnapshot, PlcMemory, PlcRunState};
#[cfg(test)]
use super::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use super::trace::Trace;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tracing::{error, info, warn};

/// Event payload for frontend live debugging.
#[derive(Debug, Clone, Serialize)]
pub struct ScanTickEvent {
    pub scan_count: u64,
    pub last_scan_us: u64,
    pub cycle_ms: u32,
    pub run_state: PlcRunState,
    /// Element IDs that had TRUE power rail this scan
    pub active_elements: Vec<String>,
    /// Rung IDs that completed with TRUE power
    pub active_rungs: Vec<String>,
    pub fault_code: u16,
    pub fault_message: String,
}

/// Receiver of engine events. The engine does not depend on Tauri through this
/// trait, and tests plug in a stub instead of a running application.
///
/// Implementations are called on the scan thread and must not call
/// `PlcEngine::is_running`: after STOP and after a fault it waits for that very
/// thread to exit.
pub trait ScanEvents: Send + Sync + 'static {
    fn scan_tick(&self, tick: &ScanTickEvent);
    fn memory(&self, snapshot: &MemorySnapshot);
    fn fault(&self, tick: &ScanTickEvent);
}

impl<R: tauri::Runtime> ScanEvents for AppHandle<R> {
    fn scan_tick(&self, tick: &ScanTickEvent) {
        let _ = self.emit("plc://scan-tick", tick);
    }

    fn memory(&self, snapshot: &MemorySnapshot) {
        let _ = self.emit("plc://memory", snapshot);
    }

    fn fault(&self, tick: &ScanTickEvent) {
        let _ = self.emit("plc://fault", tick);
    }
}

/// How long a caller waits, after STOP or a fault, for the scan thread to exit.
const THREAD_EXIT_LIMIT: Duration = Duration::from_millis(500);

/// Most time one scan adds to the timers. The clock of Windows also counts the
/// time the computer was asleep, and without a limit every running timer would
/// be done at once on waking up.
const MAX_TIMER_STEP: Duration = Duration::from_secs(1);

/// Body of the scan thread, handed to whatever creates the thread.
type ScanJob = Box<dyn FnOnce() + Send + 'static>;

/// Internal timer instance state (ET in ms, previous IN, Q).
#[derive(Debug, Clone, Default)]
struct TimerState {
    /// Element id of the block this state belongs to.
    owner: String,
    et_ms: u32,
    prev_in: bool,
    q: bool,
}

/// Counter state: CV + edge detect on CU/CD.
#[derive(Debug, Clone, Default)]
struct CounterState {
    /// Element id of the block this state belongs to.
    owner: String,
    cv: u16,
    prev_cu: bool,
    q: bool,
    /// CTD: true after first load so we don't treat 0 as done incorrectly
    loaded: bool,
}

type BitOperand = (MemArea, u16, Option<u8>);

/// Number, element id and done address of a timer instruction.
fn timer_block(instr: &Instruction) -> Option<(u16, &str, Option<BitOperand>)> {
    match instr {
        Instruction::Ton {
            timer_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Tof {
            timer_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Rto {
            timer_index: index,
            element_id,
            done,
            ..
        } => Some((*index, element_id, *done)),
        _ => None,
    }
}

/// Number, element id and done address of a counter instruction.
fn counter_block(instr: &Instruction) -> Option<(u16, &str, Option<BitOperand>)> {
    match instr {
        Instruction::Ctu {
            counter_index: index,
            element_id,
            done,
            ..
        }
        | Instruction::Ctd {
            counter_index: index,
            element_id,
            done,
            ..
        } => Some((*index, element_id, *done)),
        _ => None,
    }
}

/// Process-image inputs captured once at the beginning of a scan.
#[derive(Debug, Clone)]
struct ScanInputImage {
    discrete_inputs: Vec<bool>,
    input_registers: Vec<u16>,
}

impl ScanInputImage {
    fn capture(memory: &PlcMemory) -> Self {
        let snapshot = memory.snapshot();
        Self {
            discrete_inputs: snapshot.discrete_inputs,
            input_registers: snapshot.input_registers,
        }
    }

    fn discrete(&self, index: u16) -> Result<bool, ScanError> {
        self.discrete_inputs
            .get(index as usize)
            .copied()
            .ok_or_else(|| {
                ScanError::Memory(format!("address out of range in discrete_input: {index}"))
            })
    }

    fn input_reg(&self, index: u16) -> Result<u16, ScanError> {
        self.input_registers
            .get(index as usize)
            .copied()
            .ok_or_else(|| {
                ScanError::Memory(format!("address out of range in input_register: {index}"))
            })
    }
}

/// When the scans of one run are due, and how much time the timers count.
struct ScanClock {
    /// When the current scan was due. The next one is due a cycle later, no
    /// matter how late this one started, so that delays do not add up.
    due: Instant,
    /// Up to when the timers have counted; `None` before the first scan.
    counted_to: Option<Instant>,
}

impl ScanClock {
    fn new(now: Instant) -> Self {
        Self {
            due: now,
            counted_to: None,
        }
    }

    /// Time in ms that the scan starting `now` adds to the timers: the time
    /// since the previous scan, and one cycle in the first scan. Fractions of a
    /// millisecond are left for the next scan.
    fn begin_scan(&mut self, now: Instant, cycle_ms: u32) -> u32 {
        let Some(counted_to) = self.counted_to else {
            self.counted_to = Some(now);
            return cycle_ms;
        };
        let passed = now.saturating_duration_since(counted_to);
        if passed > MAX_TIMER_STEP {
            warn!(
                passed_ms = passed.as_millis(),
                counted_ms = MAX_TIMER_STEP.as_millis(),
                "scan is very late, timers do not count all of the delay"
            );
            self.counted_to = Some(now);
            return MAX_TIMER_STEP.as_millis() as u32;
        }
        let ms = passed.as_millis() as u32;
        self.counted_to = Some(counted_to + Duration::from_millis(u64::from(ms)));
        ms
    }

    /// How long to sleep before the next scan. `None` if it is already due: it
    /// starts at once and the following ones are counted from it, so missed
    /// scans are not made up for.
    fn until_next(&mut self, now: Instant, period: Duration) -> Option<Duration> {
        self.due += period;
        if now < self.due {
            Some(self.due - now)
        } else {
            self.due = now;
            None
        }
    }
}

/// Outcome of one turn of the scan loop.
enum ScanStep {
    Scanned(ScanTickEvent),
    Faulted(ScanError),
    /// RUN is over; the loop ends.
    Stopped,
}

/// Shared engine handle used by Tauri commands.
pub struct PlcEngine {
    memory: Arc<PlcMemory>,
    program: RwLock<Option<CompiledProgram>>,
    running: AtomicBool,
    stop_flag: AtomicBool,
    /// Held for the whole of a scan and for every exit from RUN, so that no
    /// scan writes coils after they were cleared. Lock order: `scan_gate`, then
    /// `program`, then the memory areas. No event is sent while it is held.
    /// Whoever takes it also marks an update of the image (`begin_update`), so
    /// that a reader without the gate can tell a finished scan from a running one.
    scan_gate: Mutex<()>,
    /// Live active element set (last scan)
    last_active: RwLock<HashSet<String>>,
    /// Samples for the time chart. Its lock is taken under `scan_gate`.
    pub trace: Trace,
}

impl PlcEngine {
    pub fn new(memory: Arc<PlcMemory>) -> Arc<Self> {
        Arc::new(Self {
            memory,
            program: RwLock::new(None),
            running: AtomicBool::new(false),
            stop_flag: AtomicBool::new(false),
            scan_gate: Mutex::new(()),
            last_active: RwLock::new(HashSet::new()),
            trace: Trace::default(),
        })
    }

    /// Whether the scan thread is alive. After STOP or a fault it first waits
    /// (bounded by `THREAD_EXIT_LIMIT`) for the thread to exit.
    pub fn is_running(&self) -> bool {
        self.wait_for_exiting_thread();
        self.running.load(Ordering::SeqCst)
    }

    /// A scan thread that was told to stop, or has faulted, only finishes its
    /// cycle, delivers its events and exits, but `running` stays set until
    /// then. Waiting closes the window in which RUN pressed right after STOP or
    /// FAULT would be rejected, and in which the status would still say
    /// running. The limit matters because synchronous commands run on the
    /// application's main thread, which a hung scan thread must not freeze.
    /// `ScanEvents` implementations must not call `is_running` from the scan
    /// thread.
    fn wait_for_exiting_thread(&self) {
        let deadline = Instant::now() + THREAD_EXIT_LIMIT;
        while self.running.load(Ordering::SeqCst)
            && (self.stop_flag.load(Ordering::SeqCst)
                || self.memory.run_state() == PlcRunState::Fault)
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn load_program(&self, program: CompiledProgram) {
        self.memory
            .set_program_meta(program.hash.clone(), program.version.clone());
        *self.program.write() = Some(program);
        info!(
            hash = %self.memory.program_hash(),
            "program loaded into engine"
        );
    }

    pub fn program_snapshot(&self) -> Option<CompiledProgram> {
        self.program.read().clone()
    }

    pub fn last_active_elements(&self) -> Vec<String> {
        self.last_active.read().iter().cloned().collect()
    }

    /// Start scan loop on a high-priority OS thread with its own Tokio runtime.
    pub fn start(self: &Arc<Self>, events: impl ScanEvents) -> Result<(), EngineError> {
        self.start_with(events, |job| {
            std::thread::Builder::new()
                .name("plc-scan-engine".into())
                .spawn(job)
                .map(drop)
        })
    }

    /// `start` with thread creation passed in, so that tests can make it fail.
    fn start_with(
        self: &Arc<Self>,
        events: impl ScanEvents,
        spawn: impl FnOnce(ScanJob) -> std::io::Result<()>,
    ) -> Result<(), EngineError> {
        self.wait_for_exiting_thread();
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(EngineError::AlreadyRunning);
        }
        self.stop_flag.store(false, Ordering::SeqCst);
        {
            let _update = self.memory.begin_update();
            self.memory.clear_fault();
            self.memory.set_run_state(PlcRunState::Run);
        }

        let engine = Arc::clone(self);
        let job: ScanJob = Box::new(move || {
            // Elevate priority best-effort (platform dependent)
            if let Err(e) = set_high_priority() {
                warn!(error = %e, "could not set high thread priority");
            }

            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            engine.run_scan_thread(events, runtime);
        });
        if let Err(e) = spawn(job) {
            error!(error = %e, "failed to spawn engine thread");
            // No scan ran, so Q is left alone: clearing it would drop an output
            // forced while the engine was stopped.
            self.memory.set_run_state(PlcRunState::Stop);
            self.running.store(false, Ordering::SeqCst);
            return Err(EngineError::Spawn(e.to_string()));
        }

        info!("PLC scan engine started");
        Ok(())
    }

    /// Body of the scan thread. The runtime is passed in as built, so that a
    /// test can hand over a failure.
    fn run_scan_thread(
        self: Arc<Self>,
        events: impl ScanEvents,
        runtime: std::io::Result<tokio::runtime::Runtime>,
    ) {
        match runtime {
            Ok(rt) => rt.block_on(Arc::clone(&self).scan_loop(events)),
            Err(e) => {
                error!(error = %e, "failed to build engine runtime");
                {
                    // Through `leave_run`, so an earlier STOP stays a STOP.
                    let _gate = self.scan_gate.lock();
                    let _update = self.memory.begin_update();
                    self.leave_run(Some((100, format!("runtime: {e}"))));
                }
                self.send_final_events(&events);
            }
        }
        self.finish_scan_thread(|| self.running.store(false, Ordering::SeqCst));
        info!("PLC scan engine stopped");
    }

    /// Last step of the scan thread. `release` frees `running`, here and on a
    /// failed spawn always last: from then on another start may set RUN, which
    /// must not be overwritten. It is passed in so that a test can start the
    /// engine again at exactly that moment.
    fn finish_scan_thread(&self, release: impl FnOnce()) {
        {
            let _gate = self.scan_gate.lock();
            let _update = self.memory.begin_update();
            self.leave_run(None);
        }
        release();
    }

    /// Stop scanning. On return all outputs Q are cleared, unless the engine
    /// was not in RUN, in which case nothing changes.
    pub fn stop(&self) {
        // Set before taking the gate: a loop that overruns its cycle takes the
        // gate again at once and would starve STOP if it could not see this.
        self.stop_flag.store(true, Ordering::SeqCst);
        let _gate = self.scan_gate.lock();
        let _update = self.memory.begin_update();
        self.leave_run(None);
    }

    /// Leave RUN, at most once per run: to FAULT with the `fault` code and
    /// message, else to STOP. The caller holds `scan_gate`.
    ///
    /// Q is cleared before the new state is published: a Modbus client that
    /// reads IR0 = STOP and then forces an output must not lose it to a late
    /// clear.
    fn leave_run(&self, fault: Option<(u16, String)>) {
        if self.memory.run_state() != PlcRunState::Run {
            return;
        }
        self.memory.forget_last_scan();
        self.memory.clear_coils();
        match fault {
            Some((code, message)) => self.memory.raise_fault(code, message),
            None => self.memory.set_run_state(PlcRunState::Stop),
        }
        // The chart ends with the outputs cleared, as they are now.
        self.trace.record(&self.memory);
        self.trace.pause();
    }

    /// One scan, or the end of the loop. The stop request and the run state are
    /// checked in the same critical section as the scan itself.
    fn scan_step(
        &self,
        elapsed_ms: u32,
        timers: &mut HashMap<u16, TimerState>,
        counters: &mut HashMap<u16, CounterState>,
        edges: &mut HashMap<String, bool>,
    ) -> ScanStep {
        let _gate = self.scan_gate.lock();
        let _update = self.memory.begin_update();
        if self.stop_flag.load(Ordering::SeqCst) || self.memory.run_state() != PlcRunState::Run {
            // `stop` may still be waiting for the gate.
            self.leave_run(None);
            return ScanStep::Stopped;
        }
        match self.execute_scan(elapsed_ms, timers, counters, edges) {
            Ok(tick) => {
                self.trace.record(&self.memory);
                ScanStep::Scanned(tick)
            }
            Err(e) => {
                self.leave_run(Some((e.code(), e.to_string())));
                ScanStep::Faulted(e)
            }
        }
    }

    /// Tell the listener how the run ended: the state, the process image and,
    /// after a fault, the fault.
    /// Sent by the scan thread, so they arrive after the events of every scan;
    /// events sent by the thread that called `stop` could overtake those.
    fn send_final_events(&self, events: &impl ScanEvents) {
        let snapshot = self.memory.snapshot_ui();
        let tick = ScanTickEvent {
            scan_count: snapshot.scan_count,
            last_scan_us: snapshot.last_scan_us,
            cycle_ms: snapshot.cycle_ms,
            run_state: snapshot.run_state,
            active_elements: Vec::new(),
            active_rungs: Vec::new(),
            fault_code: snapshot.fault_code,
            fault_message: snapshot.fault_message.clone(),
        };
        events.scan_tick(&tick);
        events.memory(&snapshot);
        if snapshot.run_state == PlcRunState::Fault {
            events.fault(&tick);
        }
    }

    async fn scan_loop(self: Arc<Self>, events: impl ScanEvents) {
        let mut timers: HashMap<u16, TimerState> = HashMap::new();
        let mut counters: HashMap<u16, CounterState> = HashMap::new();
        // Previous bit level per edge-contact element id (rising/falling)
        let mut edges: HashMap<String, bool> = HashMap::new();
        let mut clock = ScanClock::new(Instant::now());

        loop {
            let cycle_ms = self.memory.cycle_ms().clamp(5, 100);
            let period = Duration::from_millis(cycle_ms as u64);
            let tick_start = Instant::now();

            let elapsed_ms = clock.begin_scan(tick_start, cycle_ms);

            match self.scan_step(elapsed_ms, &mut timers, &mut counters, &mut edges) {
                ScanStep::Scanned(tick) => {
                    events.scan_tick(&tick);
                    // Canonical UI compact image (covers R40–R42 demo, I/Q 0–127, M/MR head)
                    let snap = self.memory.snapshot_ui();
                    events.memory(&snap);
                }
                ScanStep::Faulted(e) => {
                    error!(error = %e, "scan fault — entering STOP");
                    break;
                }
                ScanStep::Stopped => break,
            }

            let elapsed = tick_start.elapsed();
            if elapsed >= period {
                // Overrun: continue immediately; diagnostic only
                warn!(
                    elapsed_us = elapsed.as_micros(),
                    cycle_ms, "scan cycle overrun"
                );
            }
            if let Some(pause) = clock.until_next(Instant::now(), period) {
                // Not the Tokio timer: on Windows it wakes up only on the ticks
                // of the system timer, 15.6 ms apart, while std uses a
                // high-resolution one. Nothing else runs on this runtime, so
                // blocking its thread is fine.
                std::thread::sleep(pause);
            }
        }

        self.send_final_events(&events);
    }

    /// One pass over the program. `elapsed_ms` is the time the timers count.
    fn execute_scan(
        &self,
        elapsed_ms: u32,
        timers: &mut HashMap<u16, TimerState>,
        counters: &mut HashMap<u16, CounterState>,
        edges: &mut HashMap<String, bool>,
    ) -> Result<ScanTickEvent, ScanError> {
        let start = Instant::now();
        let program = self.program.read();
        let Some(prog) = program.as_ref() else {
            // No program: idle scan still advances counter
            let us = start.elapsed().as_micros() as u64;
            self.memory.increment_scan(us);
            return Ok(ScanTickEvent {
                scan_count: self.memory.scan_count(),
                last_scan_us: us,
                cycle_ms: self.memory.cycle_ms(),
                run_state: self.memory.run_state(),
                active_elements: Vec::new(),
                active_rungs: Vec::new(),
                fault_code: 0,
                fault_message: String::new(),
            });
        };

        self.claim_block_states(prog, timers, counters)?;

        let mut power = true; // each rung starts with left power rail TRUE
        let mut or_accum = false;
        // Stack of (incoming_power, outer_or_accum) for parallel groups. Every branch
        // starts from the power that reached the group, never from the left rail, so
        // a block in a branch is idle when the group is; nesting restores the pair.
        let mut or_stack: Vec<(bool, bool)> = Vec::new();
        let mut active_elements: HashSet<String> = HashSet::new();
        let mut active_rungs: HashSet<String> = HashSet::new();
        let input_image = ScanInputImage::capture(&self.memory);
        let inv_debug: HashMap<usize, String> = prog
            .debug_map
            .iter()
            .map(|(k, v)| (*v, k.clone()))
            .collect();

        for (i, instr) in prog.instructions.iter().enumerate() {
            match instr {
                Instruction::Nop => {
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::OrBegin => {
                    or_stack.push((power, or_accum));
                    or_accum = false;
                }
                Instruction::OrAlt => {
                    or_accum |= power;
                    // Without an OrBegin (corrupt bytecode) stay de-energised.
                    power = or_stack.last().is_some_and(|&(incoming, _)| incoming);
                }
                Instruction::OrEnd => {
                    // Not AND-ed with the incoming power: the branches already carry
                    // it, and a TOF, RTO or counter Q must reach past the group just
                    // as it does in series.
                    power |= or_accum;
                    or_accum = or_stack.pop().is_some_and(|(_, outer)| outer);
                }
                Instruction::LoadNo { area, index, bit } => {
                    let v = self.read_bit(*area, *index, *bit, &input_image)?;
                    power = power && v;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::LoadNc { area, index, bit } => {
                    let v = self.read_bit(*area, *index, *bit, &input_image)?;
                    power = power && !v;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::LoadRising {
                    area,
                    index,
                    bit,
                    element_id,
                } => {
                    let now = self.read_bit(*area, *index, *bit, &input_image)?;
                    let prev = edges.get(element_id).copied().unwrap_or(false);
                    let edge = !prev && now; // 0 → 1
                    edges.insert(element_id.clone(), now);
                    power = power && edge;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::LoadFalling {
                    area,
                    index,
                    bit,
                    element_id,
                } => {
                    let now = self.read_bit(*area, *index, *bit, &input_image)?;
                    let prev = edges.get(element_id).copied().unwrap_or(false);
                    let edge = prev && !now; // 1 → 0
                    edges.insert(element_id.clone(), now);
                    power = power && edge;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::StoreCoil { area, index, bit } => {
                    self.write_bit(*area, *index, *bit, power)?;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::StoreCoilNegated { area, index, bit } => {
                    self.write_bit(*area, *index, *bit, !power)?;
                    if let Some(id) = inv_debug.get(&i) {
                        if power {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::StoreSet { area, index, bit } => {
                    // SET (latch): force 1 while powered; hold previous value when power drops
                    if power {
                        self.write_bit(*area, *index, *bit, true)?;
                    }
                    // Highlight whenever the bit is latched OR power is present this scan
                    let latched = self.read_bit_live(*area, *index, *bit)?;
                    if let Some(id) = inv_debug.get(&i) {
                        if power || latched {
                            active_elements.insert(id.clone());
                        }
                    }
                    // Power rail continues with current power (does not follow latched bit)
                }
                Instruction::StoreReset { area, index, bit } => {
                    // RESET (unlatch): force 0 while powered
                    if power {
                        self.write_bit(*area, *index, *bit, false)?;
                        if let Some(id) = inv_debug.get(&i) {
                            active_elements.insert(id.clone());
                        }
                    }
                }
                Instruction::Ton {
                    preset_ms,
                    timer_index,
                    done,
                    element_id,
                } => {
                    let st = timers.entry(*timer_index).or_default();
                    if power {
                        st.et_ms = st.et_ms.saturating_add(elapsed_ms);
                        if st.et_ms >= *preset_ms {
                            st.et_ms = *preset_ms;
                            st.q = true;
                        }
                    } else {
                        st.et_ms = 0;
                        st.q = false;
                    }
                    st.prev_in = power;
                    self.write_timer_regs(*timer_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Tof {
                    preset_ms,
                    timer_index,
                    done,
                    element_id,
                } => {
                    let st = timers.entry(*timer_index).or_default();
                    if power {
                        st.et_ms = 0;
                        st.q = true;
                    } else if st.prev_in || st.q {
                        st.et_ms = st.et_ms.saturating_add(elapsed_ms);
                        if st.et_ms >= *preset_ms {
                            st.et_ms = *preset_ms;
                            st.q = false;
                        } else {
                            st.q = true;
                        }
                    }
                    st.prev_in = power;
                    self.write_timer_regs(*timer_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Rto {
                    preset_ms,
                    timer_index,
                    done,
                    reset,
                    element_id,
                } => {
                    let st = timers.entry(*timer_index).or_default();
                    let rst = if let Some((a, idx, bit)) = reset {
                        self.read_bit(*a, *idx, *bit, &input_image)?
                    } else {
                        false
                    };
                    if rst {
                        st.et_ms = 0;
                        st.q = false;
                    } else if power {
                        // retentive: accumulate only while IN; hold ET when IN false
                        st.et_ms = st.et_ms.saturating_add(elapsed_ms);
                        if st.et_ms >= *preset_ms {
                            st.et_ms = *preset_ms;
                            st.q = true;
                        }
                    }
                    st.prev_in = power;
                    self.write_timer_regs(*timer_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Ctu {
                    preset,
                    counter_index,
                    done,
                    reset,
                    element_id,
                } => {
                    let st = counters.entry(*counter_index).or_default();
                    let reset_active = if let Some((a, idx, bit)) = reset {
                        self.read_bit(*a, *idx, *bit, &input_image)?
                    } else {
                        false
                    };
                    if reset_active {
                        st.cv = 0;
                        st.q = false;
                    } else if power && !st.prev_cu {
                        st.cv = st.cv.saturating_add(1);
                        if st.cv >= *preset {
                            st.q = true;
                        }
                    }
                    st.prev_cu = power;
                    self.write_counter_regs(*counter_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Ctd {
                    preset,
                    counter_index,
                    done,
                    load,
                    element_id,
                } => {
                    let st = counters.entry(*counter_index).or_default();
                    let load_active = if let Some((a, idx, bit)) = load {
                        self.read_bit(*a, *idx, *bit, &input_image)?
                    } else {
                        false
                    };
                    if load_active {
                        st.cv = *preset;
                        st.loaded = true;
                        st.q = false;
                    } else if power && !st.prev_cu && st.loaded {
                        st.cv = st.cv.saturating_sub(1);
                        if st.cv == 0 {
                            st.q = true;
                        }
                    }
                    st.prev_cu = power;
                    self.write_counter_regs(*counter_index, st)?;
                    if let Some((a, idx, bit)) = done {
                        self.write_bit(*a, *idx, *bit, st.q)?;
                    }
                    power = st.q;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Math {
                    op,
                    a,
                    b,
                    dest,
                    element_id,
                } => {
                    if power {
                        let va = self.read_word(a.0, a.1, &input_image)?;
                        let vb = self.read_word(b.0, b.1, &input_image)?;
                        let result = match op {
                            MathOp::Add => {
                                va.checked_add(vb).ok_or(ScanError::ArithmeticOverflow)?
                            }
                            MathOp::Sub => {
                                va.checked_sub(vb).ok_or(ScanError::ArithmeticOverflow)?
                            }
                            MathOp::Mul => {
                                va.checked_mul(vb).ok_or(ScanError::ArithmeticOverflow)?
                            }
                            MathOp::Div => {
                                if vb == 0 {
                                    return Err(ScanError::DivideByZero);
                                }
                                va / vb
                            }
                        };
                        self.write_word(dest.0, dest.1, result)?;
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Move {
                    source,
                    dest,
                    element_id,
                } => {
                    if power {
                        let v = self.read_word(source.0, source.1, &input_image)?;
                        self.write_word(dest.0, dest.1, v)?;
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::Compare {
                    op,
                    a,
                    b,
                    element_id,
                } => {
                    let va = self.read_word(a.0, a.1, &input_image)?;
                    let vb = self.read_word(b.0, b.1, &input_image)?;
                    let ok = match op {
                        CmpOp::Eq => va == vb,
                        CmpOp::Ne => va != vb,
                        CmpOp::Gt => va > vb,
                        CmpOp::Ge => va >= vb,
                        CmpOp::Lt => va < vb,
                        CmpOp::Le => va <= vb,
                    };
                    power = power && ok;
                    if power {
                        active_elements.insert(element_id.clone());
                    }
                }
                Instruction::EndRung { rung_id } => {
                    if power {
                        active_rungs.insert(rung_id.clone());
                    }
                    power = true;
                    or_accum = false;
                    or_stack.clear();
                }
            }
        }

        let us = start.elapsed().as_micros() as u64;
        self.memory.increment_scan(us);
        *self.last_active.write() = active_elements.clone();

        Ok(ScanTickEvent {
            scan_count: self.memory.scan_count(),
            last_scan_us: us,
            cycle_ms: self.memory.cycle_ms(),
            run_state: self.memory.run_state(),
            active_elements: active_elements.into_iter().collect(),
            active_rungs: active_rungs.into_iter().collect(),
            fault_code: 0,
            fault_message: String::new(),
        })
    }

    /// Start every timer and counter that has no state of its own from zero: all
    /// of them in the first scan of a run, and in RUN those of a newly loaded
    /// program. Editing a block keeps its id, and so its state; a block that was
    /// removed or got another number loses it. Done before the first instruction,
    /// because a contact ahead of the block would still read the old done bit,
    /// in the T/C image or at the done address.
    fn claim_block_states(
        &self,
        program: &CompiledProgram,
        timers: &mut HashMap<u16, TimerState>,
        counters: &mut HashMap<u16, CounterState>,
    ) -> Result<(), ScanError> {
        let (mut timers_used, mut counters_used) = (0, 0);
        for instr in &program.instructions {
            if let Some((index, element_id, done)) = timer_block(instr) {
                timers_used += 1;
                if timers.get(&index).is_none_or(|st| st.owner != element_id) {
                    let st = TimerState {
                        owner: element_id.to_owned(),
                        ..Default::default()
                    };
                    self.write_timer_regs(index, &st)?;
                    self.clear_done(done)?;
                    timers.insert(index, st);
                }
            } else if let Some((index, element_id, done)) = counter_block(instr) {
                counters_used += 1;
                if counters.get(&index).is_none_or(|st| st.owner != element_id) {
                    let st = CounterState {
                        owner: element_id.to_owned(),
                        ..Default::default()
                    };
                    self.write_counter_regs(index, &st)?;
                    self.clear_done(done)?;
                    counters.insert(index, st);
                }
            }
        }
        // Every number in use has an entry now, so more entries means leftovers.
        if timers.len() > timers_used {
            let blocks = || program.instructions.iter().filter_map(timer_block);
            timers.retain(|number, _| blocks().any(|(index, ..)| index == *number));
        }
        if counters.len() > counters_used {
            let blocks = || program.instructions.iter().filter_map(counter_block);
            counters.retain(|number, _| blocks().any(|(index, ..)| index == *number));
        }
        Ok(())
    }

    fn clear_done(&self, done: Option<BitOperand>) -> Result<(), ScanError> {
        match done {
            Some((area, index, bit)) => self.write_bit(area, index, bit, false),
            None => Ok(()),
        }
    }

    fn write_timer_regs(&self, timer_index: u16, st: &TimerState) -> Result<(), ScanError> {
        // UI image + holding bank R2048+ (TV / T done bit for MOVE/contacts).
        self.memory
            .set_timer_image(timer_index, st.et_ms.min(u16::MAX as u32) as u16, st.q)
            .map_err(|e| ScanError::Memory(e.to_string()))
    }

    fn write_counter_regs(&self, counter_index: u16, st: &CounterState) -> Result<(), ScanError> {
        // UI image + holding bank R3072+ (CV / C done bit for MOVE/contacts).
        self.memory
            .set_counter_image(counter_index, st.cv, st.q)
            .map_err(|e| ScanError::Memory(e.to_string()))
    }

    fn read_bit(
        &self,
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        input_image: &ScanInputImage,
    ) -> Result<bool, ScanError> {
        match area {
            MemArea::Discrete => input_image.discrete(index),
            MemArea::InputReg => {
                let v = input_image.input_reg(index)?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::Coil | MemArea::Holding | MemArea::MemoryBit | MemArea::MemoryWord => {
                self.read_bit_live(area, index, bit)
            }
            MemArea::Constant => Err(ScanError::Memory("a constant is not in the memory".into())),
        }
    }

    fn read_bit_live(&self, area: MemArea, index: u16, bit: Option<u8>) -> Result<bool, ScanError> {
        match area {
            MemArea::Coil => self
                .memory
                .get_coil(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Discrete => self
                .memory
                .get_discrete(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Holding => {
                let v = self
                    .memory
                    .get_holding(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::InputReg => {
                let v = self
                    .memory
                    .get_input_reg(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::MemoryBit => self
                .memory
                .get_memory_bit(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryWord => {
                let v = self
                    .memory
                    .get_memory_word(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(match bit {
                    Some(b) => (v >> (b.min(15))) & 1 == 1,
                    None => v != 0,
                })
            }
            MemArea::Constant => Err(ScanError::Memory("a constant is not in the memory".into())),
        }
    }

    fn write_bit(
        &self,
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        value: bool,
    ) -> Result<(), ScanError> {
        match area {
            MemArea::Coil => self
                .memory
                .set_coil(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Discrete => self
                .memory
                .set_discrete(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Holding => {
                if let Some(b) = bit {
                    let b = b.min(15);
                    let cur = self
                        .memory
                        .get_holding(index)
                        .map_err(|e| ScanError::Memory(e.to_string()))?;
                    let mask = 1u16 << b;
                    let next = if value { cur | mask } else { cur & !mask };
                    self.memory
                        .set_holding(index, next)
                        .map_err(|e| ScanError::Memory(e.to_string()))
                } else {
                    self.memory
                        .set_holding(index, if value { 1 } else { 0 })
                        .map_err(|e| ScanError::Memory(e.to_string()))
                }
            }
            MemArea::InputReg => {
                if let Some(b) = bit {
                    let b = b.min(15);
                    let cur = self
                        .memory
                        .get_input_reg(index)
                        .map_err(|e| ScanError::Memory(e.to_string()))?;
                    let mask = 1u16 << b;
                    let next = if value { cur | mask } else { cur & !mask };
                    self.memory
                        .set_input_reg(index, next)
                        .map_err(|e| ScanError::Memory(e.to_string()))
                } else {
                    self.memory
                        .set_input_reg(index, if value { 1 } else { 0 })
                        .map_err(|e| ScanError::Memory(e.to_string()))
                }
            }
            MemArea::MemoryBit => self
                .memory
                .set_memory_bit(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryWord => {
                if let Some(b) = bit {
                    let b = b.min(15);
                    let cur = self
                        .memory
                        .get_memory_word(index)
                        .map_err(|e| ScanError::Memory(e.to_string()))?;
                    let mask = 1u16 << b;
                    let next = if value { cur | mask } else { cur & !mask };
                    self.memory
                        .set_memory_word(index, next)
                        .map_err(|e| ScanError::Memory(e.to_string()))
                } else {
                    self.memory
                        .set_memory_word(index, if value { 1 } else { 0 })
                        .map_err(|e| ScanError::Memory(e.to_string()))
                }
            }
            MemArea::Constant => Err(ScanError::Memory("a constant is not in the memory".into())),
        }
    }

    fn read_word(
        &self,
        area: MemArea,
        index: u16,
        input_image: &ScanInputImage,
    ) -> Result<u16, ScanError> {
        match area {
            MemArea::Holding => self
                .memory
                .get_holding(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::InputReg => input_image.input_reg(index),
            MemArea::Coil => {
                let b = self
                    .memory
                    .get_coil(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(if b { 1 } else { 0 })
            }
            MemArea::Discrete => {
                let b = input_image.discrete(index)?;
                Ok(if b { 1 } else { 0 })
            }
            MemArea::MemoryWord => self
                .memory
                .get_memory_word(index)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryBit => {
                let b = self
                    .memory
                    .get_memory_bit(index)
                    .map_err(|e| ScanError::Memory(e.to_string()))?;
                Ok(if b { 1 } else { 0 })
            }
            MemArea::Constant => Ok(index),
        }
    }

    fn write_word(&self, area: MemArea, index: u16, value: u16) -> Result<(), ScanError> {
        match area {
            MemArea::Holding => self
                .memory
                .set_holding(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::InputReg => self
                .memory
                .set_input_reg(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Coil => self
                .memory
                .set_coil(index, value != 0)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Discrete => self
                .memory
                .set_discrete(index, value != 0)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryWord => self
                .memory
                .set_memory_word(index, value)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::MemoryBit => self
                .memory
                .set_memory_bit(index, value != 0)
                .map_err(|e| ScanError::Memory(e.to_string())),
            MemArea::Constant => Err(ScanError::Memory("a constant is not in the memory".into())),
        }
    }
}

/// A program that runs on a process image of its own, scan by scan and without a
/// clock: the caller says how much time each scan adds. It shares nothing with
/// the engine of the application.
pub struct OfflineRun {
    engine: Arc<PlcEngine>,
    timers: HashMap<u16, TimerState>,
    counters: HashMap<u16, CounterState>,
    edges: HashMap<String, bool>,
}

impl OfflineRun {
    pub fn new(program: CompiledProgram) -> Self {
        let engine = PlcEngine::new(PlcMemory::new().into_arc());
        *engine.program.write() = Some(program);
        engine.memory.set_run_state(PlcRunState::Run);
        Self {
            engine,
            timers: HashMap::new(),
            counters: HashMap::new(),
            edges: HashMap::new(),
        }
    }

    pub fn memory(&self) -> &PlcMemory {
        &self.engine.memory
    }

    /// Sets a value from outside, as a hand on a switch does. An address outside
    /// the memory changes nothing.
    pub fn put(&self, area: MemArea, index: u16, value: u16) {
        let _ = self.engine.write_word(area, index, value);
    }

    pub fn scan(&mut self, elapsed_ms: u32) -> Result<(), ScanError> {
        self.engine
            .execute_scan(
                elapsed_ms,
                &mut self.timers,
                &mut self.counters,
                &mut self.edges,
            )
            .map(drop)
    }
}

fn set_high_priority() -> Result<(), String> {
    use thread_priority::{set_current_thread_priority, ThreadPriority};
    set_current_thread_priority(ThreadPriority::Max).map_err(|e| format!("{e:?}"))
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("engine already running")]
    AlreadyRunning,
    #[error("failed to spawn engine thread: {0}")]
    Spawn(String),
}

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("memory error: {0}")]
    Memory(String),
    #[error("arithmetic overflow")]
    ArithmeticOverflow,
    #[error("divide by zero")]
    DivideByZero,
}

impl ScanError {
    pub fn code(&self) -> u16 {
        match self {
            ScanError::Memory(_) => 1,
            ScanError::ArithmeticOverflow => 2,
            ScanError::DivideByZero => 3,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::plc::compiler::{
        compile, demo_program, export_bytecode, import_bytecode, Address, LadderElement,
        LadderProgram, Rung,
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
        });
        mem.set_holding(0, 10).unwrap();
        (mem, eng)
    }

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
        events: Sender<Ev>,
        release: parking_lot::Mutex<Receiver<()>>,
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

    /// Start a gated engine, see it in RUN, then power the gate and check that
    /// it ends in FAULT with exactly this code and message.
    fn assert_faults_running_engine(
        mem: &PlcMemory,
        eng: &Arc<PlcEngine>,
        code: u16,
        message: &str,
    ) {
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
        });
        mem.set_holding(0, u16::MAX).unwrap();
        mem.set_holding(1, 1).unwrap();
        assert_faults_running_engine(&mem, &eng, 2, "arithmetic overflow");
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

    /// Poll `ready` until it holds, at most `WAIT`.
    fn wait_until(mut ready: impl FnMut() -> bool) {
        let end = Instant::now() + WAIT;
        while !ready() {
            assert!(Instant::now() < end, "condition not reached");
            std::thread::yield_now();
        }
    }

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

    /// One rung: an always powered coil Q0.
    fn coil_q0_engine() -> (Arc<PlcMemory>, Arc<PlcEngine>) {
        let (mem, eng) = loaded(vec![LadderElement::Coil {
            id: "q0".into(),
            address: Address::coil(0),
        }]);
        mem.set_cycle_ms(5);
        (mem, eng)
    }

    #[test]
    fn stop_during_scan_clears_outputs() {
        let (mem, eng) = coil_q0_engine();
        let (tx, _rx) = channel();
        // The scan blocks on the program lock: inside the scan, before Q0.
        let program = eng.program.write();
        eng.start(Sink(tx)).unwrap();
        wait_until(|| eng.scan_gate.is_locked());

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
        let gate = eng.scan_gate.lock();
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
        let gate = eng.scan_gate.lock();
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
                let _gate = eng.scan_gate.lock();
                eng.leave_run(fault);
            })
        };
        wait_until(|| eng.scan_gate.is_locked());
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
        let mut step =
            || eng.scan_step(5, &mut state.timers, &mut state.counters, &mut state.edges);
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
        edges: HashMap<String, bool>,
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
                },
                dest: Address::holding(7),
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
                },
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
        for _ in 0..3 {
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
        scan.scan_n(&eng, 2, 20);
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
        scan.scan_n(&eng, 2, 20);
        assert_eq!(mem.get_holding(TIMER_HR_BASE).unwrap(), 40);
        eng.load_program(timer(1));
        scan.scan(&eng, 20);
        eng.load_program(timer(0));
        scan.scan(&eng, 20);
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
            scan.scan_n(&eng, 3, 20);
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
        scan.scan_n(&eng, 2, 20);
        assert!(mem.get_coil(0).unwrap());

        eng.load_program(timer("new"));
        scan.scan(&eng, 20);
        assert!(!mem.get_coil(0).unwrap());
        assert_eq!(mem.get_holding(TIMER_HR_BASE).unwrap(), 20);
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
                            address: Address::discrete(1),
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
        eng.load_program(compile(prog).unwrap());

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
        }
    }

    fn loaded(elements: Vec<LadderElement>) -> (Arc<PlcMemory>, Arc<PlcEngine>) {
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        eng.load_program(compile(single_rung_program("par", elements)).unwrap());
        (mem, eng)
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
        s.scan(&eng, 20);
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
        s.scan_n(&eng, 2, 20);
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
        s.scan_n(&eng, 2, 20);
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

    const KIND_COUNT: usize = 18;

    const KIND_NAMES: [&str; KIND_COUNT] = [
        "ContactNo",
        "ContactNc",
        "ContactRising",
        "ContactFalling",
        "Coil",
        "CoilNegated",
        "CoilSet",
        "CoilReset",
        "Ton",
        "Tof",
        "Rto",
        "Ctu",
        "Ctd",
        "Math",
        "Move",
        "Compare",
        "Wire",
        "ParallelGroup",
    ];

    /// Dense index of the element kind. No `_` arm on purpose: a new variant
    /// must not compile until the fuzz test knows about it.
    fn kind_index(element: &LadderElement) -> usize {
        match element {
            LadderElement::ContactNo { .. } => 0,
            LadderElement::ContactNc { .. } => 1,
            LadderElement::ContactRising { .. } => 2,
            LadderElement::ContactFalling { .. } => 3,
            LadderElement::Coil { .. } => 4,
            LadderElement::CoilNegated { .. } => 5,
            LadderElement::CoilSet { .. } => 6,
            LadderElement::CoilReset { .. } => 7,
            LadderElement::Ton { .. } => 8,
            LadderElement::Tof { .. } => 9,
            LadderElement::Rto { .. } => 10,
            LadderElement::Ctu { .. } => 11,
            LadderElement::Ctd { .. } => 12,
            LadderElement::Math { .. } => 13,
            LadderElement::Move { .. } => 14,
            LadderElement::Compare { .. } => 15,
            LadderElement::Wire { .. } => 16,
            LadderElement::ParallelGroup { .. } => 17,
        }
    }

    /// Random program generator. The fields below `state` describe the program
    /// generated last.
    #[derive(Default)]
    struct Fuzz {
        state: u64,
        /// The program may use addresses and indices at and past the bounds.
        edge: bool,
        /// Kind of every element, by element ID.
        kinds: HashMap<String, usize>,
        /// A parallel group sits inside another one.
        nested_group: bool,
        /// Instance numbers taken by timers and by counters.
        timers: HashSet<u16>,
        counters: HashSet<u16>,
    }

    /// `number`, or the next one that no element of the program has taken.
    /// Wraps, because edge programs draw `u16::MAX`.
    fn free_number(used: &mut HashSet<u16>, mut number: u16) -> u16 {
        while !used.insert(number) {
            number = number.wrapping_add(1);
        }
        number
    }

    impl Fuzz {
        fn pick(&mut self, n: u64) -> u64 {
            pick(&mut self.state, n)
        }

        /// Indices stay in 0..8 so that elements affect each other. Only edge
        /// programs reach a bound, and rarely: the first range error ends the
        /// scan, so the elements after it would not run.
        fn index(&mut self, count: u16) -> u16 {
            if self.edge && self.pick(8) == 0 {
                match self.pick(3) {
                    0 => count - 1,
                    1 => count,
                    _ => u16::MAX,
                }
            } else {
                self.pick(8) as u16
            }
        }

        fn timer_index(&mut self) -> u16 {
            let number = self.index(TIMER_INSTANCE_COUNT as u16);
            free_number(&mut self.timers, number)
        }

        fn counter_index(&mut self) -> u16 {
            let number = self.index(COUNTER_INSTANCE_COUNT as u16);
            free_number(&mut self.counters, number)
        }

        fn address(&mut self) -> Address {
            let (area, count, _) = AREAS[self.pick(AREAS.len() as u64) as usize];
            let index = self.index(count);
            // Absent, or 0..=20: the engine clamps anything above 15.
            let bit = if self.pick(2) == 0 {
                Some(self.pick(21) as u8)
            } else {
                None
            };
            Address { area, index, bit }
        }

        /// Operand of MOVE, MATH or CMP, where a bit number is a compile error.
        fn word_address(&mut self) -> Address {
            Address {
                bit: None,
                ..self.address()
            }
        }

        fn optional_address(&mut self) -> Option<Address> {
            if self.pick(2) == 0 {
                Some(self.address())
            } else {
                None
            }
        }

        fn word(&mut self) -> u16 {
            match self.pick(4) {
                0 => 0,
                1 => 1,
                2 => u16::MAX,
                _ => self.pick(65_536) as u16,
            }
        }

        /// Mostly short, including 0, so that timers finish within a few scans.
        fn preset_ms(&mut self) -> u32 {
            match self.pick(4) {
                0 => 0,
                1 => 20,
                2 => 60,
                _ => self.pick(5000) as u32,
            }
        }

        fn preset(&mut self) -> u16 {
            match self.pick(4) {
                0 => 0,
                1 => 1,
                2 => 2,
                _ => self.pick(50) as u16,
            }
        }

        fn element(&mut self, depth: u32) -> LadderElement {
            // Unique: `debug_map` and the edge memory are keyed by element ID.
            let id = format!("e{}", self.kinds.len());
            self.kinds.insert(id.clone(), 0);
            // Groups nest at most two deep. `ParallelGroup` is the last kind,
            // so at the bottom it is left out of the draw.
            let choices = if depth < 2 {
                KIND_COUNT
            } else {
                KIND_COUNT - 1
            };
            let element = match self.pick(choices as u64) {
                0 => LadderElement::ContactNo {
                    id: id.clone(),
                    address: self.address(),
                },
                1 => LadderElement::ContactNc {
                    id: id.clone(),
                    address: self.address(),
                },
                2 => LadderElement::ContactRising {
                    id: id.clone(),
                    address: self.address(),
                },
                3 => LadderElement::ContactFalling {
                    id: id.clone(),
                    address: self.address(),
                },
                4 => LadderElement::Coil {
                    id: id.clone(),
                    address: self.address(),
                },
                5 => LadderElement::CoilNegated {
                    id: id.clone(),
                    address: self.address(),
                },
                6 => LadderElement::CoilSet {
                    id: id.clone(),
                    address: self.address(),
                },
                7 => LadderElement::CoilReset {
                    id: id.clone(),
                    address: self.address(),
                },
                8 => LadderElement::Ton {
                    id: id.clone(),
                    preset_ms: self.preset_ms(),
                    timer_index: self.timer_index(),
                    done_address: self.optional_address(),
                },
                9 => LadderElement::Tof {
                    id: id.clone(),
                    preset_ms: self.preset_ms(),
                    timer_index: self.timer_index(),
                    done_address: self.optional_address(),
                },
                10 => LadderElement::Rto {
                    id: id.clone(),
                    preset_ms: self.preset_ms(),
                    timer_index: self.timer_index(),
                    done_address: self.optional_address(),
                    reset_address: self.optional_address(),
                },
                11 => LadderElement::Ctu {
                    id: id.clone(),
                    preset: self.preset(),
                    counter_index: self.counter_index(),
                    done_address: self.optional_address(),
                    reset_address: self.optional_address(),
                },
                12 => LadderElement::Ctd {
                    id: id.clone(),
                    preset: self.preset(),
                    counter_index: self.counter_index(),
                    done_address: self.optional_address(),
                    load_address: self.optional_address(),
                },
                13 => LadderElement::Math {
                    id: id.clone(),
                    op: match self.pick(4) {
                        0 => MathOp::Add,
                        1 => MathOp::Sub,
                        2 => MathOp::Mul,
                        _ => MathOp::Div,
                    },
                    a: self.word_address(),
                    b: self.word_address(),
                    dest: self.word_address(),
                },
                14 => LadderElement::Move {
                    id: id.clone(),
                    source: self.word_address(),
                    dest: self.word_address(),
                },
                15 => LadderElement::Compare {
                    id: id.clone(),
                    op: match self.pick(6) {
                        0 => CmpOp::Eq,
                        1 => CmpOp::Ne,
                        2 => CmpOp::Gt,
                        3 => CmpOp::Ge,
                        4 => CmpOp::Lt,
                        _ => CmpOp::Le,
                    },
                    a: self.word_address(),
                    b: self.word_address(),
                },
                16 => LadderElement::Wire { id: id.clone() },
                _ => {
                    self.nested_group |= depth > 0;
                    let count = 1 + self.pick(3);
                    LadderElement::ParallelGroup {
                        id: id.clone(),
                        branches: (0..count).map(|_| self.series(3, depth + 1)).collect(),
                    }
                }
            };
            self.kinds.insert(id, kind_index(&element));
            element
        }

        /// 1..=max elements in series.
        fn series(&mut self, max: u64, depth: u32) -> Vec<LadderElement> {
            let count = 1 + self.pick(max);
            (0..count).map(|_| self.element(depth)).collect()
        }

        /// One rung with 0..=3 OR branches and 1..=6 series elements. About
        /// every fourth program is an edge program.
        fn program(&mut self) -> LadderProgram {
            self.edge = self.pick(4) == 0;
            self.kinds.clear();
            self.nested_group = false;
            self.timers.clear();
            self.counters.clear();
            let or_count = self.pick(4);
            let or_branches = (0..or_count).map(|_| self.series(3, 0)).collect();
            let mut program = single_rung_program("fuzz", self.series(6, 0));
            program.rungs[0].or_branches = or_branches;
            program
        }
    }

    // Deterministic fuzz: the scan path must NEVER panic — for any well-typed
    // program and any input state it returns Ok(tick) or a typed ScanError
    // (out-of-range address, overflow, divide-by-zero → FAULT/STOP). The test
    // also checks that it really executed everything it claims to cover.
    #[test]
    fn fuzz_scan_never_panics() {
        let mut fuzz = Fuzz {
            state: 0xD1B54A32D192ED03,
            ..Fuzz::default()
        };
        // Seen in a program whose scans all succeeded.
        let mut ran = [false; KIND_COUNT];
        let mut ran_nested_group = false;
        let mut ran_or_branches = false;
        // Highlighted by a successful scan.
        let mut powered = [false; KIND_COUNT];
        let mut error_codes = HashSet::new();

        for n in 0..1500 {
            let program = fuzz.program();
            let has_or_branches = !program.rungs[0].or_branches.is_empty();
            // The generator builds only non-empty rungs and branches, so a
            // rejected program is a bug and must not be skipped.
            let compiled = compile(program).unwrap_or_else(|e| panic!("program {n} rejected: {e}"));
            let mem = PlcMemory::new().into_arc();
            let eng = PlcEngine::new(Arc::clone(&mem));
            eng.load_program(compiled);

            for i in 0..8 {
                mem.set_holding(i, fuzz.word()).unwrap();
                mem.set_memory_word(i, fuzz.word()).unwrap();
            }
            let mut timers = HashMap::new();
            let mut counters = HashMap::new();
            let mut edges = HashMap::new();
            let mut all_ok = true;
            for _ in 0..6 {
                // New inputs before every scan drive edges, counters and timers.
                for i in 0..8 {
                    mem.set_discrete(i, fuzz.pick(2) == 0).unwrap();
                    mem.set_input_reg(i, fuzz.word()).unwrap();
                }
                match eng.execute_scan(20, &mut timers, &mut counters, &mut edges) {
                    Ok(tick) => {
                        for id in &tick.active_elements {
                            powered[fuzz.kinds[id]] = true;
                        }
                    }
                    Err(e) => {
                        all_ok = false;
                        error_codes.insert(e.code());
                    }
                }
            }
            if all_ok {
                for &kind in fuzz.kinds.values() {
                    ran[kind] = true;
                }
                ran_nested_group |= fuzz.nested_group;
                ran_or_branches |= has_or_branches;
            }
        }

        for (kind, name) in KIND_NAMES.iter().enumerate() {
            assert!(
                ran[kind],
                "{name} never ran in a program whose scans all succeeded"
            );
            // These three touch memory only when powered.
            if ["Math", "Move", "CoilReset"].contains(name) {
                assert!(powered[kind], "{name} never executed with power");
            }
        }
        assert!(
            ran_nested_group,
            "no nested parallel group ran successfully"
        );
        assert!(ran_or_branches, "no or_branches ran successfully");
        for (code, name) in [
            (1, "Memory"),
            (2, "ArithmeticOverflow"),
            (3, "DivideByZero"),
        ] {
            assert!(
                error_codes.contains(&code),
                "ScanError::{name} never occurred"
            );
        }
    }

    /// One scan of a fresh engine with a one-element rung, so that the element
    /// is powered from the left rail.
    fn scan_alone(element: LadderElement) -> Result<ScanTickEvent, ScanError> {
        let eng = PlcEngine::new(PlcMemory::new().into_arc());
        let program = single_rung_program("alone", vec![element]);
        eng.load_program(compile(program).unwrap());
        eng.execute_scan(
            20,
            &mut HashMap::new(),
            &mut HashMap::new(),
            &mut HashMap::new(),
        )
    }

    fn assert_memory_error(element: LadderElement, field: &str, area: &str, address: u16) {
        let what = format!("{field} in {area} at {address}");
        match scan_alone(element) {
            Err(e @ ScanError::Memory(_)) => {
                assert_eq!(e.code(), 1, "{what}");
                assert_eq!(
                    e.to_string(),
                    format!("memory error: address out of range in {area}: {address}"),
                    "{what}"
                );
            }
            other => panic!("{what}: expected a memory error, got {other:?}"),
        }
    }

    #[test]
    fn out_of_range_address_is_memory_error() {
        type AddressField = (&'static str, fn(Address) -> LadderElement);
        type IndexField = (&'static str, &'static str, u16, fn(u16) -> LadderElement);

        fn id() -> String {
            "x".into()
        }

        // Every place where a program names an address. The other addresses of
        // an element are valid.
        let fields: &[AddressField] = &[
            ("ContactNo.address", |address| LadderElement::ContactNo {
                id: id(),
                address,
            }),
            ("ContactNc.address", |address| LadderElement::ContactNc {
                id: id(),
                address,
            }),
            ("ContactRising.address", |address| {
                LadderElement::ContactRising { id: id(), address }
            }),
            ("ContactFalling.address", |address| {
                LadderElement::ContactFalling { id: id(), address }
            }),
            ("Coil.address", |address| LadderElement::Coil {
                id: id(),
                address,
            }),
            ("CoilNegated.address", |address| {
                LadderElement::CoilNegated { id: id(), address }
            }),
            ("CoilSet.address", |address| LadderElement::CoilSet {
                id: id(),
                address,
            }),
            ("CoilReset.address", |address| LadderElement::CoilReset {
                id: id(),
                address,
            }),
            ("Ton.done_address", |done| LadderElement::Ton {
                id: id(),
                preset_ms: 100,
                timer_index: 0,
                done_address: Some(done),
            }),
            ("Tof.done_address", |done| LadderElement::Tof {
                id: id(),
                preset_ms: 100,
                timer_index: 0,
                done_address: Some(done),
            }),
            ("Rto.done_address", |done| LadderElement::Rto {
                id: id(),
                preset_ms: 100,
                timer_index: 0,
                done_address: Some(done),
                reset_address: None,
            }),
            ("Ctu.done_address", |done| LadderElement::Ctu {
                id: id(),
                preset: 1,
                counter_index: 0,
                done_address: Some(done),
                reset_address: None,
            }),
            ("Ctd.done_address", |done| LadderElement::Ctd {
                id: id(),
                preset: 1,
                counter_index: 0,
                done_address: Some(done),
                load_address: None,
            }),
            ("Rto.reset_address", |reset| LadderElement::Rto {
                id: id(),
                preset_ms: 100,
                timer_index: 0,
                done_address: None,
                reset_address: Some(reset),
            }),
            ("Ctu.reset_address", |reset| LadderElement::Ctu {
                id: id(),
                preset: 1,
                counter_index: 0,
                done_address: None,
                reset_address: Some(reset),
            }),
            ("Ctd.load_address", |load| LadderElement::Ctd {
                id: id(),
                preset: 1,
                counter_index: 0,
                done_address: None,
                load_address: Some(load),
            }),
            ("Math.a", |a| LadderElement::Math {
                id: id(),
                op: MathOp::Add,
                a,
                b: Address::holding(1),
                dest: Address::holding(2),
            }),
            ("Math.b", |b| LadderElement::Math {
                id: id(),
                op: MathOp::Add,
                a: Address::holding(0),
                b,
                dest: Address::holding(2),
            }),
            ("Math.dest", |dest| LadderElement::Math {
                id: id(),
                op: MathOp::Add,
                a: Address::holding(0),
                b: Address::holding(1),
                dest,
            }),
            ("Move.source", |source| LadderElement::Move {
                id: id(),
                source,
                dest: Address::holding(1),
            }),
            ("Move.dest", |dest| LadderElement::Move {
                id: id(),
                source: Address::holding(0),
                dest,
            }),
            ("Compare.a", |a| LadderElement::Compare {
                id: id(),
                op: CmpOp::Eq,
                a,
                b: Address::holding(1),
            }),
            ("Compare.b", |b| LadderElement::Compare {
                id: id(),
                op: CmpOp::Eq,
                a: Address::holding(0),
                b,
            }),
        ];
        assert_eq!(fields.len(), 23);

        for &(field, build) in fields {
            for (area, count, name) in AREAS {
                let at = |index| Address {
                    area,
                    index,
                    bit: None,
                };
                // The last valid address proves that nothing else is wrong.
                let result = scan_alone(build(at(count - 1)));
                assert!(
                    result.is_ok(),
                    "{field} in {name} at {}: {result:?}",
                    count - 1
                );
                for index in [count, u16::MAX] {
                    assert_memory_error(build(at(index)), field, name, index);
                }
            }
        }

        const TIMERS: u16 = TIMER_INSTANCE_COUNT as u16;
        const COUNTERS: u16 = COUNTER_INSTANCE_COUNT as u16;
        let indices: &[IndexField] = &[
            ("Ton.timer_index", "timer", TIMERS, |timer_index| {
                LadderElement::Ton {
                    id: id(),
                    preset_ms: 100,
                    timer_index,
                    done_address: None,
                }
            }),
            ("Tof.timer_index", "timer", TIMERS, |timer_index| {
                LadderElement::Tof {
                    id: id(),
                    preset_ms: 100,
                    timer_index,
                    done_address: None,
                }
            }),
            ("Rto.timer_index", "timer", TIMERS, |timer_index| {
                LadderElement::Rto {
                    id: id(),
                    preset_ms: 100,
                    timer_index,
                    done_address: None,
                    reset_address: None,
                }
            }),
            ("Ctu.counter_index", "counter", COUNTERS, |counter_index| {
                LadderElement::Ctu {
                    id: id(),
                    preset: 1,
                    counter_index,
                    done_address: None,
                    reset_address: None,
                }
            }),
            ("Ctd.counter_index", "counter", COUNTERS, |counter_index| {
                LadderElement::Ctd {
                    id: id(),
                    preset: 1,
                    counter_index,
                    done_address: None,
                    load_address: None,
                }
            }),
        ];
        assert_eq!(indices.len(), 5);

        for &(field, area, count, build) in indices {
            let result = scan_alone(build(count - 1));
            assert!(
                result.is_ok(),
                "{field} in {area} at {}: {result:?}",
                count - 1
            );
            for index in [count, u16::MAX] {
                assert_memory_error(build(index), field, area, index);
            }
        }
    }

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

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn timers_count_one_cycle_in_the_first_scan_and_then_the_clock() {
        let start = Instant::now();
        let mut clock = ScanClock::new(start);
        assert_eq!(clock.begin_scan(start, 10), 10);
        assert_eq!(clock.begin_scan(start + ms(16), 10), 16);
        assert_eq!(clock.begin_scan(start + ms(16), 10), 0);
        assert_eq!(clock.begin_scan(start + ms(21), 10), 5);
    }

    #[test]
    fn timers_do_not_lose_fractions_of_a_millisecond() {
        let start = Instant::now();
        let mut clock = ScanClock::new(start);
        clock.begin_scan(start, 5);
        let counted: u32 = (1..=1000)
            .map(|scan| clock.begin_scan(start + Duration::from_micros(5_900) * scan, 5))
            .sum();
        assert_eq!(counted, 5_900);
    }

    #[test]
    fn computer_sleep_does_not_finish_the_timers() {
        let start = Instant::now();
        let mut clock = ScanClock::new(start);
        clock.begin_scan(start, 10);
        let woken = start + Duration::from_secs(8 * 3600);
        assert_eq!(clock.begin_scan(woken, 10), 1000);
        assert_eq!(clock.begin_scan(woken + ms(10), 10), 10);
    }

    #[test]
    fn late_wake_up_does_not_move_the_following_scans() {
        let start = Instant::now();
        let mut clock = ScanClock::new(start);
        assert_eq!(clock.until_next(start + ms(1), ms(10)), Some(ms(9)));
        // Woken up 3 ms late.
        assert_eq!(clock.until_next(start + ms(14), ms(10)), Some(ms(6)));
    }

    #[test]
    fn missed_scans_are_not_made_up_for() {
        let start = Instant::now();
        let mut clock = ScanClock::new(start);
        assert_eq!(clock.until_next(start + ms(55), ms(10)), None);
        assert_eq!(clock.until_next(start + ms(56), ms(10)), Some(ms(9)));
    }

    /// Times of the scans of a run that starts from STOP, `count` of them.
    fn scan_times(cycle_ms: u32, count: usize) -> Vec<Instant> {
        struct Times(Sender<Instant>);
        impl ScanEvents for Times {
            fn scan_tick(&self, _tick: &ScanTickEvent) {
                let _ = self.0.send(Instant::now());
            }
            fn memory(&self, _snapshot: &MemorySnapshot) {}
            fn fault(&self, _tick: &ScanTickEvent) {}
        }

        let (_mem, eng) = coil_q0_engine();
        eng.memory.set_cycle_ms(cycle_ms);
        let (tx, rx) = channel();
        eng.start(Times(tx)).unwrap();
        let times = (0..count)
            .map(|_| rx.recv_timeout(WAIT).expect("scan"))
            .collect();
        eng.stop();
        wait_idle(&eng);
        times
    }

    /// Times between consecutive scans in ms, shortest first.
    fn sorted_periods_ms(times: &[Instant]) -> Vec<f64> {
        let mut periods: Vec<f64> = times
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0)
            .collect();
        periods.sort_by(f64::total_cmp);
        periods
    }

    /// The system timer of Windows ticks every 15.6 ms, which must not show in
    /// the scan period.
    #[test]
    fn scan_period_matches_the_cycle() {
        let periods = sorted_periods_ms(&scan_times(10, 101));
        let median = periods[periods.len() / 2];
        assert!((9.0..12.0).contains(&median), "median period {median} ms");
    }

    /// Measurement, not a check:
    /// `cargo test measure_scan_period -- --ignored --nocapture`
    #[test]
    #[ignore = "measurement, takes 40 s"]
    fn measure_scan_period() {
        println!("cycle  scans/s  mean    p50     p95     p99     max [ms]");
        for cycle_ms in [5, 10, 20, 50] {
            let times = scan_times(cycle_ms, (10_000 / cycle_ms) as usize + 1);
            let periods = sorted_periods_ms(&times);
            let at = |share: f64| periods[((periods.len() - 1) as f64 * share) as usize];
            let mean = periods.iter().sum::<f64>() / periods.len() as f64;
            println!(
                "{cycle_ms:>5}  {:>7.1}  {mean:>6.2}  {:>6.2}  {:>6.2}  {:>6.2}  {:>6.2}",
                1000.0 / mean,
                at(0.5),
                at(0.95),
                at(0.99),
                at(1.0),
            );
        }
    }

    /// Every scan takes four times the cycle; the timers still keep their time.
    #[test]
    fn timers_follow_the_clock_when_scans_are_late() {
        struct Slow;
        impl ScanEvents for Slow {
            fn scan_tick(&self, _tick: &ScanTickEvent) {
                std::thread::sleep(Duration::from_millis(20));
            }
            fn memory(&self, _snapshot: &MemorySnapshot) {}
            fn fault(&self, _tick: &ScanTickEvent) {}
        }

        const PRESET: Duration = Duration::from_millis(500);
        let preset_ms = PRESET.as_millis() as u32;
        let mem = PlcMemory::new().into_arc();
        let eng = PlcEngine::new(Arc::clone(&mem));
        let program = program_of(vec![
            vec![
                no("ton_in", 0),
                LadderElement::Ton {
                    id: "ton".into(),
                    preset_ms,
                    timer_index: 0,
                    done_address: Some(Address::coil(0)),
                },
            ],
            vec![
                no("rto_in", 0),
                LadderElement::Rto {
                    id: "rto".into(),
                    preset_ms,
                    timer_index: 1,
                    done_address: Some(Address::coil(1)),
                    reset_address: None,
                },
            ],
            vec![
                LadderElement::ContactNc {
                    id: "tof_in".into(),
                    address: Address::discrete(0),
                },
                LadderElement::Tof {
                    id: "tof".into(),
                    preset_ms,
                    timer_index: 2,
                    done_address: Some(Address::coil(2)),
                },
            ],
        ]);
        mem.set_cycle_ms(5);
        eng.load_program(compile(program).unwrap());
        eng.start(Slow).unwrap();
        wait_until(|| mem.get_coil(2).unwrap());

        mem.set_discrete(0, true).unwrap();
        let started = Instant::now();
        let mut took = [None; 3];
        wait_until(|| {
            for (index, done) in [(0, true), (1, true), (2, false)] {
                if took[index].is_none() && mem.get_coil(index as u16).unwrap() == done {
                    took[index] = Some(started.elapsed());
                }
            }
            took.iter().all(Option::is_some)
        });
        eng.stop();
        wait_idle(&eng);

        for (name, took) in ["TON", "RTO", "TOF"].iter().zip(took.iter().flatten()) {
            // One scan early, as a timer counts a whole scan when it starts.
            assert!(
                (PRESET.mul_f64(0.8)..PRESET * 2).contains(took),
                "{name} with preset {PRESET:?} took {took:?}"
            );
        }
    }

    /// One of the networks that the editor offers ready to insert.
    fn ready_networks(id: &str) -> OfflineRun {
        let all: serde_json::Value = serde_json::from_str(include_str!(
            "../../../src/features/ladder/lib/readyNetworks.json"
        ))
        .unwrap();
        let one = all
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap();
        let program = LadderProgram {
            rungs: serde_json::from_value(one["rungs"].clone()).unwrap(),
            ..LadderProgram::default()
        };
        OfflineRun::new(compile(program).unwrap())
    }

    #[test]
    fn ready_start_stop_holds_and_stop_wins() {
        let mut run = ready_networks("start_stop");
        let mut after = |start, stop| {
            run.put(MemArea::Discrete, 0, start);
            run.put(MemArea::Discrete, 1, stop);
            run.scan(10).unwrap();
            run.memory().get_coil(0).unwrap()
        };
        assert!(!after(0, 0));
        assert!(after(1, 0));
        assert!(after(0, 0));
        assert!(!after(1, 1));
        assert!(!after(0, 0));
    }

    #[test]
    fn ready_blink_changes_every_half_second() {
        let mut run = ready_networks("blink");
        let mut lit_for = |enabled| {
            run.put(MemArea::Discrete, 0, enabled);
            let mut runs: Vec<(bool, u32)> = Vec::new();
            for _ in 0..300 {
                run.scan(10).unwrap();
                let lit = run.memory().get_coil(0).unwrap();
                match runs.last_mut() {
                    Some((last, n)) if *last == lit => *n += 10,
                    _ => runs.push((lit, 10)),
                }
            }
            runs
        };
        assert_eq!(lit_for(0), [(false, 3000)]);
        let runs = lit_for(1);
        assert!(runs.len() >= 5, "{runs:?}");
        // The last one is cut off by the end of the test.
        for (lit, ms) in &runs[..runs.len() - 1] {
            assert!((480..=520).contains(ms), "{lit} for {ms} ms in {runs:?}");
        }
    }

    #[test]
    fn ready_two_pumps_take_turns() {
        let mut run = ready_networks("two_pumps");
        let mut pumps = |on| {
            run.put(MemArea::Discrete, 0, on);
            for _ in 0..5 {
                run.scan(10).unwrap();
            }
            let coil = |n| run.memory().get_coil(n).unwrap();
            (coil(0), coil(1))
        };
        assert_eq!(pumps(0), (false, false));
        assert_eq!(pumps(1), (true, false));
        assert_eq!(pumps(0), (false, false));
        assert_eq!(pumps(1), (false, true));
        assert_eq!(pumps(0), (false, false));
        assert_eq!(pumps(1), (true, false));
    }

    #[test]
    fn ready_counter_counts_to_ten_and_starts_again() {
        let mut run = ready_networks("counter");
        let mut count = |times, reset| {
            run.put(MemArea::Discrete, 1, reset);
            for _ in 0..times {
                for level in [1, 0] {
                    run.put(MemArea::Discrete, 0, level);
                    run.scan(10).unwrap();
                }
            }
            run.memory().get_coil(0).unwrap()
        };
        assert!(!count(9, 0));
        assert!(count(1, 0));
        assert!(count(1, 0));
        assert!(!count(1, 1));
        assert!(!count(9, 0));
        assert!(count(1, 0));
    }

    /// Micro-benchmark of the deterministic scan loop without a clock thread.
    /// Run: `cargo test --release --lib bench_scan_loop -- --ignored --nocapture`.
    #[test]
    #[ignore = "performance benchmark; run manually with --release --ignored --nocapture"]
    fn bench_scan_loop() {
        let program = compile(demo_program()).unwrap();
        let mut run = OfflineRun::new(program);
        run.put(MemArea::Discrete, 0, 1);
        run.put(MemArea::Holding, 40, 100);
        run.put(MemArea::Holding, 41, 50);
        for _ in 0..5_000 {
            run.scan(20).unwrap();
        }
        let scans: u32 = 500_000;
        let start = Instant::now();
        for i in 0..scans {
            if i == scans / 2 {
                run.put(MemArea::Discrete, 1, 1);
            }
            run.scan(20).unwrap();
        }
        let elapsed = start.elapsed();
        let avg_ns = elapsed.as_nanos() as f64 / f64::from(scans);
        let per_sec = f64::from(scans) / elapsed.as_secs_f64();
        println!(
            "BENCH_SCAN scans={scans} total_ms={:.2} avg_ns={avg_ns:.1} scans_per_s={per_sec:.0}",
            elapsed.as_secs_f64() * 1000.0
        );
    }
}
