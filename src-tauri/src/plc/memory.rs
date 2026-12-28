//! =============================================================================
//! PlcMemory — thread-safe shared process image for the PLC scan engine
//! and Modbus TCP slave. Military/medical-grade: no panic on bounds,
//! checked arithmetic at the engine layer, snapshot for SCADA/UI.
//! =============================================================================

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use super::compiler::MemArea;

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

/// One active force on the process image: a value that overrides reads (and
/// therefore the scan, snapshots and Modbus) until it is released.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForceRecord {
    pub area: MemArea,
    pub index: u16,
    /// Bit 0–15 inside a word area; absent for whole words and bit areas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit: Option<u8>,
    pub value: u16,
}

type ForceKey = (MemArea, u16, Option<u8>);

/// Overlay a forced holding word on a timer/counter 512-word bank.
fn apply_block_force(slot: usize, value: u16, base: u16, values: &mut [u16], flags: &mut [bool]) {
    let base = base as usize;
    if slot < base || slot >= base + 512 {
        return;
    }
    let offset = slot - base;
    let index = offset / 2;
    if offset.is_multiple_of(2) {
        if let Some(v) = values.get_mut(index) {
            *v = value;
        }
    } else if let Some(v) = flags.get_mut(index) {
        *v = value != 0;
    }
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
    /// Active Force Mode overrides. Underlying memory keeps its own value, so
    /// releasing a force gives control back to the scan without losing it.
    forces: parking_lot::RwLock<BTreeMap<ForceKey, u16>>,
    /// Fast check so the scan path skips the force lock when none are active.
    has_forces: AtomicBool,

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointValue {
    Bit(bool),
    Word(u16),
}

/// Chosen points of the process image, all from the same state of it.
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
            forces: parking_lot::RwLock::new(BTreeMap::new()),
            has_forces: AtomicBool::new(false),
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
                MemArea::Constant => Err(MemoryError::NotMemory),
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
    // Force Mode — values that override the process image until released
    // -------------------------------------------------------------------------

    fn force_limit(area: MemArea) -> (&'static str, usize) {
        match area {
            MemArea::Coil => ("coil", COIL_COUNT),
            MemArea::Discrete => ("discrete_input", DISCRETE_INPUT_COUNT),
            MemArea::Holding => ("holding_register", HOLDING_REGISTER_COUNT),
            MemArea::InputReg => ("input_register", INPUT_REGISTER_COUNT),
            MemArea::MemoryBit => ("memory_bit", MEMORY_BIT_COUNT),
            MemArea::MemoryWord => ("memory_word", MEMORY_WORD_COUNT),
            // No index is inside it, so nothing can force a constant.
            MemArea::Constant => ("constant", 0),
        }
    }

    fn forced_value(&self, area: MemArea, index: u16, bit: Option<u8>) -> Option<u16> {
        self.forces.read().get(&(area, index, bit)).copied()
    }

    fn forced_word(&self, area: MemArea, index: u16, raw: u16) -> u16 {
        let forces = self.forces.read();
        let mut out = forces.get(&(area, index, None)).copied().unwrap_or(raw);
        for bit in 0..16u8 {
            if let Some(&value) = forces.get(&(area, index, Some(bit))) {
                let mask = 1u16 << bit;
                if value != 0 {
                    out |= mask;
                } else {
                    out &= !mask;
                }
            }
        }
        out
    }

    /// Override one bit, whole word or register. Validates the address and value
    /// before anything changes, so an error leaves the forces untouched.
    pub fn set_force(
        &self,
        area: MemArea,
        index: u16,
        bit: Option<u8>,
        value: u16,
    ) -> Result<(), MemoryError> {
        let (label, limit) = Self::force_limit(area);
        if index as usize >= limit {
            return Err(MemoryError::OutOfRange {
                area: label,
                addr: index,
            });
        }
        let is_bit_area = matches!(area, MemArea::Coil | MemArea::Discrete | MemArea::MemoryBit);
        if is_bit_area {
            if bit.is_some() {
                return Err(MemoryError::InvalidForceBit {
                    area: label,
                    bit: bit.unwrap_or(0),
                });
            }
            if value > 1 {
                return Err(MemoryError::InvalidForceValue { area: label, value });
            }
        } else {
            if let Some(b) = bit {
                if b >= 16 {
                    return Err(MemoryError::InvalidForceBit {
                        area: label,
                        bit: b,
                    });
                }
                if value > 1 {
                    return Err(MemoryError::InvalidForceValue { area: label, value });
                }
            }
        }
        self.forces.write().insert((area, index, bit), value);
        self.has_forces.store(true, Ordering::Release);
        Ok(())
    }

    /// Releases one force; `true` when it was active.
    pub fn release_force(&self, area: MemArea, index: u16, bit: Option<u8>) -> bool {
        let mut forces = self.forces.write();
        let removed = forces.remove(&(area, index, bit)).is_some();
        if forces.is_empty() {
            self.has_forces.store(false, Ordering::Release);
        }
        removed
    }

    pub fn release_all_forces(&self) -> usize {
        let mut forces = self.forces.write();
        let removed = forces.len();
        forces.clear();
        self.has_forces.store(false, Ordering::Release);
        removed
    }

    pub fn forces(&self) -> Vec<ForceRecord> {
        self.forces
            .read()
            .iter()
            .map(|(&(area, index, bit), &value)| ForceRecord {
                area,
                index,
                bit,
                value,
            })
            .collect()
    }

    // -------------------------------------------------------------------------
    // Coils
    // -------------------------------------------------------------------------

    pub fn get_coil(&self, addr: u16) -> Result<bool, MemoryError> {
        if self.has_forces.load(Ordering::Acquire) {
            if let Some(value) = self.forced_value(MemArea::Coil, addr, None) {
                return Ok(value != 0);
            }
        }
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
        if self.has_forces.load(Ordering::Acquire) {
            if let Some(value) = self.forced_value(MemArea::Discrete, addr, None) {
                return Ok(value != 0);
            }
        }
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
        let raw = {
            let hr = self.holding_registers.read();
            hr.get(addr as usize)
                .copied()
                .ok_or(MemoryError::OutOfRange {
                    area: "holding_register",
                    addr,
                })?
        };
        if !self.has_forces.load(Ordering::Acquire) {
            return Ok(raw);
        }
        Ok(self.forced_word(MemArea::Holding, addr, raw))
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
        let raw = {
            let ir = self.input_registers.read();
            ir.get(addr as usize)
                .copied()
                .ok_or(MemoryError::OutOfRange {
                    area: "input_register",
                    addr,
                })?
        };
        if !self.has_forces.load(Ordering::Acquire) {
            return Ok(raw);
        }
        Ok(self.forced_word(MemArea::InputReg, addr, raw))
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
        if self.has_forces.load(Ordering::Acquire) {
            if let Some(value) = self.forced_value(MemArea::MemoryBit, addr, None) {
                return Ok(value != 0);
            }
        }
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
        let raw = {
            let m = self.memory_words.read();
            m.get(addr as usize)
                .copied()
                .ok_or(MemoryError::OutOfRange {
                    area: "memory_word",
                    addr,
                })?
        };
        if !self.has_forces.load(Ordering::Acquire) {
            return Ok(raw);
        }
        Ok(self.forced_word(MemArea::MemoryWord, addr, raw))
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
        let mut timer_et = self.timer_et.read().clone();
        let mut timer_q = self.timer_q.read().clone();
        let mut counter_cv = self.counter_cv.read().clone();
        let mut counter_q = self.counter_q.read().clone();
        let mut coils = coils.clone();
        let mut discrete_inputs = discrete_inputs.clone();
        let mut holding_registers = holding_registers.clone();
        let mut input_registers = input_registers.clone();
        let mut memory_bits = memory_bits.clone();
        let mut memory_words = memory_words.clone();
        // Apply active forces to the snapshot without changing the underlying
        // process image, exactly as the getters do for the engine and Modbus.
        let active_forces = self
            .has_forces
            .load(Ordering::Acquire)
            .then(|| self.forces.read());
        for (&(area, index, bit), &value) in active_forces.iter().flat_map(|f| f.iter()) {
            let slot = index as usize;
            match (area, bit) {
                (MemArea::Coil, _) => {
                    if let Some(v) = coils.get_mut(slot) {
                        *v = value != 0;
                    }
                }
                (MemArea::Discrete, _) => {
                    if let Some(v) = discrete_inputs.get_mut(slot) {
                        *v = value != 0;
                    }
                }
                (MemArea::MemoryBit, _) => {
                    if let Some(v) = memory_bits.get_mut(slot) {
                        *v = value != 0;
                    }
                }
                (MemArea::Holding, None) => {
                    if let Some(v) = holding_registers.get_mut(slot) {
                        *v = value;
                    }
                    // Timer/counter values live in their own image and are mirrored
                    // into the holding bank; a forced TV/T or CV/C word changes both.
                    apply_block_force(slot, value, TIMER_HR_BASE, &mut timer_et, &mut timer_q);
                    apply_block_force(
                        slot,
                        value,
                        COUNTER_HR_BASE,
                        &mut counter_cv,
                        &mut counter_q,
                    );
                }
                (MemArea::MemoryWord, None) => {
                    if let Some(v) = memory_words.get_mut(slot) {
                        *v = value;
                    }
                }
                (MemArea::InputReg, None) => {
                    if let Some(v) = input_registers.get_mut(slot) {
                        *v = value;
                    }
                }
                (area @ (MemArea::Holding | MemArea::MemoryWord | MemArea::InputReg), Some(b))
                    if b < 16 =>
                {
                    let vector: &mut Vec<u16> = match area {
                        MemArea::Holding => &mut holding_registers,
                        MemArea::MemoryWord => &mut memory_words,
                        _ => &mut input_registers,
                    };
                    if let Some(word) = vector.get_mut(slot) {
                        let mask = 1u16 << b;
                        if value != 0 {
                            *word |= mask;
                        } else {
                            *word &= !mask;
                        }
                    }
                }
                _ => {}
            }
        }
        MemorySnapshot {
            coils,
            discrete_inputs,
            holding_registers,
            input_registers,
            memory_bits,
            memory_words,
            timer_et,
            timer_q,
            counter_cv,
            counter_q,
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
    #[error("invalid force value {value} for {area}")]
    InvalidForceValue { area: &'static str, value: u16 },
    #[error("invalid force bit {bit} for {area}")]
    InvalidForceBit { area: &'static str, bit: u8 },
    #[error("a constant is not in the memory")]
    NotMemory,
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
    fn force_overrides_process_image_and_release_restores_it() {
        let m = PlcMemory::new();
        m.set_coil(5, false).unwrap();
        m.set_holding(20, 10).unwrap();
        m.set_discrete(1, false).unwrap();

        m.set_force(MemArea::Coil, 5, None, 1).unwrap();
        m.set_force(MemArea::Holding, 20, None, 123).unwrap();
        m.set_force(MemArea::Discrete, 1, None, 1).unwrap();
        assert!(m.get_coil(5).unwrap());
        assert_eq!(m.get_holding(20).unwrap(), 123);
        assert!(m.get_discrete(1).unwrap());
        assert_eq!(m.forces().len(), 3);
        let snap = m.snapshot();
        assert!(snap.coils[5]);
        assert_eq!(snap.holding_registers[20], 123);
        assert!(snap.discrete_inputs[1]);

        // A write during Force Mode updates the underlying value but stays hidden.
        m.set_holding(20, 55).unwrap();
        assert_eq!(m.get_holding(20).unwrap(), 123);
        assert!(m.release_force(MemArea::Coil, 5, None));
        assert!(m.release_force(MemArea::Holding, 20, None));
        assert!(!m.get_coil(5).unwrap());
        assert_eq!(m.get_holding(20).unwrap(), 55);
        assert_eq!(m.release_all_forces(), 1);
        assert!(m.forces().is_empty());
    }

    #[test]
    fn bit_force_overlays_one_bit_and_invalid_force_changes_nothing() {
        let m = PlcMemory::new();
        m.set_holding(20, 0).unwrap();
        m.set_force(MemArea::Holding, 20, Some(3), 1).unwrap();
        assert_eq!(m.get_holding(20).unwrap(), 1 << 3);
        m.set_force(MemArea::Holding, 20, Some(3), 0).unwrap();
        assert_eq!(m.get_holding(20).unwrap(), 0);

        assert!(m.set_force(MemArea::Coil, 4096, None, 1).is_err());
        assert!(m.set_force(MemArea::Coil, 0, None, 2).is_err());
        assert!(m.set_force(MemArea::Holding, 0, Some(16), 1).is_err());
        assert!(m.set_force(MemArea::Holding, 0, Some(0), 2).is_err());
        assert_eq!(m.forces().len(), 1);
    }

    #[test]
    fn force_on_block_banks_overlays_timer_and_counter_images() {
        let m = PlcMemory::new();
        let timer_et = TIMER_HR_BASE + 2 * 3;
        let timer_q = timer_et + 1;
        let counter_cv = COUNTER_HR_BASE + 2 * 2;
        let counter_q = counter_cv + 1;

        m.set_force(MemArea::Holding, timer_et, None, 4321).unwrap();
        m.set_force(MemArea::Holding, timer_q, None, 1).unwrap();
        m.set_force(MemArea::Holding, counter_cv, None, 77).unwrap();
        m.set_force(MemArea::Holding, counter_q, None, 1).unwrap();

        let snap = m.snapshot();
        assert_eq!(snap.timer_et[3], 4321);
        assert!(snap.timer_q[3]);
        assert_eq!(snap.counter_cv[2], 77);
        assert!(snap.counter_q[2]);
        assert_eq!(snap.holding_registers[timer_et as usize], 4321);

        m.release_force(MemArea::Holding, timer_et, None);
        let snap = m.snapshot();
        assert_eq!(snap.timer_et[3], 0);
        assert!(snap.timer_q[3]);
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
