//! The windows of decker Write that show a document, or a chapter of one.
//!
//! The app starts with one window, and any other document gets a program of its own
//! (`handed.rs`). The chapters of a document are different: they are written side by side, and
//! those of a `.dkw` file share its working folder, whose lock is one program's. So a chapter opened
//! from the outline gets a window of this program, on the same [`Host`].
//!
//! ```text
//! the page ── invoke("open_window", path) ──▶ its window comes to the front, or one is made
//!          ── invoke("show_window", path) ──▶ the same, but says so when there is none
//! ```
//!
//! What each window has open is seen in the calls that pass ([`Windows::heard`]). When a window
//! goes, its sessions are closed, which writes down their unsaved work, and so are the windows of
//! their managers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use decker_host::{place_of, Call, Host, Reply, SessionId};
use tauri::{AppHandle, Manager, State, WebviewWindowBuilder, Window, WindowEvent};

use crate::apps::panels;
use crate::identity;
use crate::shell;
use decker_mode::App;

/// What the name of the window of a chapter starts with.
const PREFIX: &str = "chapter-";

/// What one window shows.
#[derive(Default)]
struct Shown {
    /// The chapter it was made for, until its page has opened it: a person who asks twice in a
    /// row gets one window.
    wanted: Option<PathBuf>,
    /// The sessions it opened, each with its document.
    open: HashMap<SessionId, PathBuf>,
}

/// What the windows have open.
#[derive(Default)]
pub struct Windows {
    /// What each window shows, by the name Tauri knows it by.
    shown: Mutex<HashMap<String, Shown>>,
    /// The number of the last window made.
    last: AtomicU32,
}

impl Windows {
    /// What the windows have open, even when a thread that failed held it.
    fn all(&self) -> MutexGuard<'_, HashMap<String, Shown>> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The window that shows a document.
    fn holding(&self, place: &Path) -> Option<String> {
        let shows = |one: &Shown| one.wanted.iter().chain(one.open.values()).any(|one| one == place);
        self.all().iter().find(|(_, shown)| shows(shown)).map(|(label, _)| label.clone())
    }

    /// Notes what a call of a window, answered so, changes of what it has open.
    pub fn heard(&self, label: &str, asked: Asked, reply: &Reply) {
        let mut all = self.all();
        let shown = all.entry(label.to_string()).or_default();
        match (asked, reply) {
            (Asked::Open(path), reply) => {
                shown.wanted = None;
                if let Reply::Opened { session, .. } = reply {
                    shown.open.insert(*session, place_of(&path));
                }
            }
            (Asked::GoOn(session, path), Reply::Path(_)) => {
                shown.open.insert(session, place_of(&path));
            }
            // It has no file, and closes with the window.
            (_, Reply::Compared(compared)) => {
                shown.open.extend(compared.session.map(|session| (session, PathBuf::new())));
            }
            (Asked::Close(session), Reply::Done) => {
                shown.open.remove(&session);
            }
            _ => {}
        }
    }
}

/// What a call asks, for one that changes what a window has open.
pub enum Asked {
    /// To open a path.
    Open(PathBuf),
    /// To go on with a copy at a path.
    GoOn(SessionId, PathBuf),
    /// To close a session.
    Close(SessionId),
    /// Anything else.
    Other,
}

impl Asked {
    /// What a call asks.
    pub fn of(call: &Call) -> Asked {
        match call {
            Call::Open { path, .. } => Asked::Open(path.into()),
            Call::SaveAs { session, path, go_on: true } => Asked::GoOn(*session, path.into()),
            Call::Close { session } => Asked::Close(*session),
            _ => Asked::Other,
        }
    }
}

/// Brings the window that shows a document to the front. Says whether there is one.
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
pub fn show_window(app: AppHandle, windows: State<'_, Windows>, path: String) -> Result<bool, String> {
    let found = windows.holding(&place_of(Path::new(&path)));
    let Some(window) = found.and_then(|label| app.get_webview_window(&label)) else { return Ok(false) };
    let shown = window.unminimize().and_then(|()| window.show()).and_then(|()| window.set_focus());
    shown.map(|()| true).map_err(|error| error.to_string())
}

/// Shows a chapter in a window of its own: the one that has it, or a new one.
///
/// `async` for the reason said at [`panels::open_panel`].
// As above.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
pub fn open_window(app: AppHandle, windows: State<'_, Windows>, path: String) -> Result<(), String> {
    if show_window(app.clone(), windows.clone(), path.clone())? {
        return Ok(());
    }
    let label = format!("{PREFIX}{}", windows.last.fetch_add(1, Ordering::Relaxed) + 1);
    // As the first window of the app is.
    let mut described = app.config().app.windows.first().cloned().ok_or("no window is described")?;
    described.label.clone_from(&label);
    described.url = identity::page(App::Write, &format!("alone=1&open={}", in_address(&path)));
    let builder = WebviewWindowBuilder::from_config(&app, &described).map_err(|error| error.to_string())?;
    // Before it is there: its page may ask at once.
    windows.all().insert(label.clone(), Shown { wanted: Some(place_of(Path::new(&path))), ..Shown::default() });
    if let Err(error) = shell::titled(builder).build() {
        windows.all().remove(&label);
        return Err(error.to_string());
    }
    log::info!("window {label} made");
    Ok(())
}

/// A text as the value of a query: every byte but letters, digits and a few signs as `%C3`.
fn in_address(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~/".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// What the app does when a window goes: its sessions are closed, and with them the windows of
/// their managers, which have nothing left to show. Given to `on_window_event`.
pub fn window_event(window: &Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Destroyed) {
        return;
    }
    let open = window.state::<Windows>().all().remove(window.label()).unwrap_or_default().open;
    for session in open.keys() {
        // A window that cannot be closed (it is gone already) is nothing to report.
        let _ = panels::close_panels_of(window.app_handle().clone(), session.0);
    }
    let host = window.state::<Host>().inner().clone();
    // Away from the thread that draws the windows: a session finishes what it does first.
    std::thread::spawn(move || {
        for session in open.into_keys() {
            host.call(Call::Close { session });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_goes_whole_in_an_address() {
        assert_eq!(in_address("/home/Ana/Thèse 1&2.dkw"), "/home/Ana/Th%C3%A8se%201%262.dkw");
        assert_eq!(in_address(r"C:\a#b"), "C%3A%5Ca%23b");
    }

    #[test]
    fn the_window_of_a_document_is_found_until_it_closes_it() {
        let place = tempfile::tempdir().unwrap();
        std::fs::write(place.path().join("document.md"), "Deep.\n").unwrap();
        let windows = Windows::default();
        let opened = Reply::Opened {
            session: SessionId(3),
            recovery: false,
            source_only: false,
            kind: decker_host::OpenedKind::Document,
            folder: String::new(),
            chapter: None,
        };
        windows.heard("write", Asked::Open(place.path().into()), &opened);
        // The folder and its text are one document.
        assert_eq!(windows.holding(&place_of(&place.path().join("document.md"))).as_deref(), Some("write"));
        windows.heard("write", Asked::Close(SessionId(3)), &Reply::Done);
        assert_eq!(windows.holding(&place_of(place.path())), None);
    }
}
