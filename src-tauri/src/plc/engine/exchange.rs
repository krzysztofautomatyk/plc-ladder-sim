//! Another program for an engine that runs: tried on a copy first, and only then loaded.

use super::*;
use crate::fault::{Coded, Fault};

/// Scans of the trial that run beside the engine.
const TRIAL_SCANS: u32 = 20;
/// The trial ends then as well: a big program needs its time.
const TRIAL_REAL: Duration = Duration::from_millis(500);

/// A program that would stop the engine with its present values.
#[derive(Debug, thiserror::Error)]
#[error("the program would stop the PLC: {0}")]
pub struct Refused(pub ScanError);

impl Coded for Refused {
    fn fault(&self) -> Fault {
        match &self.0 {
            ScanError::DivideByZero => Fault::new("TRIAL_DIVIDE_BY_ZERO", []),
            ScanError::ArithmeticOverflow => Fault::new("TRIAL_OVERFLOW", []),
            ScanError::Memory(reason) => Fault::new("TRIAL_MEMORY", [("reason", reason.clone())]),
        }
    }
}

impl PlcEngine {
    /// The program on a copy of the image, of the timers, the counters and the edges. The
    /// caller holds `scan_gate`.
    fn copy_with(&self, program: &CompiledProgram) -> OfflineRun {
        let engine = PlcEngine::new(self.memory.copy().into_arc());
        *engine.program.write() = Some(program.clone());
        engine.memory.set_run_state(PlcRunState::Run);
        let BlockStates {
            timers,
            counters,
            edges,
        } = self.states.lock().clone();
        OfflineRun {
            engine,
            timers,
            counters,
            edges,
        }
    }

    /// Whether scans go on. The caller holds `scan_gate`.
    fn scans_on(&self) -> bool {
        !self.stop_flag.load(Ordering::SeqCst) && self.memory.run_state() == PlcRunState::Run
    }

    /// Loads a program. In RUN it has to prove itself first on a copy of the present state;
    /// refused, it changes nothing and the old one runs on. It is no proof for later: an error
    /// in a branch that has no power now is not seen.
    pub fn exchange_program(&self, program: CompiledProgram) -> Result<(), Refused> {
        let cycle = self.memory.cycle_ms();
        let trial = {
            let _gate = self.memory.scan_gate.lock();
            self.scans_on().then(|| self.copy_with(&program))
        };
        // The engine scans on meanwhile.
        if let Some(mut trial) = trial {
            let begin = Instant::now();
            for _ in 0..TRIAL_SCANS {
                trial.scan(cycle).map_err(Refused)?;
                if begin.elapsed() > TRIAL_REAL {
                    break;
                }
            }
        }
        let _gate = self.memory.scan_gate.lock();
        if self.scans_on() {
            // The values have changed since. This is the very scan that comes next.
            self.copy_with(&program).scan(cycle).map_err(Refused)?;
        }
        self.load_program(program);
        Ok(())
    }
}
