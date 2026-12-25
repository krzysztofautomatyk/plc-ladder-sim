//! Closing the window with unsaved edits: the UI reports whether it holds any,
//! and Rust decides whether a close request goes through or becomes a question.

use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDecision {
    Close,
    Ask,
}

#[derive(Default)]
pub struct CloseGuard;

impl CloseGuard {
    pub fn set_unsaved(&self, _unsaved: bool) {}

    pub fn on_close_requested(&self, _now: Instant) -> CloseDecision {
        CloseDecision::Close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn later(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn closes_without_a_report_and_after_a_clean_one() {
        let guard = CloseGuard::default();
        let start = Instant::now();
        assert_eq!(guard.on_close_requested(start), CloseDecision::Close);

        guard.set_unsaved(true);
        guard.set_unsaved(false);
        assert_eq!(guard.on_close_requested(start), CloseDecision::Close);
    }

    #[test]
    fn asks_while_unsaved_also_for_a_request_right_after_the_first() {
        let guard = CloseGuard::default();
        let start = Instant::now();
        guard.set_unsaved(true);

        assert_eq!(guard.on_close_requested(start), CloseDecision::Ask);
        assert_eq!(
            guard.on_close_requested(start + Duration::from_millis(30)),
            CloseDecision::Ask
        );
    }

    #[test]
    fn closes_a_window_that_has_not_reported_for_five_seconds() {
        let guard = CloseGuard::default();
        let start = Instant::now();
        guard.set_unsaved(true);

        assert_eq!(guard.on_close_requested(start), CloseDecision::Ask);
        assert_eq!(guard.on_close_requested(later(start, 4)), CloseDecision::Ask);
        assert_eq!(guard.on_close_requested(later(start, 5)), CloseDecision::Close);
    }

    #[test]
    fn a_report_after_the_first_request_restarts_the_limit() {
        let guard = CloseGuard::default();
        let start = Instant::now();
        guard.set_unsaved(true);
        assert_eq!(guard.on_close_requested(start), CloseDecision::Ask);

        guard.set_unsaved(true);
        assert_eq!(guard.on_close_requested(later(start, 60)), CloseDecision::Ask);
    }

    #[test]
    fn a_working_window_with_an_open_question_is_never_closed() {
        let guard = CloseGuard::default();
        let start = Instant::now();
        guard.set_unsaved(true);

        // The UI answers every request with a report, also while it is asking.
        for seconds in [0, 6, 12] {
            assert_eq!(
                guard.on_close_requested(later(start, seconds)),
                CloseDecision::Ask
            );
            guard.set_unsaved(true);
        }
    }
}
