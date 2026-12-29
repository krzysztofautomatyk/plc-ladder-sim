//! The program run without a thread, for tests of a client and of the user.

use super::*;

/// A program that runs on a process image of its own, scan by scan and without a
/// clock: the caller says how much time each scan adds. It shares nothing with
/// the engine of the application.
pub struct OfflineRun {
    pub(super) engine: Arc<PlcEngine>,
    pub(super) timers: HashMap<u16, TimerState>,
    pub(super) counters: HashMap<u16, CounterState>,
    pub(super) edges: HashMap<String, bool>,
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
