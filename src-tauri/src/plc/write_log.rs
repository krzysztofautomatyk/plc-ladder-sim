//! Audit trail of Modbus writes, without one entry per request.
//!
//! A client can write many times a second. The first write is recorded at once
//! and the following ones are only counted; the count is recorded once per
//! `REPORT_PERIOD` and when the server ends. `Tally` is that rule, with the
//! time as an argument. `WriteLog` puts it, behind one lock, in front of the
//! audit trail. The Modbus server thread takes that lock; the scan never does.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::memory::PlcMemory;
use super::modbus_map::{ResolvedBit, ResolvedReg};
use crate::audit::AuditTrail;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The shortest time between two counts of one series.
pub const REPORT_PERIOD: Duration = Duration::from_secs(60);

/// What is counted. Each kind has at most one series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A write request that was accepted and changed something.
    Written,
}

/// What `Tally::note` asks the caller to record.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Noted {
    /// Counts that became due, to be recorded before anything else.
    pub counts: Vec<(Kind, u64)>,
    /// The event started a series, so it gets an entry of its own.
    pub first: bool,
}

/// The series of all kinds.
pub struct Tally {
    period: Duration,
}

impl Tally {
    pub fn new(period: Duration) -> Self {
        Self { period }
    }

    /// Counts that are due at `now`.
    pub fn tick(&mut self, _now: Instant) -> Vec<(Kind, u64)> {
        Vec::new()
    }

    /// Takes `amount` events of `kind`.
    pub fn note(&mut self, _kind: Kind, _amount: u64, _now: Instant) -> Noted {
        Noted::default()
    }

    /// Every count that waits; all series end.
    pub fn flush(&mut self) -> Vec<(Kind, u64)> {
        Vec::new()
    }
}

/// One value that a write request put into the process image.
#[derive(Debug, Clone, Copy)]
pub enum Write {
    Bit(ResolvedBit, bool),
    Register(ResolvedReg, u16),
}

/// What one write request did: the input of the count and of the entry text.
pub struct WriteReport {
    /// `FC05`, `FC06`, `FC15` or `FC16`.
    pub function: &'static str,
    /// Modbus address and number of values, as the request gave them.
    pub address: u16,
    pub quantity: usize,
    pub written: Vec<Write>,
}

fn written_detail(_report: &WriteReport) -> String {
    String::new()
}

/// The `Tally` of the server in front of the audit trail.
pub struct WriteLog {
    audit: Arc<AuditTrail>,
    memory: Arc<PlcMemory>,
}

impl WriteLog {
    pub fn new(memory: Arc<PlcMemory>, audit: Arc<AuditTrail>) -> Arc<Self> {
        Arc::new(Self { audit, memory })
    }

    /// Runs `work`, which answers one write request, and records what it did.
    pub fn handle<T>(&self, work: impl FnOnce() -> (T, Option<WriteReport>)) -> T {
        work().0
    }

    /// Records every count that waits and ends all series.
    pub fn flush(&self) {}
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::plc::compiler::MemArea;

    fn secs(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    /// The event gets an entry of its own and no count is due.
    fn first() -> Noted {
        Noted {
            counts: Vec::new(),
            first: true,
        }
    }

    /// The event is only counted.
    fn counted() -> Noted {
        Noted::default()
    }

    fn written(tally: &mut Tally, now: Instant) -> Noted {
        tally.note(Kind::Written, 1, now)
    }

    #[test]
    fn first_is_reported_and_the_rest_are_counted() {
        let mut tally = Tally::new(REPORT_PERIOD);
        let start = Instant::now();

        assert_eq!(written(&mut tally, start), first());
        for second in 1..=3 {
            assert_eq!(written(&mut tally, secs(start, second)), counted());
        }
    }

    #[test]
    fn count_comes_once_a_minute_and_only_when_something_was_added() {
        let mut tally = Tally::new(REPORT_PERIOD);
        let start = Instant::now();
        for second in 0..=3 {
            written(&mut tally, secs(start, second));
        }

        assert_eq!(tally.tick(secs(start, 59)), []);
        assert_eq!(tally.tick(secs(start, 60)), [(Kind::Written, 3)]);
        assert_eq!(tally.tick(secs(start, 61)), []);

        written(&mut tally, secs(start, 70));
        written(&mut tally, secs(start, 80));
        assert_eq!(tally.tick(secs(start, 119)), []);
        assert_eq!(tally.tick(secs(start, 120)), [(Kind::Written, 2)]);

        // A write that finds the count due hands it over and is counted in the
        // next one.
        written(&mut tally, secs(start, 130));
        assert_eq!(
            written(&mut tally, secs(start, 185)),
            Noted {
                counts: vec![(Kind::Written, 1)],
                first: false,
            }
        );
        assert_eq!(tally.tick(secs(start, 245)), [(Kind::Written, 1)]);
    }

    #[test]
    fn a_quiet_minute_ends_the_series() {
        let mut tally = Tally::new(REPORT_PERIOD);
        let start = Instant::now();

        assert_eq!(written(&mut tally, start), first());
        assert_eq!(written(&mut tally, secs(start, 60)), first());

        assert_eq!(written(&mut tally, secs(start, 61)), counted());
        assert_eq!(tally.tick(secs(start, 120)), [(Kind::Written, 1)]);
        // The minute right after a count.
        assert_eq!(tally.tick(secs(start, 180)), []);
        assert_eq!(written(&mut tally, secs(start, 181)), first());
    }

    #[test]
    fn flush_gives_the_count_and_ends_the_series() {
        let mut tally = Tally::new(REPORT_PERIOD);
        let start = Instant::now();
        for second in 0..3 {
            written(&mut tally, secs(start, second));
        }

        assert_eq!(tally.flush(), [(Kind::Written, 2)]);
        assert_eq!(tally.flush(), []);
        assert_eq!(written(&mut tally, secs(start, 3)), first());
        assert_eq!(tally.flush(), []);
        assert_eq!(written(&mut tally, secs(start, 4)), first());
    }

    #[test]
    fn continuous_writer_gets_at_most_one_entry_per_minute() {
        const WRITES: u64 = 60_000;
        let mut tally = Tally::new(REPORT_PERIOD);
        let start = Instant::now();
        let mut firsts = 0;
        let mut counts = Vec::new();

        // Every 10 ms for 10 minutes, with the clock of the server each second.
        for i in 0..WRITES {
            let now = start + Duration::from_millis(10 * i);
            if i % 100 == 0 {
                counts.extend(tally.tick(now).into_iter().map(|(_, n)| (now, n)));
            }
            let noted = written(&mut tally, now);
            firsts += u64::from(noted.first);
            counts.extend(noted.counts.into_iter().map(|(_, n)| (now, n)));
        }
        let left: u64 = tally.flush().into_iter().map(|(_, n)| n).sum();

        assert_eq!(firsts, 1);
        assert_eq!(counts.len(), 9);
        for pair in counts.windows(2) {
            assert!(pair[1].0 - pair[0].0 >= REPORT_PERIOD);
        }
        let reported: u64 = counts.iter().map(|(_, n)| n).sum();
        assert_eq!(firsts + reported + left, WRITES);
    }

    fn register(area: MemArea, index: u16, value: u16) -> Write {
        let target = ResolvedReg::Direct {
            area,
            index,
            write_protected: false,
        };
        Write::Register(target, value)
    }

    /// The detail of an accepted request that wrote every value it carried.
    fn detail(function: &'static str, address: u16, written: Vec<Write>) -> String {
        written_detail(&WriteReport {
            function,
            address,
            quantity: written.len(),
            written,
        })
    }

    #[test]
    fn written_values_are_listed_with_plc_addresses() {
        let r = |index, value| register(MemArea::Holding, index, value);
        assert_eq!(
            detail("FC06", 104, vec![r(100, 888)]),
            "FC06 addr=104 R100=888"
        );
        let coil = ResolvedBit::Direct {
            area: MemArea::Coil,
            index: 2,
            write_protected: false,
        };
        assert_eq!(
            detail("FC05", 2, vec![Write::Bit(coil, true)]),
            "FC05 addr=2 Q2=true"
        );
        assert_eq!(
            detail("FC16", 104, vec![r(100, 1), r(101, 2), r(102, 3)]),
            "FC16 addr=104 qty=3 R100=1 R101=2 R102=3"
        );
        // Bit to register: the 16 bits behind one register.
        let packed = ResolvedReg::FromBits {
            area: MemArea::MemoryBit,
            start: 0,
            write_protected: false,
        };
        assert_eq!(
            detail("FC06", 100, vec![Write::Register(packed, 255)]),
            "FC06 addr=100 M0..M15=255"
        );
        // Register to bit: one bit of a register.
        let extracted = ResolvedBit::FromWord {
            area: MemArea::Holding,
            word_index: 10,
            bit: 3,
            write_protected: false,
        };
        assert_eq!(
            detail("FC05", 104, vec![Write::Bit(extracted, true)]),
            "FC05 addr=104 R10.3=true"
        );

        let first_eight = "R0=0 R1=1 R2=2 R3=3 R4=4 R5=5 R6=6 R7=7";
        assert_eq!(
            detail("FC16", 0, (0..8).map(|i| r(i, i)).collect()),
            format!("FC16 addr=0 qty=8 {first_eight}")
        );
        assert_eq!(
            detail("FC16", 0, (0..12).map(|i| r(i, i)).collect()),
            format!("FC16 addr=0 qty=12 {first_eight} +4 more")
        );
    }
}
