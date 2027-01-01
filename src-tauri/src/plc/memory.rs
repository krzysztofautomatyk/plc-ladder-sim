//! =============================================================================
//! PlcMemory — thread-safe shared process image for the PLC scan engine
//! and Modbus TCP slave. Military/medical-grade: no panic on bounds,
//! checked arithmetic at the engine layer, snapshot for SCADA/UI.
//! =============================================================================

mod access;
mod blocks;
mod copy;
mod forces;
mod layout;
mod points;
mod snapshot;

pub use blocks::*;
pub use forces::*;
pub use layout::*;
pub use points::*;
pub use snapshot::*;

use super::compiler::MemArea;
use crate::fault::{Coded, Fault};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Runtime status exposed to UI / Modbus diagnostic registers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlcRunState {
    #[default]
    Stop,
    Run,
    Fault,
}

/// Thread-safe process image.
///
/// Coils (0x) and Holding Registers (4x) are R/W from Modbus and logic.
/// Discrete Inputs (1x) and Input Registers (3x) are typically written by
/// the scan engine (simulated field devices / diagnostics).
#[derive(Debug)]
pub struct PlcMemory {
    /// Output coils (Modbus FC 01 / 05 / 15) — also used as Q bits in LAD.
    coils: parking_lot::RwLock<Vec<bool>>,
    /// Discrete inputs (Modbus FC 02) — I bits.
    discrete_inputs: parking_lot::RwLock<Vec<bool>>,
    /// Holding registers (Modbus FC 03 / 06 / 16) — R data + T/C status banks.
    holding_registers: parking_lot::RwLock<Vec<u16>>,
    /// Input registers (Modbus FC 04) — diagnostics / scan metrics.
    input_registers: parking_lot::RwLock<Vec<u16>>,
    /// Internal marker bits (M) — ladder; Modbus only via explicit matrix rule.
    memory_bits: parking_lot::RwLock<Vec<bool>>,
    /// Internal memory registers (MR) — ladder; Modbus only via explicit matrix rule.
    memory_words: parking_lot::RwLock<Vec<u16>>,
    /// Live timer image (always published to UI; also mirrored to holding bank).
    timer_et: parking_lot::RwLock<Vec<u16>>,
    timer_q: parking_lot::RwLock<Vec<bool>>,
    /// Live counter image (always published to UI; also mirrored to holding bank).
    counter_cv: parking_lot::RwLock<Vec<u16>>,
    counter_q: parking_lot::RwLock<Vec<bool>>,
    /// Active Force Mode overrides. Underlying memory keeps its own value, so
    /// releasing a force gives control back to the scan without losing it.
    forces: parking_lot::RwLock<BTreeMap<ForceKey, u16>>,
    /// Fast check so the scan path skips the force lock when none are active.
    has_forces: AtomicBool,

    run_state: parking_lot::RwLock<PlcRunState>,
    scan_count: AtomicU64,
    last_scan_us: AtomicU64,
    cycle_ms: AtomicU32,
    /// How many bits and words of each area the window gets with every scan.
    shown: (AtomicUsize, AtomicUsize),
    /// When true, Modbus writes to coils/holding are accepted.
    allow_modbus_write: AtomicBool,

    program_hash: parking_lot::RwLock<String>,
    program_version: parking_lot::RwLock<String>,
    fault_code: AtomicU32,
    fault_message: parking_lot::RwLock<String>,

    /// Held for the whole of a scan, of a Modbus request and of every exit from
    /// RUN: no scan writes coils after they were cleared, and no request sees or
    /// leaves half of a value. Lock order: `scan_gate`, then the program of the
    /// engine, then the areas. No event is sent while it is held. The engine also
    /// marks an update of the image (`begin_update`), so that a reader without the
    /// gate can tell a finished scan from a running one.
    pub(super) scan_gate: parking_lot::Mutex<()>,
    /// Updates of the image that touch several areas, such as a scan, begun and
    /// ended. A reader that sees them equal and unchanged has read one state.
    updates_started: AtomicU64,
    updates_finished: AtomicU64,
    created: Instant,
    /// End of the last scan in microseconds since `created`; 0 when none has
    /// finished since the engine last started or left RUN.
    last_scan_end: AtomicU64,
}

/// One update of the process image, from `begin_update` until it is dropped.
#[must_use = "the update ends when this is dropped"]
pub struct ImageUpdate<'a>(&'a PlcMemory);

impl Drop for ImageUpdate<'_> {
    fn drop(&mut self) {
        self.0.updates_finished.fetch_add(1, Ordering::SeqCst);
    }
}

impl Default for PlcMemory {
    fn default() -> Self {
        Self::new()
    }
}
impl PlcMemory {
    pub fn new() -> Self {
        Self {
            coils: parking_lot::RwLock::new(vec![false; COIL_COUNT]),
            discrete_inputs: parking_lot::RwLock::new(vec![false; DISCRETE_INPUT_COUNT]),
            holding_registers: parking_lot::RwLock::new(vec![0u16; HOLDING_REGISTER_COUNT]),
            input_registers: parking_lot::RwLock::new(vec![0u16; INPUT_REGISTER_COUNT]),
            memory_bits: parking_lot::RwLock::new(vec![false; MEMORY_BIT_COUNT]),
            memory_words: parking_lot::RwLock::new(vec![0u16; MEMORY_WORD_COUNT]),
            timer_et: parking_lot::RwLock::new(vec![0u16; TIMER_INSTANCE_COUNT]),
            timer_q: parking_lot::RwLock::new(vec![false; TIMER_INSTANCE_COUNT]),
            counter_cv: parking_lot::RwLock::new(vec![0u16; COUNTER_INSTANCE_COUNT]),
            counter_q: parking_lot::RwLock::new(vec![false; COUNTER_INSTANCE_COUNT]),
            forces: parking_lot::RwLock::new(BTreeMap::new()),
            has_forces: AtomicBool::new(false),
            run_state: parking_lot::RwLock::new(PlcRunState::Stop),
            scan_count: AtomicU64::new(0),
            last_scan_us: AtomicU64::new(0),
            cycle_ms: AtomicU32::new(20),
            shown: (COMPACT_BIT_COUNT.into(), COMPACT_WORD_COUNT.into()),
            allow_modbus_write: AtomicBool::new(false),
            program_hash: parking_lot::RwLock::new("0".repeat(64)),
            program_version: parking_lot::RwLock::new(String::from("0.0.0")),
            fault_code: AtomicU32::new(0),
            fault_message: parking_lot::RwLock::new(String::new()),
            scan_gate: parking_lot::Mutex::new(()),
            updates_started: AtomicU64::new(0),
            updates_finished: AtomicU64::new(0),
            created: Instant::now(),
            last_scan_end: AtomicU64::new(0),
        }
    }

    pub fn into_arc(self) -> Arc<Self> {
        Arc::new(self)
    }

    /// Marks an update that touches several areas. It never waits, for readers
    /// or for another update.
    pub fn begin_update(&self) -> ImageUpdate<'_> {
        self.updates_started.fetch_add(1, Ordering::SeqCst);
        // The writes that follow must not become visible before the mark; some of
        // them are relaxed atomics without a lock.
        fence(Ordering::SeqCst);
        ImageUpdate(self)
    }

    // -------------------------------------------------------------------------
    // Runtime metadata
    // -------------------------------------------------------------------------

    pub fn set_run_state(&self, state: PlcRunState) {
        *self.run_state.write() = state;
        // Diagnostic IR0 = run state code
        let code = match state {
            PlcRunState::Stop => 0u16,
            PlcRunState::Run => 1,
            PlcRunState::Fault => 2,
        };
        let _ = self.set_input_reg(0, code);
    }

    pub fn run_state(&self) -> PlcRunState {
        *self.run_state.read()
    }

    pub fn set_cycle_ms(&self, ms: u32) {
        let clamped = ms.clamp(5, 100);
        self.cycle_ms.store(clamped, Ordering::Relaxed);
        let _ = self.set_input_reg(1, clamped as u16);
    }

    pub fn cycle_ms(&self) -> u32 {
        self.cycle_ms.load(Ordering::Relaxed)
    }

    pub fn increment_scan(&self, scan_us: u64) {
        self.scan_count.fetch_add(1, Ordering::Relaxed);
        self.last_scan_us.store(scan_us, Ordering::Relaxed);
        let now = u64::try_from(self.created.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.last_scan_end.store(now.max(1), Ordering::SeqCst);
        let count = self.scan_count.load(Ordering::Relaxed);
        let _ = self.set_input_reg(2, (count & 0xFFFF) as u16);
        let _ = self.set_input_reg(3, ((count >> 16) & 0xFFFF) as u16);
        let _ = self.set_input_reg(4, scan_us.min(u16::MAX as u64) as u16);
    }

    /// The image no longer comes from one finished scan: a scan broke off, Q was
    /// cleared after the last one, or a new run begins on what an earlier one left.
    pub fn forget_last_scan(&self) {
        self.last_scan_end.store(0, Ordering::SeqCst);
    }

    pub fn scan_count(&self) -> u64 {
        self.scan_count.load(Ordering::Relaxed)
    }

    pub fn last_scan_us(&self) -> u64 {
        self.last_scan_us.load(Ordering::Relaxed)
    }

    pub fn set_program_meta(&self, hash: String, version: String) {
        *self.program_hash.write() = hash;
        *self.program_version.write() = version;
    }

    pub fn program_hash(&self) -> String {
        self.program_hash.read().clone()
    }

    pub fn program_version(&self) -> String {
        self.program_version.read().clone()
    }

    pub fn raise_fault(&self, code: u16, message: impl Into<String>) {
        self.fault_code.store(code as u32, Ordering::Relaxed);
        *self.fault_message.write() = message.into();
        self.set_run_state(PlcRunState::Fault);
        let _ = self.set_input_reg(5, code);
    }

    pub fn clear_fault(&self) {
        self.fault_code.store(0, Ordering::Relaxed);
        *self.fault_message.write() = String::new();
        let _ = self.set_input_reg(5, 0);
    }

    pub fn fault_code(&self) -> u16 {
        self.fault_code.load(Ordering::Relaxed) as u16
    }

    pub fn allow_modbus_write(&self) -> bool {
        self.allow_modbus_write.load(Ordering::Relaxed)
    }

    pub fn set_allow_modbus_write(&self, allow: bool) {
        self.allow_modbus_write.store(allow, Ordering::Relaxed);
    }

    /// Reset process image (does not clear program metadata).
    pub fn reset_process_image(&self) {
        let _gate = self.scan_gate.lock();
        let _update = self.begin_update();
        {
            let mut c = self.coils.write();
            c.fill(false);
        }
        {
            let mut d = self.discrete_inputs.write();
            d.fill(false);
        }
        {
            let mut h = self.holding_registers.write();
            h.fill(0);
        }
        {
            let mut i = self.input_registers.write();
            i.fill(0);
        }
        {
            let mut m = self.memory_bits.write();
            m.fill(false);
        }
        {
            let mut m = self.memory_words.write();
            m.fill(0);
        }
        {
            let mut t = self.timer_et.write();
            t.fill(0);
        }
        {
            let mut t = self.timer_q.write();
            t.fill(false);
        }
        {
            let mut c = self.counter_cv.write();
            c.fill(0);
        }
        {
            let mut c = self.counter_q.write();
            c.fill(false);
        }
        self.forces.write().clear();
        self.has_forces.store(false, Ordering::Release);
        self.scan_count.store(0, Ordering::Relaxed);
        self.last_scan_us.store(0, Ordering::Relaxed);
        self.forget_last_scan();
        self.clear_fault();
        self.set_run_state(PlcRunState::Stop);
        let cycle = self.cycle_ms();
        self.set_cycle_ms(cycle);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("address out of range in {area}: {addr}")]
    OutOfRange { area: &'static str, addr: u16 },
    #[error("invalid force value {value} for {area}")]
    InvalidForceValue { area: &'static str, value: u16 },
    #[error("invalid force bit {bit} for {area}")]
    InvalidForceBit { area: &'static str, bit: u8 },
    #[error("a constant is not in the memory")]
    NotMemory,
}

impl Coded for MemoryError {
    fn fault(&self) -> Fault {
        let area = |a: &str| ("area", a.to_string());
        match self {
            Self::OutOfRange { area: a, addr } => {
                Fault::new("OUT_OF_RANGE", [area(a), ("index", addr.to_string())])
            }
            Self::InvalidForceValue { area: a, value } => {
                Fault::new("BAD_FORCE_VALUE", [area(a), ("value", value.to_string())])
            }
            Self::InvalidForceBit { area: a, bit } => {
                Fault::new("BAD_FORCE_BIT", [area(a), ("bit", bit.to_string())])
            }
            Self::NotMemory => Fault::new("NOT_MEMORY", []),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;
