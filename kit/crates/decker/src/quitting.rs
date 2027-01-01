//! Quitting an app that holds unsaved work: each window that has some asks, one after the other.
//!
//! Closing a window asks by itself, since its page hears the request (`backend/closing.ts`). Quitting
//! goes past the windows, so it is turned into closing them:
//!
//! ```text
//! File ▸ Quit ── invoke("quit") ─┐
//! Cmd+Q ── the menu of the Mac ──┴▶ exit() ──▶ RunEvent::ExitRequested ──▶ asked_to_exit()
//!     no window has unsaved work ──▶ the app ends
//!     one has ──▶ the exit is held back, and that window is asked to close
//!         it closes ──▶ window_gone() ──▶ exit() again, for the next one
//!         the person stays ── invoke("stay") ──▶ nothing more is asked
//! ```
//!
//! On a Mac the usual Quit of the menu never gets here: it ends the program at once (`terminate:` of
//! AppKit; tao 0.38 has only `applicationWillTerminate:`, after which nothing can be held back). So the
//! menu has one of our own. **Quit** in the Dock, and the system shutting down, still end the app without a
//! question: what is not saved is kept as the app ends (`keep_work` in `shell.rs`), and offered at the next
//! opening.

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use decker_words::told;
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID};
use tauri::{AppHandle, Manager, State, WebviewWindow, Wry};

/// The name of the Quit of our own in the menu of a Mac.
const QUIT: &str = "quit";

/// What is known of the windows, to quit.
#[derive(Default)]
struct Known {
    /// The windows that have unsaved work, by their names.
    unsaved: BTreeSet<String>,
    /// The window that was asked to close because the person quits, until it answers.
    asking: Option<String>,
}

impl Known {
    /// The person quits: the window to ask next, and whether it was asked already. `None` when nothing
    /// holds the app back.
    fn next(&mut self) -> Option<(String, bool)> {
        if let Some(asking) = &self.asking {
            return Some((asking.clone(), true));
        }
        self.asking = self.unsaved.first().cloned();
        self.asking.clone().map(|window| (window, false))
    }

    /// A window is gone. Whether it was the one asked: the quitting goes on.
    fn gone(&mut self, window: &str) -> bool {
        self.unsaved.remove(window);
        let asked = self.asking.as_deref() == Some(window);
        if asked {
            self.asking = None;
        }
        asked
    }
}

/// What the app keeps, to quit.
#[derive(Default)]
pub struct Quitting(Mutex<Known>);

impl Quitting {
    /// What is known, even when a thread that failed held it.
    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the page of a window holds it open, to ask about unsaved work.
    pub fn holds(&self, window: &str) -> bool {
        self.known().unsaved.contains(window)
    }
}

/// The app is asked to end. Gives whether it is held back: a window is being asked first.
pub fn asked_to_exit(app: &AppHandle) -> bool {
    log::info!("asked to quit");
    let quitting = app.state::<Quitting>();
    loop {
        // Not under the lock: closing a window may call back here.
        let next = quitting.known().next();
        let Some((label, asked)) = next else { return false };
        let Some(window) = app.get_webview_window(&label) else {
            quitting.known().gone(&label);
            continue;
        };
        // The person must see the question. A window that cannot be brought to the front asks all the same.
        let _ = window.unminimize().and_then(|()| window.show()).and_then(|()| window.set_focus());
        if !asked {
            log::info!("quitting: window {label} has unsaved work");
            if let Err(error) = window.close() {
                log::warn!("window {label} could not be asked to close: {error}");
                quitting.known().asking = None;
            }
        }
        return true;
    }
}

/// A window is gone: when it was asked because the person quits, the others follow.
pub fn window_gone(app: &AppHandle, label: &str) {
    if app.state::<Quitting>().known().gone(label) {
        app.exit(0);
    }
}

/// The person quits the app.
// Tauri hands the handle over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

/// A window says whether it has unsaved work. It says so once it hears that it is asked to close.
// As above.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn holds_unsaved(window: WebviewWindow, quitting: State<'_, Quitting>, unsaved: bool) {
    let label = window.label().to_string();
    let mut known = quitting.known();
    if unsaved {
        known.unsaved.insert(label);
    } else {
        known.unsaved.remove(&label);
    }
}

/// The person chose to stay in a window that was asked to close: nothing is quit.
// As above.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn stay(app: AppHandle) {
    stays(&app);
}

/// A window that was asked to close stays: nothing more is asked.
pub fn stays(app: &AppHandle) {
    app.state::<Quitting>().known().asking = None;
}

/// Gives the app the menu of a Mac, with a Quit that asks. The other systems have no menu but the
/// page's.
pub fn with_menu(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    if !cfg!(target_os = "macos") {
        return builder;
    }
    builder.menu(asking_menu).on_menu_event(|app, chosen| {
        if chosen.id() == QUIT {
            app.exit(0);
        }
    })
}

/// A line of the menu that the system knows.
type Usual = PredefinedMenuItem<Wry>;

/// The name of a line of the menu, in the person's language.
#[allow(clippy::unnecessary_wraps)] // As the lines of the system take it.
fn named(text: &str) -> Option<String> {
    Some(told(text))
}

/// The menu with the name of the app.
fn menu_of_app(handle: &AppHandle) -> tauri::Result<Submenu<Wry>> {
    let (config, info) = (&handle.config().bundle, handle.package_info());
    let app = &info.name;
    let about = AboutMetadata {
        name: Some(app.clone()),
        version: Some(info.version.to_string()),
        copyright: config.copyright.clone(),
        authors: config.publisher.clone().map(|publisher| vec![publisher]),
        ..AboutMetadata::default()
    };
    let (line, line_before_hide, line_before_quit) =
        (Usual::separator(handle)?, Usual::separator(handle)?, Usual::separator(handle)?);
    Submenu::with_items(
        handle,
        app,
        true,
        &[
            &Usual::about(handle, named(&format!("About {app}")).as_deref(), Some(about))?,
            &line,
            &Usual::services(handle, named("Services").as_deref())?,
            &line_before_hide,
            &Usual::hide(handle, named(&format!("Hide {app}")).as_deref())?,
            &Usual::hide_others(handle, named("Hide Others").as_deref())?,
            &line_before_quit,
            &MenuItem::with_id(handle, QUIT, told(&format!("Quit {app}")), true, Some("Cmd+Q"))?,
        ],
    )
}

/// The usual menu of a Mac app, in the person's language, whose Quit is ours. The system does the
/// rest of what is in it: the names alone are given.
fn asking_menu(handle: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let of_app = menu_of_app(handle)?;
    let (line_in_edit, line_in_window) = (Usual::separator(handle)?, Usual::separator(handle)?);
    let edit = Submenu::with_items(
        handle,
        told("Edit"),
        true,
        &[
            &Usual::undo(handle, named("Undo").as_deref())?,
            &Usual::redo(handle, named("Redo").as_deref())?,
            &line_in_edit,
            &Usual::cut(handle, named("Cut").as_deref())?,
            &Usual::copy(handle, named("Copy").as_deref())?,
            &Usual::paste(handle, named("Paste").as_deref())?,
            &Usual::select_all(handle, named("Select All").as_deref())?,
        ],
    )?;
    let view = Submenu::with_items(
        handle,
        told("View"),
        true,
        &[&Usual::fullscreen(handle, named("Enter Full Screen").as_deref())?],
    )?;
    let close = || Usual::close_window(handle, named("Close Window").as_deref());
    let window = Submenu::with_id_and_items(
        handle,
        WINDOW_SUBMENU_ID,
        told("Window"),
        true,
        &[
            &Usual::minimize(handle, named("Minimize").as_deref())?,
            &Usual::maximize(handle, named("Zoom").as_deref())?,
            &line_in_window,
            &close()?,
        ],
    )?;
    let file = Submenu::with_items(handle, told("File"), true, &[&close()?])?;
    let help = Submenu::with_id(handle, HELP_SUBMENU_ID, told("Help"), true)?;
    Menu::with_items(handle, &[&of_app, &file, &edit, &view, &window, &help])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is known when these windows have unsaved work.
    fn known(windows: &[&str]) -> Known {
        Known { unsaved: windows.iter().map(ToString::to_string).collect(), asking: None }
    }

    #[test]
    fn nothing_unsaved_holds_nothing_back() {
        assert_eq!(known(&[]).next(), None);
    }

    #[test]
    fn the_windows_are_asked_one_after_the_other() {
        let mut known = known(&["chapter-1", "write"]);
        assert_eq!(known.next(), Some(("chapter-1".to_string(), false)));
        assert_eq!(known.next(), Some(("chapter-1".to_string(), true)), "asked once, however often one quits");
        assert!(known.gone("chapter-1"));
        assert_eq!(known.next(), Some(("write".to_string(), false)));
        assert!(known.gone("write"));
        assert_eq!(known.next(), None);
    }

    #[test]
    fn a_window_that_closes_by_itself_does_not_quit() {
        let mut known = known(&["write"]);
        assert!(!known.gone("write"));
        assert_eq!(known.next(), None);
    }
}
