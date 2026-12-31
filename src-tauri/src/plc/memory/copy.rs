//! A second process image with the values of the first.

use super::*;

impl PlcMemory {
    /// An image of its own with the same values and forces, to try a program on. The run state
    /// and the counters of the scans are not part of it. The caller holds `scan_gate`.
    pub fn copy(&self) -> Self {
        let out = Self::new();
        out.coils.write().clone_from(&self.coils.read());
        out.discrete_inputs
            .write()
            .clone_from(&self.discrete_inputs.read());
        out.holding_registers
            .write()
            .clone_from(&self.holding_registers.read());
        out.input_registers
            .write()
            .clone_from(&self.input_registers.read());
        out.memory_bits.write().clone_from(&self.memory_bits.read());
        out.memory_words
            .write()
            .clone_from(&self.memory_words.read());
        out.timer_et.write().clone_from(&self.timer_et.read());
        out.timer_q.write().clone_from(&self.timer_q.read());
        out.counter_cv.write().clone_from(&self.counter_cv.read());
        out.counter_q.write().clone_from(&self.counter_q.read());
        out.forces.write().clone_from(&self.forces.read());
        let forced = self.has_forces.load(Ordering::SeqCst);
        out.has_forces.store(forced, Ordering::SeqCst);
        out.set_cycle_ms(self.cycle_ms());
        out
    }
}
