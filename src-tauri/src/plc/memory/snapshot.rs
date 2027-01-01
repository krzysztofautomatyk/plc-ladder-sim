//! The memory as the window shows it.

use super::*;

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
impl PlcMemory {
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
        self.snapshot_compact(
            self.shown.0.load(Ordering::Relaxed),
            self.shown.1.load(Ordering::Relaxed),
        )
    }

    /// The window shows what a project may use, so its live image is as long as the allocation,
    /// and never shorter than without a project.
    pub fn show_allocated(&self, bits: u16, words: u16) {
        let longer = |n: u16, least: usize| usize::from(n).max(least);
        self.shown
            .0
            .store(longer(bits, COMPACT_BIT_COUNT), Ordering::Relaxed);
        self.shown
            .1
            .store(longer(words, COMPACT_WORD_COUNT), Ordering::Relaxed);
    }
}
