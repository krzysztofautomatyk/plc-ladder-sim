//! Ranges of registers read and written as one state, for the retained memory.

use super::*;

/// An area, its first register and how many.
pub type Block = (MemArea, u16, u16);

impl PlcMemory {
    /// The registers between two scans, with the number of the scan before. Forces count: what
    /// the program reads is what is there.
    pub fn read_blocks(&self, blocks: &[Block]) -> Result<(u64, Vec<Vec<u16>>), MemoryError> {
        let _gate = self.scan_gate.lock();
        let read = |&(area, first, count): &Block| {
            (0..count)
                .map(|i| match area {
                    MemArea::Holding => self.get_holding(first.saturating_add(i)),
                    MemArea::MemoryWord => self.get_memory_word(first.saturating_add(i)),
                    _ => Err(MemoryError::NotMemory),
                })
                .collect()
        };
        let values = blocks.iter().map(read).collect::<Result<_, _>>()?;
        Ok((self.scan_count(), values))
    }

    /// Puts the registers back. The caller has checked the ranges; no scan sees half of them.
    pub fn write_blocks(&self, blocks: &[Block], values: &[Vec<u16>]) -> Result<(), MemoryError> {
        let _gate = self.scan_gate.lock();
        let _update = self.begin_update();
        for (&(area, first, _), values) in blocks.iter().zip(values) {
            for (i, &value) in (0u16..).zip(values) {
                match area {
                    MemArea::Holding => self.set_holding(first.saturating_add(i), value)?,
                    MemArea::MemoryWord => self.set_memory_word(first.saturating_add(i), value)?,
                    _ => return Err(MemoryError::NotMemory),
                }
            }
        }
        Ok(())
    }
}
