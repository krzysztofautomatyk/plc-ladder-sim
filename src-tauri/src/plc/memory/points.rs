//! Many values of one moment, for clients.

use super::*;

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
impl PlcMemory {
    /// Reads the points if no update runs meanwhile, else gives nothing and the
    /// caller tries again. An update never waits for this, apart from the lock of
    /// one area for the time of one value.
    pub fn read_points(
        &self,
        points: &[(crate::plc::compiler::MemArea, u16)],
    ) -> Option<PointRead> {
        use crate::plc::compiler::MemArea;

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
}
