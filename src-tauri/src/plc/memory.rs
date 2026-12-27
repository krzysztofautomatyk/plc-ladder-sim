//! =============================================================================
//! PlcMemory — thread-safe shared process image for the PLC scan engine
//! and Modbus TCP slave. Military/medical-grade: no panic on bounds,
//! checked arithmetic at the engine layer, snapshot for SCADA/UI.
//! =============================================================================

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use serde::{Deserialize, Serialize};
use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Default process-image sizes (IEC-style addressable ranges).
pub const COIL_COUNT: usize = 4096;
pub const DISCRETE_INPUT_COUNT: usize = 4096;
pub const HOLDING_REGISTER_COUNT: usize = 4096;
pub const INPUT_REGISTER_COUNT: usize = 1024;
/// Internal marker bits (M) — not on Modbus identity fallback; explicit map only.
pub const MEMORY_BIT_COUNT: usize = 4096;
/// Internal memory registers (MR) — not on Modbus identity fallback; explicit map only.
pub const MEMORY_WORD_COUNT: usize = 4096;

/// Compact snapshot sizes used by live UI events and `get_memory_snapshot(compact)`.
/// Must cover demo R40–R42, water-tank R100–R127, watch panel, and default I/Q alloc.
pub const COMPACT_BIT_COUNT: usize = 256;
/// Holding words in UI snapshots (R0…R255) — MOVE/math/cmp live values need this range.
pub const COMPACT_WORD_COUNT: usize = 256;
/// Input registers in compact snapshots (diagnostics IR0–5 + headroom).
pub const COMPACT_INPUT_REG_COUNT: usize = 32;

/// Holding base for timer ET/Q pairs: `HR[TIMER_HR_BASE + 2*n] = ET`, `+1 = Q`.
/// Placed above the default user R allocation (data16=1024) so T does not stomp R0…
pub const TIMER_HR_BASE: u16 = 2048;
/// Holding base for counter CV/Q pairs: `HR[COUNTER_HR_BASE + 2*n] = CV`, `+1 = Q`.
/// Disjoint from the timer bank (max T/C index 255 → 512 words each).
pub const COUNTER_HR_BASE: u16 = 3072;
/// Max timer/counter instance indices (matches memconfig TIMER_MAX / COUNTER_MAX).
pub const TIMER_INSTANCE_COUNT: usize = 256;
pub const COUNTER_INSTANCE_COUNT: usize = 256;

/// Runtime status exposed to UI / Modbus diagnostic registers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlcRunState {
    #[default]
    Stop,
    Run,
    Fault,
}

/// Full memory snapshot for frontend live view and export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub coils: Vec<bool>,
    pub discrete_inputs: Vec<bool>,
    pub holding_registers: Vec<u16>,
    pub input_registers: Vec<u16>,
    #[serde(default)]
    pub memory_bits: Vec<bool>,
    #[serde(default)]
    pub memory_words: Vec<u16>,
    /// Timer elapsed time (ms) per instance index — always full bank in UI snapshots.
    #[serde(default)]
    pub timer_et: Vec<u16>,
    /// Timer done bits (Q) per instance.
    #[serde(default)]
    pub timer_q: Vec<bool>,
    /// Counter current values per instance.
    #[serde(default)]
    pub counter_cv: Vec<u16>,
    /// Counter done bits (Q) per instance.
    #[serde(default)]
    pub counter_q: Vec<bool>,
    pub run_state: PlcRunState,
    pub scan_count: u64,
    pub last_scan_us: u64,
    pub cycle_ms: u32,
    pub program_hash: String,
    pub program_version: String,
    pub fault_code: u16,
    pub fault_message: String,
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

    run_state: parking_lot::RwLock<PlcRunState>,
    scan_count: AtomicU64,
    last_scan_us: AtomicU64,
    cycle_ms: AtomicU32,
    /// When true, Modbus writes to coils/holding are accepted.
    allow_modbus_write: AtomicBool,

    program_hash: parking_lot::RwLock<String>,
    program_version: parking_lot::RwLock<String>,
    fault_code: AtomicU32,
    fault_message: parking_lot::RwLock<String>,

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

#[cfg(feature = "industrial-mcp")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointValue {
    Bit(bool),
    Word(u16),
}

/// Chosen points of the process image, all from the same state of it.
#[cfg(feature = "industrial-mcp")]
#[derive(Debug)]
pub struct PointRead {
    /// In the order of the request.
    pub values: Vec<Result<PointValue, MemoryError>>,
    pub run_state: PlcRunState,
    pub fault_code: u16,
    pub scan_count: u64,
    pub last_scan_us: u64,
    /// Time since the last scan ended; none if no scan has finished since the
    /// engine last started or left RUN.
    pub scan_age: Option<std::time::Duration>,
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
            run_state: parking_lot::RwLock::new(PlcRunState::Stop),
            scan_count: AtomicU64::new(0),
            last_scan_us: AtomicU64::new(0),
            cycle_ms: AtomicU32::new(20),
            allow_modbus_write: AtomicBool::new(false),
            program_hash: parking_lot::RwLock::new("0".repeat(64)),
            program_version: parking_lot::RwLock::new(String::from("0.0.0")),
            fault_code: AtomicU32::new(0),
            fault_message: parking_lot::RwLock::new(String::new()),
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

    /// Reads the points if no update runs meanwhile, else gives nothing and the
    /// caller tries again. An update never waits for this, apart from the lock of
    /// one area for the time of one value.
    #[cfg(feature = "industrial-mcp")]
    pub fn read_points(&self, points: &[(super::compiler::MemArea, u16)]) -> Option<PointRead> {
        use super::compiler::MemArea;

        // In this order: `finished` never exceeds `started`, so equal numbers
        // mean that nothing was running when the second one was read.
        let finished = self.updates_finished.load(Ordering::SeqCst);
        let started = self.updates_started.load(Ordering::SeqCst);
        if started != finished {
            return None;
        }
        let values = points
            .iter()
            .map(|&(area, index)| match area {
                MemArea::Coil => self.get_coil(index).map(PointValue::Bit),
                MemArea::Discrete => self.get_discrete(index).map(PointValue::Bit),
                MemArea::MemoryBit => self.get_memory_bit(index).map(PointValue::Bit),
                MemArea::Holding => self.get_holding(index).map(PointValue::Word),
                MemArea::InputReg => self.get_input_reg(index).map(PointValue::Word),
                MemArea::MemoryWord => self.get_memory_word(index).map(PointValue::Word),
            })
            .collect();
        let scan_end = self.last_scan_end.load(Ordering::SeqCst);
        let read = PointRead {
            values,
            run_state: self.run_state(),
            fault_code: self.fault_code(),
            scan_count: self.scan_count(),
            last_scan_us: self.last_scan_us(),
            scan_age: (scan_end != 0).then(|| {
                self.created
                    .elapsed()
                    .saturating_sub(std::time::Duration::from_micros(scan_end))
            }),
        };
        // The counterpart of the fence in `begin_update`: no read above may slip
        // past the check below.
        fence(Ordering::SeqCst);
        (self.updates_started.load(Ordering::SeqCst) == started).then_some(read)
    }

    // -------------------------------------------------------------------------
    // Coils
    // -------------------------------------------------------------------------

    pub fn get_coil(&self, addr: u16) -> Result<bool, MemoryError> {
        let coils = self.coils.read();
        coils
            .get(addr as usize)
            .copied()
            .ok_or(MemoryError::OutOfRange { area: "coil", addr })
    }

    pub fn set_coil(&self, addr: u16, value: bool) -> Result<(), MemoryError> {
        let mut coils = self.coils.write();
        let slot = coils
            .get_mut(addr as usize)
            .ok_or(MemoryError::OutOfRange { area: "coil", addr })?;
        *slot = value;
        Ok(())
    }

    /// Set every output Q to 0 under one lock, so no snapshot has half of them.
    /// Modbus reads coils one at a time, so a read that overlaps the clearing
    /// can still mix both.
    pub fn clear_coils(&self) {
        self.coils.write().fill(false);
    }

    /// Holds the coil area, so a test can stall `clear_coils`.
    #[cfg(test)]
    pub(crate) fn hold_coils(&self) -> parking_lot::RwLockReadGuard<'_, Vec<bool>> {
        self.coils.read()
    }

    // -------------------------------------------------------------------------
    // Discrete inputs
    // -------------------------------------------------------------------------

    pub fn get_discrete(&self, addr: u16) -> Result<bool, MemoryError> {
        let di = self.discrete_inputs.read();
        di.get(addr as usize)
            .copied()
            .ok_or(MemoryError::OutOfRange {
                area: "discrete_input",
                addr,
            })
    }

    pub fn set_discrete(&self, addr: u16, value: bool) -> Result<(), MemoryError> {
        let mut di = self.discrete_inputs.write();
        let slot = di.get_mut(addr as usize).ok_or(MemoryError::OutOfRange {
            area: "discrete_input",
            addr,
        })?;
        *slot = value;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Holding registers
    // -------------------------------------------------------------------------

    pub fn get_holding(&self, addr: u16) -> Result<u16, MemoryError> {
        let hr = self.holding_registers.read();
        hr.get(addr as usize)
            .copied()
            .ok_or(MemoryError::OutOfRange {
                area: "holding_register",
                addr,
            })
    }

    pub fn set_holding(&self, addr: u16, value: u16) -> Result<(), MemoryError> {
        let mut hr = self.holding_registers.write();
        let slot = hr.get_mut(addr as usize).ok_or(MemoryError::OutOfRange {
            area: "holding_register",
            addr,
        })?;
        *slot = value;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Input registers
    // -------------------------------------------------------------------------

    pub fn get_input_reg(&self, addr: u16) -> Result<u16, MemoryError> {
        let ir = self.input_registers.read();
        ir.get(addr as usize)
            .copied()
            .ok_or(MemoryError::OutOfRange {
                area: "input_register",
                addr,
            })
    }

    pub fn set_input_reg(&self, addr: u16, value: u16) -> Result<(), MemoryError> {
        let mut ir = self.input_registers.write();
        let slot = ir.get_mut(addr as usize).ok_or(MemoryError::OutOfRange {
            area: "input_register",
            addr,
        })?;
        *slot = value;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Internal memory bits (M)
    // -------------------------------------------------------------------------

    pub fn get_memory_bit(&self, addr: u16) -> Result<bool, MemoryError> {
        let m = self.memory_bits.read();
        m.get(addr as usize)
            .copied()
            .ok_or(MemoryError::OutOfRange {
                area: "memory_bit",
                addr,
            })
    }

    pub fn set_memory_bit(&self, addr: u16, value: bool) -> Result<(), MemoryError> {
        let mut m = self.memory_bits.write();
        let slot = m.get_mut(addr as usize).ok_or(MemoryError::OutOfRange {
            area: "memory_bit",
            addr,
        })?;
        *slot = value;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Internal memory registers (MR)
    // -------------------------------------------------------------------------

    pub fn get_memory_word(&self, addr: u16) -> Result<u16, MemoryError> {
        let m = self.memory_words.read();
        m.get(addr as usize)
            .copied()
            .ok_or(MemoryError::OutOfRange {
                area: "memory_word",
                addr,
            })
    }

    pub fn set_memory_word(&self, addr: u16, value: u16) -> Result<(), MemoryError> {
        let mut m = self.memory_words.write();
        let slot = m.get_mut(addr as usize).ok_or(MemoryError::OutOfRange {
            area: "memory_word",
            addr,
        })?;
        *slot = value;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Timer / counter live image (UI + holding mirror for Modbus/TV/CV)
    // -------------------------------------------------------------------------

    /// Publish timer ET/Q into the dedicated UI image and the holding bank.
    pub fn set_timer_image(&self, index: u16, et: u16, q: bool) -> Result<(), MemoryError> {
        {
            let mut et_v = self.timer_et.write();
            let slot = et_v
                .get_mut(index as usize)
                .ok_or(MemoryError::OutOfRange {
                    area: "timer",
                    addr: index,
                })?;
            *slot = et;
        }
        {
            let mut q_v = self.timer_q.write();
            let slot = q_v.get_mut(index as usize).ok_or(MemoryError::OutOfRange {
                area: "timer_q",
                addr: index,
            })?;
            *slot = q;
        }
        let base = TIMER_HR_BASE.saturating_add(index.saturating_mul(2));
        self.set_holding(base, et)?;
        self.set_holding(base.saturating_add(1), if q { 1 } else { 0 })?;
        Ok(())
    }

    /// Publish counter CV/Q into the dedicated UI image and the holding bank.
    pub fn set_counter_image(&self, index: u16, cv: u16, q: bool) -> Result<(), MemoryError> {
        {
            let mut cv_v = self.counter_cv.write();
            let slot = cv_v
                .get_mut(index as usize)
                .ok_or(MemoryError::OutOfRange {
                    area: "counter",
                    addr: index,
                })?;
            *slot = cv;
        }
        {
            let mut q_v = self.counter_q.write();
            let slot = q_v.get_mut(index as usize).ok_or(MemoryError::OutOfRange {
                area: "counter_q",
                addr: index,
            })?;
            *slot = q;
        }
        let base = COUNTER_HR_BASE.saturating_add(index.saturating_mul(2));
        self.set_holding(base, cv)?;
        self.set_holding(base.saturating_add(1), if q { 1 } else { 0 })?;
        Ok(())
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
        self.scan_count.store(0, Ordering::Relaxed);
        self.last_scan_us.store(0, Ordering::Relaxed);
        self.forget_last_scan();
        self.clear_fault();
        self.set_run_state(PlcRunState::Stop);
        let cycle = self.cycle_ms();
        self.set_cycle_ms(cycle);
    }

    pub fn snapshot(&self) -> MemorySnapshot {
        // Acquire all four process-image locks together in a fixed order so the
        // snapshot is a *coherent* image: coils and registers are cloned while
        // every area is held, so a concurrent single-area write can never tear
        // the snapshot across areas. Writers only ever take one area lock at a
        // time, so this ordering cannot deadlock.
        let coils = self.coils.read();
        let discrete_inputs = self.discrete_inputs.read();
        let holding_registers = self.holding_registers.read();
        let input_registers = self.input_registers.read();
        let memory_bits = self.memory_bits.read();
        let memory_words = self.memory_words.read();
        let timer_et = self.timer_et.read();
        let timer_q = self.timer_q.read();
        let counter_cv = self.counter_cv.read();
        let counter_q = self.counter_q.read();
        MemorySnapshot {
            coils: coils.clone(),
            discrete_inputs: discrete_inputs.clone(),
            holding_registers: holding_registers.clone(),
            input_registers: input_registers.clone(),
            memory_bits: memory_bits.clone(),
            memory_words: memory_words.clone(),
            timer_et: timer_et.clone(),
            timer_q: timer_q.clone(),
            counter_cv: counter_cv.clone(),
            counter_q: counter_q.clone(),
            run_state: self.run_state(),
            scan_count: self.scan_count(),
            last_scan_us: self.last_scan_us(),
            cycle_ms: self.cycle_ms(),
            program_hash: self.program_hash(),
            program_version: self.program_version(),
            fault_code: self.fault_code(),
            fault_message: self.fault_message.read().clone(),
        }
    }

    /// Compact snapshot for high-frequency UI updates (first N of each area).
    /// Prefer [`Self::snapshot_ui`] so engine and IPC stay in lockstep.
    /// Timer/counter images are always sent in full (small fixed banks).
    pub fn snapshot_compact(&self, bit_n: usize, reg_n: usize) -> MemorySnapshot {
        let full = self.snapshot();
        MemorySnapshot {
            coils: full.coils.into_iter().take(bit_n).collect(),
            discrete_inputs: full.discrete_inputs.into_iter().take(bit_n).collect(),
            holding_registers: full.holding_registers.into_iter().take(reg_n).collect(),
            input_registers: full
                .input_registers
                .into_iter()
                .take(COMPACT_INPUT_REG_COUNT)
                .collect(),
            memory_bits: full.memory_bits.into_iter().take(bit_n).collect(),
            memory_words: full.memory_words.into_iter().take(reg_n).collect(),
            // Always full T/C image so online FB glyphs see ET/CV.
            timer_et: full.timer_et,
            timer_q: full.timer_q,
            counter_cv: full.counter_cv,
            counter_q: full.counter_q,
            ..full
        }
    }

    /// Canonical compact image for live UI (engine events + IPC).
    pub fn snapshot_ui(&self) -> MemorySnapshot {
        self.snapshot_compact(COMPACT_BIT_COUNT, COMPACT_WORD_COUNT)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("address out of range in {area}: {addr}")]
    OutOfRange { area: &'static str, addr: u16 },
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn coil_roundtrip() {
        let m = PlcMemory::new();
        m.set_coil(10, true).unwrap();
        assert!(m.get_coil(10).unwrap());
        assert!(!m.get_coil(11).unwrap());
    }

    #[test]
    fn clear_coils_resets_only_outputs() {
        let m = PlcMemory::new();
        let last = (COIL_COUNT - 1) as u16;
        m.set_coil(0, true).unwrap();
        m.set_coil(last, true).unwrap();
        m.set_discrete(1, true).unwrap();
        m.set_memory_bit(2, true).unwrap();
        m.set_holding(3, 33).unwrap();
        m.set_memory_word(4, 44).unwrap();
        m.set_input_reg(10, 55).unwrap();

        m.clear_coils();

        assert!(m.snapshot().coils.iter().all(|c| !c));
        assert!(m.get_discrete(1).unwrap());
        assert!(m.get_memory_bit(2).unwrap());
        assert_eq!(m.get_holding(3).unwrap(), 33);
        assert_eq!(m.get_memory_word(4).unwrap(), 44);
        assert_eq!(m.get_input_reg(10).unwrap(), 55);
    }

    #[test]
    fn timer_image_appears_in_ui_snapshot() {
        let m = PlcMemory::new();
        m.set_timer_image(3, 450, true).unwrap();
        let snap = m.snapshot_ui();
        assert_eq!(snap.timer_et[3], 450);
        assert!(snap.timer_q[3]);
        // Holding bank mirror for MOVE TV3 → R…
        assert_eq!(m.get_holding(TIMER_HR_BASE + 6).unwrap(), 450);
        assert_eq!(m.get_holding(TIMER_HR_BASE + 7).unwrap(), 1);
    }

    #[test]
    fn counter_image_appears_in_ui_snapshot() {
        let m = PlcMemory::new();
        m.set_counter_image(2, 7, false).unwrap();
        let snap = m.snapshot_ui();
        assert_eq!(snap.counter_cv[2], 7);
        assert!(!snap.counter_q[2]);
        assert_eq!(m.get_holding(COUNTER_HR_BASE + 4).unwrap(), 7);
    }

    #[test]
    fn holding_bounds() {
        let m = PlcMemory::new();
        assert!(m.get_holding(HOLDING_REGISTER_COUNT as u16).is_err());
    }

    #[test]
    fn cycle_clamped() {
        let m = PlcMemory::new();
        m.set_cycle_ms(1);
        assert_eq!(m.cycle_ms(), 5);
        m.set_cycle_ms(500);
        assert_eq!(m.cycle_ms(), 100);
    }

    #[test]
    fn snapshot_is_coherent_across_areas() {
        let m = PlcMemory::new();
        m.set_coil(1, true).unwrap();
        m.set_discrete(2, true).unwrap();
        m.set_holding(3, 0xBEEF).unwrap();
        m.set_input_reg(4, 0x1234).unwrap();

        let snap = m.snapshot();
        assert_eq!(snap.coils.len(), COIL_COUNT);
        assert_eq!(snap.discrete_inputs.len(), DISCRETE_INPUT_COUNT);
        assert_eq!(snap.holding_registers.len(), HOLDING_REGISTER_COUNT);
        assert_eq!(snap.input_registers.len(), INPUT_REGISTER_COUNT);
        assert!(snap.coils[1]);
        assert!(snap.discrete_inputs[2]);
        assert_eq!(snap.holding_registers[3], 0xBEEF);
        assert_eq!(snap.input_registers[4], 0x1234);
    }

    #[test]
    fn concurrent_writes_never_deadlock_snapshot() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let m = PlcMemory::new().into_arc();
        let stop = Arc::new(AtomicBool::new(false));

        let mw = Arc::clone(&m);
        let sw = Arc::clone(&stop);
        let writer = std::thread::spawn(move || {
            let mut i: u16 = 0;
            while !sw.load(Ordering::Relaxed) {
                let _ = mw.set_coil(i % 64, i.is_multiple_of(2));
                let _ = mw.set_holding(i % 64, i);
                i = i.wrapping_add(1);
            }
        });

        // Many snapshots concurrent with writes must always complete.
        for _ in 0..2000 {
            let s = m.snapshot();
            assert_eq!(s.coils.len(), COIL_COUNT);
        }
        stop.store(true, Ordering::Relaxed);
        writer.join().unwrap();
    }
}
