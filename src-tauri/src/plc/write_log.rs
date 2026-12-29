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
    /// Refused: no values, or more than the protocol allows in one request.
    Quantity,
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
            Self::Quantity => Some("quantity"),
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
mod tests;
