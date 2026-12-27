//! Audit trail of Modbus writes and refusals, without one entry per request.
//!
//! A client can write many times a second. The first write, and the first
//! refusal for each reason, is recorded at once and the following ones are only
//! counted. A count is recorded once per `REPORT_PERIOD`, and at once when the
//! server ends, when SCADA writes are switched and when the application closes.
//!
//! `Tally` is that rule, with the time as an argument. `WriteLog` puts it,
//! behind one lock, in front of the audit trail. The Modbus server thread takes
//! that lock for write requests and its clock, the controller for the write gate
//! and the exit; the scan never does.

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
    /// Refused: SCADA writes are switched off.
    WriteDisabled,
    /// Refused: a write-protected target in Strict mode.
    Protected,
    /// Refused: an address without a rule, or outside the PLC memory.
    Unmapped,
    /// Refused: a write function that the server does not support.
    Unsupported,
    /// Values left out of an acknowledged request (Silent drop mode).
    SilentDrop,
}

impl Kind {
    /// The name of the reason in an entry; an accepted write has none.
    fn reason(self) -> Option<&'static str> {
        match self {
            Self::Written => None,
            Self::WriteDisabled => Some("write_disabled"),
            Self::Protected => Some("protected"),
            Self::Unmapped => Some("unmapped"),
            Self::Unsupported => Some("unsupported"),
            Self::SilentDrop => Some("silent_drop"),
        }
    }
}

/// What `Tally::note` asks the caller to record.
#[derive(Debug, PartialEq, Eq)]
pub struct Noted<K = Kind> {
    /// Counts that became due, to be recorded before anything else.
    pub counts: Vec<(K, u64)>,
    /// The event started a series, so it gets an entry of its own.
    pub first: bool,
}

// Not derived: that would ask for a default `K` as well.
impl<K> Default for Noted<K> {
    fn default() -> Self {
        Self {
            counts: Vec::new(),
            first: false,
        }
    }
}

/// The events of one kind since its first one.
struct Series<K> {
    kind: K,
    /// When the next count is due.
    due: Instant,
    /// Events since the last entry of this series.
    waiting: u64,
}

/// The series of all kinds. It reads no clock and knows no audit trail. `K` is
/// what tells the series apart; its values must be few, as each keeps a series.
pub struct Tally<K = Kind> {
    period: Duration,
    series: Vec<Series<K>>,
}

impl<K: Copy + PartialEq> Tally<K> {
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
    pub fn tick(&mut self, now: Instant) -> Vec<(K, u64)> {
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
    pub fn note(&mut self, kind: K, amount: u64, now: Instant) -> Noted<K> {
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
    pub fn flush(&mut self) -> Vec<(K, u64)> {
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

/// A place in the process image that a write request addresses.
#[derive(Debug, Clone, Copy)]
pub enum Target {
    Bit(ResolvedBit),
    Register(ResolvedReg),
}

/// How a write request ended.
pub enum Outcome {
    /// Acknowledged: what was written and what Silent drop left out.
    Done {
        written: Vec<Write>,
        dropped: Vec<Target>,
    },
    /// Refused as a whole, for the reason of this kind.
    Refused(Kind),
}

/// What one write request did: the input of the count and of the entry text.
pub struct WriteReport {
    /// `FC05`, `FC06`, `FC15`, `FC16`, `FC21`, `FC22` or `FC23`.
    pub function: &'static str,
    /// Modbus address and number of values to write, as the request gave them.
    /// FC21 has neither.
    pub span: Option<(u16, usize)>,
    pub outcome: Outcome,
}

impl WriteReport {
    /// What the request adds to the count: requests, or for Silent drop the
    /// values that were left out.
    fn events(&self) -> Vec<(Kind, u64)> {
        match &self.outcome {
            Outcome::Done { written, dropped } => {
                let mut events = Vec::new();
                if !written.is_empty() {
                    events.push((Kind::Written, 1));
                }
                if !dropped.is_empty() {
                    let values = u64::try_from(dropped.len()).unwrap_or(u64::MAX);
                    events.push((Kind::SilentDrop, values));
                }
                events
            }
            Outcome::Refused(kind) => vec![(*kind, 1)],
        }
    }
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

fn dropped_address(target: &Target) -> String {
    match *target {
        Target::Bit(target) => bit_address(target),
        Target::Register(target) => register_address(target),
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

/// Function, Modbus address and number of values of a request.
fn request_text(report: &WriteReport) -> String {
    match report.span {
        Some((address, quantity)) => {
            format!("{} addr={address} qty={quantity}", report.function)
        }
        None => report.function.to_string(),
    }
}

/// Detail of the entry for an accepted request. The quantity is named when the
/// request carried several values, and `written` when not all were written.
fn written_detail(report: &WriteReport) -> String {
    let (Some((address, quantity)), Outcome::Done { written, .. }) = (report.span, &report.outcome)
    else {
        return request_text(report);
    };
    let mut detail = format!("{} addr={address}", report.function);
    if quantity > 1 {
        detail.push_str(&format!(" qty={quantity}"));
    }
    if written.len() < quantity {
        detail.push_str(&format!(" written={}", written.len()));
    }
    format!("{detail} {}", limited_list(written, written_value))
}

/// Action and detail of the entry that starts the series of `kind`.
fn first_entry(report: &WriteReport, kind: Kind) -> (&'static str, String) {
    let Some(reason) = kind.reason() else {
        return ("MODBUS_WRITE", written_detail(report));
    };
    let mut detail = format!("reason={reason} {}", request_text(report));
    if let (Kind::SilentDrop, Outcome::Done { dropped, .. }) = (kind, &report.outcome) {
        detail.push_str(&format!(
            " values={} {}",
            dropped.len(),
            limited_list(dropped, dropped_address)
        ));
    }
    ("MODBUS_WRITE_REFUSED", detail)
}

/// Action and detail of the entry for a count.
fn count_entry(kind: Kind, amount: u64) -> (&'static str, String) {
    let Some(reason) = kind.reason() else {
        return ("MODBUS_WRITE_COUNT", format!("requests={amount}"));
    };
    let unit = match kind {
        Kind::SilentDrop => "values",
        _ => "requests",
    };
    (
        "MODBUS_WRITE_REFUSED_COUNT",
        format!("reason={reason} {unit}={amount}"),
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

    /// A log with a period short enough for a test to wait for.
    #[cfg(test)]
    pub fn with_period(
        memory: Arc<PlcMemory>,
        audit: Arc<AuditTrail>,
        period: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            tally: Mutex::new(Tally::new(period)),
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

    /// Records the counts that are due.
    pub fn tick(&self) {
        let mut tally = self.tally.lock();
        let counts = tally.tick(Instant::now());
        self.record_counts(counts);
    }

    /// Records every count that waits and ends all series.
    pub fn flush(&self) {
        self.end_series(|| (), || ());
    }

    /// `change`, the counts that waited, then `record`, with no request in
    /// flight: the counts stand before the entry of what ended their series.
    pub fn end_series(&self, change: impl FnOnce(), record: impl FnOnce()) {
        let mut tally = self.tally.lock();
        change();
        let counts = tally.flush();
        self.record_counts(counts);
        record();
    }

    fn count(&self, tally: &mut Tally, report: &WriteReport, now: Instant) {
        for (kind, amount) in report.events() {
            let noted = tally.note(kind, amount, now);
            self.record_counts(noted.counts);
            if noted.first {
                self.record(first_entry(report, kind));
            }
        }
    }

    fn record_counts(&self, counts: Vec<(Kind, u64)>) {
        for (kind, amount) in counts {
            self.record(count_entry(kind, amount));
        }
    }

    fn record(&self, (action, detail): (&str, String)) {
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

    /// An acknowledged request.
    fn done(
        function: &'static str,
        address: u16,
        quantity: usize,
        written: Vec<Write>,
        dropped: Vec<Target>,
    ) -> WriteReport {
        WriteReport {
            function,
            span: Some((address, quantity)),
            outcome: Outcome::Done { written, dropped },
        }
    }

    /// The detail of an accepted request that wrote every value it carried.
    fn detail(function: &'static str, address: u16, written: Vec<Write>) -> String {
        written_detail(&done(function, address, written.len(), written, Vec::new()))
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
        // Silent drop left one value out.
        let partly = done("FC16", 104, 3, vec![r(100, 1), r(102, 3)], Vec::new());
        assert_eq!(
            written_detail(&partly),
            "FC16 addr=104 qty=3 written=2 R100=1 R102=3"
        );
    }

    const KINDS: [Kind; 6] = [
        Kind::Written,
        Kind::WriteDisabled,
        Kind::Protected,
        Kind::Unmapped,
        Kind::Unsupported,
        Kind::SilentDrop,
    ];

    #[test]
    fn each_refusal_reason_has_its_own_series() {
        let mut tally = Tally::new(REPORT_PERIOD);
        let start = Instant::now();
        let mut firsts = Vec::new();
        let mut counts = Vec::new();

        // The six kinds in turn, one event each 10 ms for 10 minutes.
        for i in 0..60_000u64 {
            let now = start + Duration::from_millis(10 * i);
            if i % 100 == 0 {
                counts.extend(tally.tick(now).into_iter().map(|c| (now, c)));
            }
            let kind = KINDS[(i % 6) as usize];
            let noted = tally.note(kind, 1, now);
            if noted.first {
                firsts.push(kind);
            }
            counts.extend(noted.counts.into_iter().map(|c| (now, c)));
        }
        let left = tally.flush();

        assert_eq!(firsts, KINDS);
        for kind in KINDS {
            let of_kind: Vec<_> = counts.iter().filter(|(_, c)| c.0 == kind).collect();
            assert!((1..=10).contains(&of_kind.len()), "{kind:?}");
            for pair in of_kind.windows(2) {
                assert!(pair[1].0 - pair[0].0 >= REPORT_PERIOD, "{kind:?}");
            }
            let reported: u64 = of_kind.iter().map(|(_, c)| c.1).sum();
            let waiting: u64 = left.iter().filter(|c| c.0 == kind).map(|c| c.1).sum();
            assert_eq!(1 + reported + waiting, 10_000, "{kind:?}");
        }

        // A quiet minute ends only the series that had nothing to count.
        let mut tally = Tally::new(REPORT_PERIOD);
        tally.note(Kind::WriteDisabled, 1, start);
        tally.note(Kind::Protected, 1, start);
        tally.note(Kind::Protected, 1, secs(start, 1));
        assert_eq!(tally.tick(secs(start, 60)), [(Kind::Protected, 1)]);
        assert_eq!(tally.note(Kind::WriteDisabled, 1, secs(start, 61)), first());
        assert_eq!(tally.note(Kind::Protected, 1, secs(start, 61)), counted());
    }

    fn refused(function: &'static str, span: Option<(u16, usize)>, kind: Kind) -> WriteReport {
        WriteReport {
            function,
            span,
            outcome: Outcome::Refused(kind),
        }
    }

    #[test]
    fn refusals_name_the_reason_and_the_request() {
        let entry = |function, span, kind| first_entry(&refused(function, span, kind), kind);
        let refusal = |detail: &str| ("MODBUS_WRITE_REFUSED", detail.to_string());

        assert_eq!(
            entry("FC06", Some((0, 1)), Kind::WriteDisabled),
            refusal("reason=write_disabled FC06 addr=0 qty=1")
        );
        assert_eq!(
            entry("FC05", Some((2, 1)), Kind::Protected),
            refusal("reason=protected FC05 addr=2 qty=1")
        );
        assert_eq!(
            entry("FC16", Some((104, 7)), Kind::Unmapped),
            refusal("reason=unmapped FC16 addr=104 qty=7")
        );
        assert_eq!(
            entry("FC22", Some((4, 1)), Kind::Unsupported),
            refusal("reason=unsupported FC22 addr=4 qty=1")
        );
        assert_eq!(
            entry("FC23", Some((14, 3)), Kind::Unsupported),
            refusal("reason=unsupported FC23 addr=14 qty=3")
        );
        assert_eq!(
            entry("FC21", None, Kind::Unsupported),
            refusal("reason=unsupported FC21")
        );

        let left_out = |index| {
            Target::Register(ResolvedReg::Direct {
                area: MemArea::Holding,
                index,
                write_protected: true,
            })
        };
        let dropped = done("FC16", 104, 4, Vec::new(), vec![left_out(103)]);
        assert_eq!(
            first_entry(&dropped, Kind::SilentDrop),
            refusal("reason=silent_drop FC16 addr=104 qty=4 values=1 R103")
        );
        let many = done("FC16", 0, 12, Vec::new(), (0..12).map(left_out).collect());
        assert_eq!(
            first_entry(&many, Kind::SilentDrop),
            refusal(
                "reason=silent_drop FC16 addr=0 qty=12 values=12 \
                 R0 R1 R2 R3 R4 R5 R6 R7 +4 more"
            )
        );

        assert_eq!(
            count_entry(Kind::Written, 118),
            ("MODBUS_WRITE_COUNT", "requests=118".to_string())
        );
        let count = |detail: &str| ("MODBUS_WRITE_REFUSED_COUNT", detail.to_string());
        assert_eq!(
            count_entry(Kind::WriteDisabled, 240),
            count("reason=write_disabled requests=240")
        );
        assert_eq!(
            count_entry(Kind::SilentDrop, 3),
            count("reason=silent_drop values=3")
        );
    }
}
