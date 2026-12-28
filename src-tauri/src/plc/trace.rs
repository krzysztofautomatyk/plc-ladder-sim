//! =============================================================================
//! Signal trace — values of a few points after every scan, for the time chart.
//! The window redraws a few times a second and would miss a pulse of one scan,
//! so the scan thread keeps the samples and the window collects them.
//! =============================================================================

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::compiler::MemArea;
use super::memory::{MemoryError, PlcMemory};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Most points recorded at once.
pub const MAX_TRACE_POINTS: usize = 16;

/// Samples kept: a minute at the shortest cycle of 5 ms.
const MAX_SAMPLES: usize = 12_000;

/// Most samples given at once, so that a reader holds the lock only briefly.
const MAX_READ: usize = 2_000;

/// Longest time a scan waits for the window to finish its copy. After it the
/// sample is given up, never the scan.
const LOCK_LIMIT: Duration = Duration::from_millis(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TracePoint {
    pub area: MemArea,
    pub index: u16,
    /// Bit 0–15 of a word.
    #[serde(default)]
    pub bit: Option<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum TraceError {
    #[error("too many signals: {0}, at most {MAX_TRACE_POINTS}")]
    TooMany(usize),
    #[error("{0}")]
    Memory(#[from] MemoryError),
}

struct Sample {
    /// Time since the recording began.
    ms: u32,
    /// The first one after a break, with nothing known about the time before.
    start: bool,
    /// `None` from before the point was chosen.
    values: Vec<Option<u16>>,
}

struct Recording {
    /// Raised with every choice of points, so that a reader notices it.
    id: u64,
    points: Vec<TracePoint>,
    since: Instant,
    samples: VecDeque<Sample>,
    /// Number of the oldest sample kept.
    first: u64,
}

/// Samples `next - ms.len()` to `next`, one row of `values` for each point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceRead {
    pub id: u64,
    /// To ask with the next time.
    pub next: u64,
    /// There are more to ask for at once.
    pub more: bool,
    pub ms: Vec<u32>,
    /// Positions in `ms` that follow a break.
    pub starts: Vec<usize>,
    pub values: Vec<Vec<Option<u16>>>,
}

pub struct Trace {
    /// Lets a scan pass without a lock when nothing is recorded.
    on: AtomicBool,
    /// The next sample follows a break. Outside the lock, so it is never missed.
    broken: AtomicBool,
    recording: Mutex<Recording>,
}

impl Default for Trace {
    fn default() -> Self {
        Self {
            on: AtomicBool::new(false),
            broken: AtomicBool::new(true),
            recording: Mutex::new(Recording {
                id: 0,
                points: Vec::new(),
                since: Instant::now(),
                samples: VecDeque::new(),
                first: 0,
            }),
        }
    }
}

fn value_of(memory: &PlcMemory, point: TracePoint) -> Result<u16, MemoryError> {
    let word = match point.area {
        MemArea::Coil => return memory.get_coil(point.index).map(u16::from),
        MemArea::Discrete => return memory.get_discrete(point.index).map(u16::from),
        MemArea::MemoryBit => return memory.get_memory_bit(point.index).map(u16::from),
        MemArea::Holding => memory.get_holding(point.index)?,
        MemArea::InputReg => memory.get_input_reg(point.index)?,
        MemArea::MemoryWord => memory.get_memory_word(point.index)?,
        MemArea::Constant => return Err(MemoryError::NotMemory),
    };
    Ok(match point.bit {
        Some(bit) => (word >> bit.min(15)) & 1,
        None => word,
    })
}

impl Trace {
    /// Record these points from now on. Points recorded before keep their
    /// samples. No points end the recording. An error changes nothing.
    pub fn choose(&self, memory: &PlcMemory, points: Vec<TracePoint>) -> Result<u64, TraceError> {
        if points.len() > MAX_TRACE_POINTS {
            return Err(TraceError::TooMany(points.len()));
        }
        for &point in &points {
            value_of(memory, point)?;
        }
        let mut rec = self.recording.lock();
        self.on.store(!points.is_empty(), Ordering::Release);
        rec.id += 1;
        let old = std::mem::take(&mut rec.points);
        if points.iter().any(|p| old.contains(p)) {
            let from: Vec<Option<usize>> = points
                .iter()
                .map(|p| old.iter().position(|o| o == p))
                .collect();
            for sample in &mut rec.samples {
                sample.values = from
                    .iter()
                    .map(|i| i.and_then(|i| sample.values.get(i).copied().flatten()))
                    .collect();
            }
        } else {
            rec.since = Instant::now();
            rec.samples = VecDeque::new();
            rec.first = 0;
            self.broken.store(true, Ordering::Release);
        }
        rec.points = points;
        Ok(rec.id)
    }

    /// Keeps one sample. Called by the scan thread, which it holds up for
    /// `LOCK_LIMIT` at most and never makes fail.
    pub(super) fn record(&self, memory: &PlcMemory) {
        self.record_at(memory, Instant::now());
    }

    fn record_at(&self, memory: &PlcMemory, now: Instant) {
        if !self.on.load(Ordering::Acquire) {
            return;
        }
        let Some(mut rec) = self.recording.try_lock_for(LOCK_LIMIT) else {
            return;
        };
        if rec.samples.len() >= MAX_SAMPLES {
            rec.samples.pop_front();
            rec.first += 1;
        }
        let values = rec
            .points
            .iter()
            // The addresses were read when they were chosen, so this never fails.
            .map(|&point| value_of(memory, point).ok())
            .collect();
        let sample = Sample {
            ms: now
                .saturating_duration_since(rec.since)
                .as_millis()
                .try_into()
                .unwrap_or(u32::MAX),
            start: self.broken.swap(false, Ordering::AcqRel),
            values,
        };
        rec.samples.push_back(sample);
    }

    /// Outside RUN nothing is recorded: the next sample follows a break.
    pub(super) fn pause(&self) {
        self.broken.store(true, Ordering::Release);
    }

    /// Samples from number `from` on, or from the oldest one kept.
    pub fn read(&self, from: u64) -> TraceRead {
        let rec = self.recording.lock();
        // A number from another recording may lie beyond this one.
        let skip = from.saturating_sub(rec.first).min(rec.samples.len() as u64) as usize;
        let count = (rec.samples.len() - skip).min(MAX_READ);
        let part = || rec.samples.iter().skip(skip).take(count);
        TraceRead {
            id: rec.id,
            next: rec.first + (skip + count) as u64,
            more: skip + count < rec.samples.len(),
            ms: part().map(|s| s.ms).collect(),
            starts: part()
                .enumerate()
                .filter_map(|(i, s)| s.start.then_some(i))
                .collect(),
            values: (0..rec.points.len())
                .map(|p| part().map(|s| s.values.get(p).copied().flatten()).collect())
                .collect(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn point(area: MemArea, index: u16) -> TracePoint {
        TracePoint {
            area,
            index,
            bit: None,
        }
    }

    fn some<const N: usize>(values: [u16; N]) -> Vec<Option<u16>> {
        values.map(Some).to_vec()
    }

    #[test]
    fn keeps_a_pulse_of_one_scan_and_gives_only_new_samples() {
        let (mem, trace) = (PlcMemory::new(), Trace::default());
        let id = trace
            .choose(
                &mem,
                vec![point(MemArea::Coil, 0), point(MemArea::Holding, 7)],
            )
            .unwrap();
        for (q, r) in [(false, 1), (true, 2), (false, 3)] {
            mem.set_coil(0, q).unwrap();
            mem.set_holding(7, r).unwrap();
            trace.record(&mem);
        }
        let all = trace.read(0);
        assert_eq!((all.id, all.next, all.ms.len()), (id, 3, 3));
        assert_eq!(all.values, vec![some([0, 1, 0]), some([1, 2, 3])]);
        assert_eq!(all.starts, vec![0]);
        assert_eq!(trace.read(2).values, vec![some([0]), some([3])]);
        assert!(trace.read(3).ms.is_empty());
        assert!(trace.read(99).ms.is_empty());
    }

    #[test]
    fn reads_one_bit_of_a_word() {
        let (mem, trace) = (PlcMemory::new(), Trace::default());
        mem.set_holding(3, 0b1000).unwrap();
        let bits = [2, 3].map(|bit| TracePoint {
            bit: Some(bit),
            ..point(MemArea::Holding, 3)
        });
        trace.choose(&mem, bits.to_vec()).unwrap();
        trace.record(&mem);
        assert_eq!(trace.read(0).values, vec![some([0]), some([1])]);
    }

    #[test]
    fn refuses_bad_points_and_keeps_recording_the_old_ones() {
        let (mem, trace) = (PlcMemory::new(), Trace::default());
        trace.choose(&mem, vec![point(MemArea::Coil, 0)]).unwrap();
        trace.record(&mem);
        let far = trace.choose(&mem, vec![point(MemArea::Coil, u16::MAX)]);
        assert!(matches!(far, Err(TraceError::Memory(_))));
        let many = trace.choose(&mem, vec![point(MemArea::Coil, 0); MAX_TRACE_POINTS + 1]);
        assert!(matches!(many, Err(TraceError::TooMany(_))));
        trace.record(&mem);
        assert_eq!(trace.read(0).ms.len(), 2);
    }

    #[test]
    fn a_point_added_later_leaves_the_history_of_the_others() {
        let (mem, trace) = (PlcMemory::new(), Trace::default());
        let [a, b] = [0, 1].map(|i| point(MemArea::MemoryBit, i));
        mem.set_memory_bit(0, true).unwrap();
        mem.set_memory_bit(1, true).unwrap();
        trace.choose(&mem, vec![a]).unwrap();
        trace.record(&mem);
        trace.choose(&mem, vec![b, a]).unwrap();
        trace.record(&mem);
        let read = trace.read(0);
        assert_eq!(read.values, vec![vec![None, Some(1)], some([1, 1])]);
        assert_eq!(read.starts, vec![0]);
    }

    #[test]
    fn forgets_the_oldest_samples_and_stops_without_points() {
        let (mem, trace) = (PlcMemory::new(), Trace::default());
        trace.choose(&mem, vec![point(MemArea::Coil, 0)]).unwrap();
        for _ in 0..MAX_SAMPLES + 5 {
            trace.record(&mem);
        }
        let (mut next, mut count) = (0, 0);
        loop {
            let read = trace.read(next);
            count += read.ms.len();
            next = read.next;
            if !read.more {
                break;
            }
        }
        assert_eq!((count, next), (MAX_SAMPLES, MAX_SAMPLES as u64 + 5));
        trace.choose(&mem, Vec::new()).unwrap();
        trace.record(&mem);
        assert!(trace.read(0).ms.is_empty());
    }

    #[test]
    fn marks_the_break_after_a_pause() {
        let (mem, trace) = (PlcMemory::new(), Trace::default());
        trace.choose(&mem, vec![point(MemArea::Coil, 0)]).unwrap();
        trace.record(&mem);
        trace.record(&mem);
        trace.pause();
        trace.record(&mem);
        assert_eq!(trace.read(0).starts, vec![0, 2]);
        // Positions count from the first sample given.
        assert_eq!(trace.read(1).starts, vec![1]);
    }

    #[test]
    fn a_reader_that_holds_the_lock_costs_a_sample_and_not_the_scan() {
        let (mem, trace) = (PlcMemory::new(), Trace::default());
        trace.choose(&mem, vec![point(MemArea::Coil, 0)]).unwrap();
        let held = trace.recording.lock();
        // Would never return if the scan waited for the lock.
        std::thread::scope(|s| {
            s.spawn(|| trace.record(&mem)).join().unwrap();
        });
        drop(held);
        assert!(trace.read(0).ms.is_empty());
    }
}
