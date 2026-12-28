//! Audit trail of MCP calls, by the rule of `write_log`: the first call of a
//! series has an entry, the following ones are counted. The trail is read whole
//! at every start, so a client must not be able to grow it with each request.

use super::config::Principal;
use crate::audit::AuditTrail;
use crate::plc::memory::PlcMemory;
use crate::plc::write_log::{Tally, REPORT_PERIOD};
use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// One series: who, what and how it ended. All three come from closed sets, so
/// the number of series has a limit that no client can move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Series {
    /// Index of the principal; none before a request has one.
    principal: Option<usize>,
    /// A tool or, for a refusal at the door, `http`.
    target: &'static str,
    outcome: &'static str,
}

/// Calls kept for the window.
const RECENT: usize = 50;

/// One call or refusal, for the window. Like the audit trail, it holds nothing
/// that a client sent.
#[derive(Debug, Clone, Serialize)]
pub struct Activity {
    at: DateTime<Utc>,
    /// None for a request without a valid token.
    client: Option<String>,
    target: &'static str,
    outcome: &'static str,
}

#[derive(Default)]
struct Seen {
    recent: VecDeque<Activity>,
    calls: u64,
    refusals: u64,
}

pub struct CallLog {
    seen: Mutex<Seen>,
    /// None once the application closes; then nothing waits to be counted.
    tally: Mutex<Option<Tally<Series>>>,
    principals: Vec<Arc<Principal>>,
    audit: Arc<AuditTrail>,
    memory: Arc<PlcMemory>,
}

pub const OK: &str = "ok";
/// The `target` of a refusal that happened before any tool was chosen.
pub const HTTP: &str = "http";

impl CallLog {
    pub fn new(
        principals: Vec<Arc<Principal>>,
        audit: Arc<AuditTrail>,
        memory: Arc<PlcMemory>,
    ) -> Self {
        Self::with_period(principals, audit, memory, REPORT_PERIOD)
    }

    pub fn with_period(
        principals: Vec<Arc<Principal>>,
        audit: Arc<AuditTrail>,
        memory: Arc<PlcMemory>,
        period: Duration,
    ) -> Self {
        Self {
            seen: Mutex::default(),
            tally: Mutex::new(Some(Tally::new(period))),
            principals,
            audit,
            memory,
        }
    }

    /// `detail` is added to the first entry of a series.
    pub fn note(
        &self,
        principal: Option<&Principal>,
        target: &'static str,
        outcome: &'static str,
        detail: &str,
    ) {
        self.see(principal, target, outcome);
        let series = Series {
            principal: principal.map(|p| p.index),
            target,
            outcome,
        };
        let mut tally = self.tally.lock();
        let first = match tally.as_mut() {
            Some(tally) => {
                let noted = tally.note(series, 1, Instant::now());
                self.record_counts(noted.counts);
                noted.first
            }
            None => true,
        };
        if first {
            let action = if outcome == OK {
                "MCP_CALL"
            } else {
                "MCP_REFUSED"
            };
            self.record(series, action, detail);
        }
    }

    /// A change in the simulation, which is never only counted.
    pub fn changed(&self, principal: &Principal, action: &str, detail: &str) {
        let actor = format!("mcp:{}", principal.id);
        self.audit
            .record(actor, action, detail, self.memory.program_hash());
    }

    pub fn audit(&self) -> &AuditTrail {
        &self.audit
    }

    fn see(&self, principal: Option<&Principal>, target: &'static str, outcome: &'static str) {
        let mut seen = self.seen.lock();
        let count = match outcome {
            OK => &mut seen.calls,
            _ => &mut seen.refusals,
        };
        *count = count.saturating_add(1);
        seen.recent.truncate(RECENT - 1);
        seen.recent.push_front(Activity {
            at: Utc::now(),
            client: principal.map(|p| p.id.clone()),
            target,
            outcome,
        });
    }

    /// The latest calls, newest first, and how many calls and refusals there were.
    pub fn activity(&self) -> (Vec<Activity>, u64, u64) {
        let seen = self.seen.lock();
        (
            seen.recent.iter().cloned().collect(),
            seen.calls,
            seen.refusals,
        )
    }

    /// Records the counts that are due.
    pub fn tick(&self) {
        let mut tally = self.tally.lock();
        if let Some(tally) = tally.as_mut() {
            let counts = tally.tick(Instant::now());
            self.record_counts(counts);
        }
    }

    /// Records every count that waits. From now on requests are refused, and a
    /// call that was already on its way has an entry of its own.
    pub fn close(&self) {
        let mut tally = self.tally.lock();
        if let Some(mut tally) = tally.take() {
            let counts = tally.flush();
            self.record_counts(counts);
        }
    }

    pub fn is_closed(&self) -> bool {
        self.tally.lock().is_none()
    }

    fn record_counts(&self, counts: Vec<(Series, u64)>) {
        for (series, amount) in counts {
            let action = if series.outcome == OK {
                "MCP_CALL_COUNT"
            } else {
                "MCP_REFUSED_COUNT"
            };
            self.record(series, action, &format!("calls={amount}"));
        }
    }

    fn record(&self, series: Series, action: &str, detail: &str) {
        let actor = match series
            .principal
            .and_then(|index| self.principals.get(index))
        {
            Some(principal) => format!("mcp:{}", principal.id),
            None => "mcp".to_string(),
        };
        let mut text = format!("target={} outcome={}", series.target, series.outcome);
        if !detail.is_empty() {
            text.push(' ');
            text.push_str(detail);
        }
        self.audit
            .record(actor, action, text, self.memory.program_hash());
    }
}
