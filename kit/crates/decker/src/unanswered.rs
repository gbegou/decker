//! A window whose page does not answer when it is asked to close.
//!
//! While there is unsaved work the page decides whether its window closes (`backend/closing.ts`). A page whose web view
//! died, or that is stuck, decides nothing: its close button would do nothing at all. So the page says that it hears the
//! request, and when it does not say so in time, the system's own box offers to close:
//!
//! ```text
//! the close button ──▶ asked() ── heard() in time ──▶ the page asks its question, as usual
//!                         └────── nothing ──▶ a box of the system: Close window ──▶ the window goes, its work is kept
//!                                                                  Wait ──▶ it stays
//! ```
//!
//! What is not saved is kept as at any end of a window without an answer, and offered at the next opening.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use decker_words::told;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::quitting::{self, Quitting};

/// How long the page has to say that it hears. It says so at once, before it asks anything; only a page that works
/// without a pause takes longer.
const PATIENCE: Duration = Duration::from_secs(3);

/// A window that was asked to close.
#[derive(Debug, PartialEq, Eq)]
enum Stage {
    /// Its page has not said that it hears; with the number of the request.
    Silent(u64),
    /// The box of the system is shown.
    Offered,
}

/// The requests to close that wait.
#[derive(Default)]
struct Requests {
    /// The windows asked, by their names.
    waiting: HashMap<String, Stage>,
    /// The number of the last request.
    last: u64,
}

impl Requests {
    /// A window is asked to close. Gives the number of the request, or `None` when one waits already: a person who
    /// clicks again and again does not start the wait again.
    fn asked(&mut self, window: &str) -> Option<u64> {
        if self.waiting.contains_key(window) {
            return None;
        }
        self.last += 1;
        self.waiting.insert(window.to_string(), Stage::Silent(self.last));
        Some(self.last)
    }

    /// The page says that it hears.
    fn heard(&mut self, window: &str) {
        if matches!(self.waiting.get(window), Some(Stage::Silent(_))) {
            self.waiting.remove(window);
        }
    }

    /// The time of a request is over. Whether the page said nothing: the box is to be shown.
    fn is_silent(&mut self, window: &str, request: u64) -> bool {
        let silent = self.waiting.get(window) == Some(&Stage::Silent(request));
        if silent {
            self.waiting.insert(window.to_string(), Stage::Offered);
        }
        silent
    }

    /// The box was answered, or the window is gone.
    fn over(&mut self, window: &str) {
        self.waiting.remove(window);
    }
}

/// What the app keeps of the windows asked to close.
#[derive(Default)]
pub struct Unanswered(Mutex<Requests>);

impl Unanswered {
    /// The requests, even when a thread that failed held them.
    fn requests(&self) -> MutexGuard<'_, Requests> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A window is asked to close. When its page holds it open, the page has to say that it hears.
pub fn asked(app: &AppHandle, label: &str) {
    if !app.state::<Quitting>().holds(label) {
        return;
    }
    let Some(request) = app.state::<Unanswered>().requests().asked(label) else { return };
    let (app, label) = (app.clone(), label.to_string());
    std::thread::spawn(move || {
        std::thread::sleep(PATIENCE);
        if app.state::<Unanswered>().requests().is_silent(&label, request) {
            log::warn!("window {label}: its page does not answer");
            offer(&app, label);
        }
    });
}

/// Offers to close a window whose page does not answer, in a box of the system.
fn offer(app: &AppHandle, label: String) {
    let Some(window) = app.get_webview_window(&label) else { return gone(app, &label) };
    let said = told(
        "This window is not responding. Close it? decker keeps your unsaved changes and offers to recover them the next time you open the file.",
    );
    let handle = app.clone();
    app.dialog()
        .message(said)
        .title(&app.package_info().name)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(told("Close window"), told("Wait")))
        .parent(&window)
        .show(move |close| {
            gone(&handle, &label);
            if !close {
                quitting::stays(&handle);
            } else if let Err(error) = window.destroy() {
                log::warn!("window {label} could not be closed: {error}");
            }
        });
}

/// A window is gone, or its box was answered: nothing is waited for.
pub fn gone(app: &AppHandle, label: &str) {
    app.state::<Unanswered>().requests().over(label);
}

/// The page says that it hears the request to close its window.
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn hears_close(window: WebviewWindow, unanswered: State<'_, Unanswered>) {
    unanswered.requests().heard(window.label());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_hears_is_left_to_ask() {
        let mut requests = Requests::default();
        let first = requests.asked("write").expect("a request");
        requests.heard("write");
        assert!(!requests.is_silent("write", first));
        // The next request is another one: the time of the first says nothing of it.
        let second = requests.asked("write").expect("another request");
        assert!(!requests.is_silent("write", first));
        assert!(requests.is_silent("write", second));
    }

    #[test]
    fn a_page_that_is_silent_is_told_of_once_however_often_one_clicks() {
        let mut requests = Requests::default();
        let first = requests.asked("write").expect("a request");
        assert_eq!(requests.asked("write"), None);
        assert!(requests.is_silent("write", first));
        assert_eq!(requests.asked("write"), None, "the box is shown");
        // Too late: the box stays until it is answered.
        requests.heard("write");
        assert_eq!(requests.asked("write"), None);
        requests.over("write");
        assert!(requests.asked("write").is_some());
    }
}
