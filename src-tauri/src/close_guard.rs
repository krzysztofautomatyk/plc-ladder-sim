//! Closing the window with unsaved edits: the UI reports whether it holds any,
//! and Rust decides whether a close request goes through or becomes a question.

use parking_lot::Mutex;
use std::time::{Duration, Instant};

/// Asks the UI to show the question. Our own name: a listener on Tauri's own
/// close event would make Tauri block every close by itself.
pub const CLOSE_REQUESTED_EVENT: &str = "app://close-requested";

/// How long after a close request the UI may stay silent before it counts as dead.
const UI_SILENCE_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDecision {
    Close,
    Ask,
}

/// The contract with the UI: it reports whether it holds unsaved edits when that
/// changes, and again on every close request, also while its question is open.
/// So a working UI gets `Ask` for every further request, however late. Only when
/// no report at all has arrived for 5 s after a request does the next one close,
/// so that a dead UI cannot keep the window open for ever.
#[derive(Default)]
pub struct CloseGuard {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    unsaved: bool,
    /// The first close request that no report has answered yet.
    unanswered_since: Option<Instant>,
}

impl CloseGuard {
    /// Takes a report. Any report proves that the UI is alive.
    pub fn set_unsaved(&self, unsaved: bool) {
        *self.state.lock() = State {
            unsaved,
            unanswered_since: None,
        };
    }

    pub fn has_unsaved(&self) -> bool {
        self.state.lock().unsaved
    }

    pub fn on_close_requested(&self, now: Instant) -> CloseDecision {
        let mut state = self.state.lock();
        if !state.unsaved {
            return CloseDecision::Close;
        }
        let since = *state.unanswered_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= UI_SILENCE_LIMIT {
            CloseDecision::Close
        } else {
            CloseDecision::Ask
        }
    }
}

/// The default Quit item of macOS sends `terminate:`, which ends the process
/// without a close request. Our own item closes the window instead, so the guard
/// is asked. On an error the menu stays as it was.
#[cfg(target_os = "macos")]
pub fn replace_quit_item(app: &tauri::App) -> Result<(), String> {
    use tauri::menu::MenuItem;
    use tracing::error;

    const QUIT_MENU_ID: &str = "quit-asking-first";
    let text_of = |e: tauri::Error| e.to_string();

    let menu = app.menu().ok_or("there is no menu")?;
    let menus = menu.items().map_err(text_of)?;
    let app_menu = menus
        .first()
        .and_then(|item| item.as_submenu())
        .ok_or("the first menu is not a submenu")?;
    let items = app_menu.items().map_err(text_of)?;
    let quit = items
        .last()
        .and_then(|item| item.as_predefined_menuitem())
        .ok_or("the last item of the app menu is not a predefined one")?;
    let text = quit.text().map_err(text_of)?;
    if !text.starts_with("Quit") {
        return Err(format!("the last item of the app menu is \"{text}\""));
    }

    let own =
        MenuItem::with_id(app, QUIT_MENU_ID, &text, true, Some("CmdOrCtrl+Q")).map_err(text_of)?;
    app_menu.append(&own).map_err(text_of)?;
    if let Err(e) = app_menu.remove(quit) {
        if let Err(undo) = app_menu.remove(&own) {
            error!(error = %undo, "second Quit item left in the menu");
        }
        return Err(text_of(e));
    }

    app.on_menu_event(|app, event| {
        if event.id() != QUIT_MENU_ID {
            return;
        }
        if let Err(e) = request_quit(app) {
            error!(error = %e, "Quit could not close the window");
        }
    });
    Ok(())
}

/// Quit as a close request, so that unsaved edits are asked about.
#[cfg(any(target_os = "macos", all(feature = "dev-mcp", debug_assertions)))]
pub fn request_quit(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::Manager;

    match app.get_webview_window("main") {
        Some(window) => window.close(),
        None => {
            app.exit(0);
            Ok(())
        }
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
        assert_eq!(
            guard.on_close_requested(later(start, 4)),
            CloseDecision::Ask
        );
        assert_eq!(
            guard.on_close_requested(later(start, 5)),
            CloseDecision::Close
        );
    }

    #[test]
    fn a_report_after_the_first_request_restarts_the_limit() {
        let guard = CloseGuard::default();
        let start = Instant::now();
        guard.set_unsaved(true);
        assert_eq!(guard.on_close_requested(start), CloseDecision::Ask);

        guard.set_unsaved(true);
        assert_eq!(
            guard.on_close_requested(later(start, 60)),
            CloseDecision::Ask
        );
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
