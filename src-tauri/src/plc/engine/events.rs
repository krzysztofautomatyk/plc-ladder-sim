//! What the engine tells the window, and through whom.

use super::*;

/// Event payload for frontend live debugging.
#[derive(Debug, Clone, Serialize)]
pub struct ScanTickEvent {
    pub scan_count: u64,
    pub last_scan_us: u64,
    pub cycle_ms: u32,
    pub run_state: PlcRunState,
    /// Element IDs that had TRUE power rail this scan
    pub active_elements: Vec<String>,
    /// Rung IDs that completed with TRUE power
    pub active_rungs: Vec<String>,
    pub fault_code: u16,
    pub fault_message: String,
}

/// Least time between two pictures of a running scan for the window. A little
/// under 50 ms, so that a cycle of 50 ms still sends every scan.
pub(super) const UI_PERIOD: Duration = Duration::from_millis(45);

/// Which scans the window hears about. The end of a run and a fault do not go
/// through it: they are always sent.
#[derive(Default)]
pub(super) struct UiPace {
    sent: Option<Instant>,
}

impl UiPace {
    /// Whether the scan that began at `now` is to be sent; if so, it counts as sent.
    pub(super) fn due(&mut self, now: Instant) -> bool {
        let due = self
            .sent
            .is_none_or(|sent| now.saturating_duration_since(sent) >= UI_PERIOD);
        if due {
            self.sent = Some(now);
        }
        due
    }
}

/// Receiver of engine events. The engine does not depend on Tauri through this
/// trait, and tests plug in a stub instead of a running application.
///
/// Implementations are called on the scan thread and must not call
/// `PlcEngine::is_running`: after STOP and after a fault it waits for that very
/// thread to exit.
pub trait ScanEvents: Send + Sync + 'static {
    /// Whether this receiver needs every scan, not only as many as a window can
    /// show (`UiPace`).
    fn every_scan(&self) -> bool {
        false
    }
    fn scan_tick(&self, tick: &ScanTickEvent);
    fn memory(&self, snapshot: &MemorySnapshot);
    fn fault(&self, tick: &ScanTickEvent);
}

impl<R: tauri::Runtime> ScanEvents for AppHandle<R> {
    fn scan_tick(&self, tick: &ScanTickEvent) {
        let _ = self.emit("plc://scan-tick", tick);
    }

    fn memory(&self, snapshot: &MemorySnapshot) {
        let _ = self.emit("plc://memory", snapshot);
    }

    fn fault(&self, tick: &ScanTickEvent) {
        let _ = self.emit("plc://fault", tick);
    }
}
