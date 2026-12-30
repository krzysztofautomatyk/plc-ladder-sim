//! =============================================================================
//! PLC Scan Engine — deterministic cyclic execution on a dedicated thread.
//! High thread priority, checked arithmetic, faults → STOP (no panic).
//! Emits live debug events for active element highlighting.
//! =============================================================================

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod blocks;
mod clock;
mod errors;
mod events;
mod execute;
mod offline;
mod operands;
mod values;

use blocks::*;
use clock::*;
pub use errors::*;
pub use events::*;
pub use offline::*;
use operands::*;
use values::*;

use super::compiler::{
    BitRef, CmpOp, CompiledProgram, Instruction, MathOp, MemArea, NumType, ValueRef,
};
use super::memory::{ForceRecord, MemorySnapshot, PlcMemory, PlcRunState};
#[cfg(test)]
use super::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use super::trace::Trace;
use once_cell::sync::OnceCell;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tracing::{error, info, warn};

/// How long a caller waits, after STOP or a fault, for the scan thread to exit.
const THREAD_EXIT_LIMIT: Duration = Duration::from_millis(500);

/// Most time one scan adds to the timers. The clock of Windows also counts the
/// time the computer was asleep, and without a limit every running timer would
/// be done at once on waking up.
const MAX_TIMER_STEP: Duration = Duration::from_secs(1);

/// Body of the scan thread, handed to whatever creates the thread.
type ScanJob = Box<dyn FnOnce() + Send + 'static>;

/// The last level that an edge contact saw, by element id, and the address it saw it at.
type EdgeStates = HashMap<String, (BitRef, bool)>;

/// Hears of the forces that the end of a run has released.
type ForcesReleased = Box<dyn Fn(&[ForceRecord]) + Send + Sync>;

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
    /// Live active element set (last scan)
    last_active: RwLock<HashSet<String>>,
    /// Samples for the time chart. Its lock is taken under `scan_gate`.
    pub trace: Trace,
    /// Forces of Q released by `leave_run` that `on_forces_released` has not heard of.
    released: Mutex<Vec<ForceRecord>>,
    on_forces_released: OnceCell<ForcesReleased>,
}
impl PlcEngine {
    pub fn new(memory: Arc<PlcMemory>) -> Arc<Self> {
        Arc::new(Self {
            memory,
            program: RwLock::new(None),
            running: AtomicBool::new(false),
            stop_flag: AtomicBool::new(false),
            last_active: RwLock::new(HashSet::new()),
            trace: Trace::default(),
            released: Mutex::new(Vec::new()),
            on_forces_released: OnceCell::new(),
        })
    }

    /// Sets who hears of the forces that the end of a run has released; only the first call
    /// counts. It is called without `scan_gate`, on the thread that ended the run.
    pub fn on_forces_released(&self, tell: impl Fn(&[ForceRecord]) + Send + Sync + 'static) {
        let _ = self.on_forces_released.set(Box::new(tell));
    }

    fn tell_released_forces(&self) {
        let released = std::mem::take(&mut *self.released.lock());
        if released.is_empty() {
            return;
        }
        warn!(
            count = released.len(),
            "RUN ended, forces of outputs Q released"
        );
        if let Some(tell) = self.on_forces_released.get() {
            tell(&released);
        }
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
                    let _gate = self.memory.scan_gate.lock();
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
            let _gate = self.memory.scan_gate.lock();
            let _update = self.memory.begin_update();
            self.leave_run(None);
        }
        self.tell_released_forces();
        release();
    }

    /// Stop scanning. On return all outputs Q are cleared, unless the engine
    /// was not in RUN, in which case nothing changes.
    pub fn stop(&self) {
        // Set before taking the gate: a loop that overruns its cycle takes the
        // gate again at once and would starve STOP if it could not see this.
        self.stop_flag.store(true, Ordering::SeqCst);
        {
            let _gate = self.memory.scan_gate.lock();
            let _update = self.memory.begin_update();
            self.leave_run(None);
        }
        self.tell_released_forces();
    }

    /// Leave RUN, at most once per run: to FAULT with the `fault` code and
    /// message, else to STOP. The caller holds `scan_gate`.
    ///
    /// Q is cleared before the new state is published: a Modbus client that
    /// reads IR0 = STOP and then forces an output must not lose it to a late
    /// clear. A force lies above Q, so the forces of Q are released first.
    fn leave_run(&self, fault: Option<(u16, String)>) {
        if self.memory.run_state() != PlcRunState::Run {
            return;
        }
        self.memory.forget_last_scan();
        self.released
            .lock()
            .extend(self.memory.release_coil_forces());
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
        edges: &mut EdgeStates,
    ) -> ScanStep {
        let _gate = self.memory.scan_gate.lock();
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
        let mut edges = EdgeStates::new();
        let mut clock = ScanClock::new(Instant::now());
        let mut pace = UiPace::default();

        loop {
            let cycle_ms = self.memory.cycle_ms().clamp(5, 100);
            let period = Duration::from_millis(cycle_ms as u64);
            let tick_start = Instant::now();

            let elapsed_ms = clock.begin_scan(tick_start, cycle_ms);

            match self.scan_step(elapsed_ms, &mut timers, &mut counters, &mut edges) {
                // The window hears of a scan often enough for the eye, not of
                // each one: a cycle of 5 ms would keep it busy with drawing.
                ScanStep::Scanned(_) if !events.every_scan() && !pace.due(tick_start) => {}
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
}

fn set_high_priority() -> Result<(), String> {
    use thread_priority::{set_current_thread_priority, ThreadPriority};
    set_current_thread_priority(ThreadPriority::Max).map_err(|e| format!("{e:?}"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;
