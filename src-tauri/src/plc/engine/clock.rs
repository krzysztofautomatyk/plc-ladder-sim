//! When the next scan is due and how much time has passed.

use super::*;

/// When the scans of one run are due, and how much time the timers count.
pub(super) struct ScanClock {
    /// When the current scan was due. The next one is due a cycle later, no
    /// matter how late this one started, so that delays do not add up.
    due: Instant,
    /// Up to when the timers have counted; `None` before the first scan.
    counted_to: Option<Instant>,
}
impl ScanClock {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            due: now,
            counted_to: None,
        }
    }

    /// Time in ms that the scan starting `now` adds to the timers: the time
    /// since the previous scan, and one cycle in the first scan. Fractions of a
    /// millisecond are left for the next scan.
    pub(super) fn begin_scan(&mut self, now: Instant, cycle_ms: u32) -> u32 {
        let Some(counted_to) = self.counted_to else {
            self.counted_to = Some(now);
            return cycle_ms;
        };
        let passed = now.saturating_duration_since(counted_to);
        if passed > MAX_TIMER_STEP {
            warn!(
                passed_ms = passed.as_millis(),
                counted_ms = MAX_TIMER_STEP.as_millis(),
                "scan is very late, timers do not count all of the delay"
            );
            self.counted_to = Some(now);
            return MAX_TIMER_STEP.as_millis() as u32;
        }
        let ms = passed.as_millis() as u32;
        self.counted_to = Some(counted_to + Duration::from_millis(u64::from(ms)));
        ms
    }

    /// How long to sleep before the next scan. `None` if it is already due: it
    /// starts at once and the following ones are counted from it, so missed
    /// scans are not made up for.
    pub(super) fn until_next(&mut self, now: Instant, period: Duration) -> Option<Duration> {
        self.due += period;
        if now < self.due {
            Some(self.due - now)
        } else {
            self.due = now;
            None
        }
    }
}
