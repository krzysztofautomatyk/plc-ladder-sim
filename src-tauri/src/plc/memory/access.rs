//! Reading and writing one value of one area.

use super::*;

impl PlcMemory {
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

    /// Changes one bit of a word in one step. The word is the one in the memory: a forced
    /// value lies above it and must not become part of it, and a write that arrives from
    /// Modbus at the same time is not lost.
    pub fn set_word_bit(
        &self,
        area: MemArea,
        addr: u16,
        bit: u8,
        value: bool,
    ) -> Result<(), MemoryError> {
        let (words, area) = self.words(area, addr)?;
        let mut words = words.write();
        let word = words
            .get_mut(addr as usize)
            .ok_or(MemoryError::OutOfRange { area, addr })?;
        let mask = 1u16 << bit.min(15);
        *word = if value { *word | mask } else { *word & !mask };
        Ok(())
    }

    /// Writes a 32-bit number, upper word first, under one lock, so that a reader
    /// of the whole area never gets half of it. Nothing is written when only one
    /// word fits.
    pub fn set_two_words(
        &self,
        area: MemArea,
        addr: u16,
        value: [u16; 2],
    ) -> Result<(), MemoryError> {
        let (words, area) = self.words(area, addr)?;
        let mut words = words.write();
        let first = usize::from(addr);
        words
            .get_mut(first..first + 2)
            .ok_or(MemoryError::OutOfRange { area, addr })?
            .copy_from_slice(&value);
        Ok(())
    }

    fn words(
        &self,
        area: MemArea,
        addr: u16,
    ) -> Result<(&parking_lot::RwLock<Vec<u16>>, &'static str), MemoryError> {
        match area {
            MemArea::Holding => Ok((&self.holding_registers, "holding_register")),
            MemArea::InputReg => Ok((&self.input_registers, "input_register")),
            MemArea::MemoryWord => Ok((&self.memory_words, "memory_word")),
            _ => Err(MemoryError::OutOfRange { area: "word", addr }),
        }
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
}
