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
use super::symbols::address_text;
use crate::audit::AuditTrail;
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The shortest time between two counts of one series.
pub const REPORT_PERIOD: Duration = Duration::from_secs(60);

/// Values listed in one entry; the others are only numbered.
const LISTED_VALUES: usize = 8;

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

/// The events of one kind since its first one.
struct Series {
    kind: Kind,
    /// When the next count is due.
    due: Instant,
    /// Events since the last entry of this series.
    waiting: u64,
}

/// The series of all kinds. It reads no clock and knows no audit trail.
pub struct Tally {
    period: Duration,
    series: Vec<Series>,
}

impl Tally {
    pub fn new(period: Duration) -> Self {
        Self {
            period,
            series: Vec::new(),
        }
    }

    fn next_due(&self, now: Instant) -> Instant {
        now.checked_add(self.period).unwrap_or(now)
    }

    /// Counts that are due at `now`. A series that is due and counted nothing
    /// ends, so its next event is a first one again.
    pub fn tick(&mut self, now: Instant) -> Vec<(Kind, u64)> {
        let next = self.next_due(now);
        let mut counts = Vec::new();
        self.series.retain_mut(|series| {
            if now < series.due {
                return true;
            }
            if series.waiting == 0 {
                return false;
            }
            counts.push((series.kind, std::mem::take(&mut series.waiting)));
            series.due = next;
            true
        });
        counts
    }

    /// Takes `amount` events of `kind`.
    pub fn note(&mut self, kind: Kind, amount: u64, now: Instant) -> Noted {
        let counts = self.tick(now);
        let due = self.next_due(now);
        let first = match self.series.iter_mut().find(|s| s.kind == kind) {
            Some(series) => {
                series.waiting = series.waiting.saturating_add(amount);
                false
            }
            None => {
                self.series.push(Series {
                    kind,
                    due,
                    waiting: 0,
                });
                true
            }
        };
        Noted { counts, first }
    }

    /// Every count that waits; all series end.
    pub fn flush(&mut self) -> Vec<(Kind, u64)> {
        self.series
            .drain(..)
            .filter(|s| s.waiting > 0)
            .map(|s| (s.kind, s.waiting))
            .collect()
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

fn bit_address(target: ResolvedBit) -> String {
    match target {
        ResolvedBit::Direct { area, index, .. } => address_text(area, index),
        ResolvedBit::FromWord {
            area,
            word_index,
            bit,
            ..
        } => format!("{}.{bit}", address_text(area, word_index)),
    }
}

fn register_address(target: ResolvedReg) -> String {
    match target {
        ResolvedReg::Direct { area, index, .. } => address_text(area, index),
        ResolvedReg::FromBits { area, start, .. } => format!(
            "{}..{}",
            address_text(area, start),
            address_text(area, start.saturating_add(15))
        ),
    }
}

fn written_value(write: &Write) -> String {
    match *write {
        Write::Bit(target, value) => format!("{}={value}", bit_address(target)),
        Write::Register(target, value) => format!("{}={value}", register_address(target)),
    }
}

/// The first `LISTED_VALUES` items and then how many were left out.
fn limited_list<T>(items: &[T], text: impl Fn(&T) -> String) -> String {
    let mut parts: Vec<String> = items.iter().take(LISTED_VALUES).map(text).collect();
    let left_out = items.len().saturating_sub(LISTED_VALUES);
    if left_out > 0 {
        parts.push(format!("+{left_out} more"));
    }
    parts.join(" ")
}

/// Detail of the entry for an accepted request.
fn written_detail(report: &WriteReport) -> String {
    let quantity = match report.quantity {
        1 => String::new(),
        n => format!(" qty={n}"),
    };
    format!(
        "{} addr={}{quantity} {}",
        report.function,
        report.address,
        limited_list(&report.written, written_value)
    )
}

/// The `Tally` of the server in front of the audit trail.
///
/// One lock covers the work of a request, its count and its entries, so that a
/// count never gets ahead of the first entry of its series. No lock of the
/// process image is held while an entry is recorded, and nothing that holds the
/// lock of the audit trail takes this one.
pub struct WriteLog {
    tally: Mutex<Tally>,
    audit: Arc<AuditTrail>,
    memory: Arc<PlcMemory>,
}

impl WriteLog {
    pub fn new(memory: Arc<PlcMemory>, audit: Arc<AuditTrail>) -> Arc<Self> {
        Arc::new(Self {
            tally: Mutex::new(Tally::new(REPORT_PERIOD)),
            audit,
            memory,
        })
    }

    /// Runs `work`, which answers one write request, and records what it did.
    pub fn handle<T>(&self, work: impl FnOnce() -> (T, Option<WriteReport>)) -> T {
        let mut tally = self.tally.lock();
        let (answer, report) = work();
        if let Some(report) = report {
            self.count(&mut tally, &report, Instant::now());
        }
        answer
    }

    /// Records every count that waits and ends all series.
    pub fn flush(&self) {
        let mut tally = self.tally.lock();
        let counts = tally.flush();
        self.record_counts(counts);
    }

    fn count(&self, tally: &mut Tally, report: &WriteReport, now: Instant) {
        if report.written.is_empty() {
            return;
        }
        let noted = tally.note(Kind::Written, 1, now);
        self.record_counts(noted.counts);
        if noted.first {
            self.record("MODBUS_WRITE", written_detail(report));
        }
    }

    fn record_counts(&self, counts: Vec<(Kind, u64)>) {
        for (kind, amount) in counts {
            match kind {
                Kind::Written => {
                    self.record("MODBUS_WRITE_COUNT", format!("requests={amount}"));
                }
            }
        }
    }

    fn record(&self, action: &str, detail: String) {
        let program_hash = self.memory.program_hash();
        self.audit.record("modbus", action, detail, program_hash);
    }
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
