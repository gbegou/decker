//! The Rust side of decker Library: the bibliography, the notations and the pictures of a person, each
//! file in a window of its own.
//!
//! One program has all these windows, and it runs once: started a second time (from the menu,
//! with `decker bibliography`, by a button in decker Write), it hands over what was asked to the
//! one that runs, and ends ([`neighbors::take_turn`]). A file that is shown already comes to the
//! front instead of being opened twice.
//!
//! ```text
//! a window ── invoke("call", …) ──▶ call() ──▶ Host::call ──▶ a library
//! every window ◀── event "push" ── the function given to Host::new ◀── a library
//! another program ── the door of decker-mcp ──▶ Host::on_show ──▶ show(): a window
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use decker_host::{Call, Host, Push, Reply, Shown};
use decker_mcp::link::{door, neighbors};
use decker_session::LibraryKind;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WebviewWindowBuilder};

use crate::identity;
use crate::shell;
use decker_mode::{App, Start};

/// The name of the event that carries a [`Push`] to the windows.
const PUSH: &str = "push";

/// The name of the event that tells a window which document asked for it: "Cite" goes there.
const ASKED: &str = "asked";

/// What every window's name starts with.
const PREFIX: &str = "library-";

/// The size of a window, in logical pixels: room for the filters, the list and an entry.
const SIZE: (f64, f64) = (1180.0, 760.0);

/// What each window shows, by the name Tauri knows it by. `None` for a window on its start
/// screen, where nothing is chosen yet.
#[derive(Default)]
struct Windows {
    /// The windows.
    shown: Mutex<HashMap<String, Option<Shown>>>,
    /// The number of the last window made.
    last: AtomicU32,
}

impl Windows {
    /// The windows, even when a thread that failed held them.
    fn all(&self) -> MutexGuard<'_, HashMap<String, Option<Shown>>> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The window that shows a library already.
    fn holding(&self, wanted: &Shown) -> Option<String> {
        let same = |one: &Shown| one.kind == wanted.kind && one.path == wanted.path;
        self.all().iter().find(|(_, shown)| shown.as_ref().is_some_and(same)).map(|(label, _)| label.clone())
    }
}

/// The full path of a file, the same however it is written.
fn full(path: &Path) -> PathBuf {
    decker_session::full_path(path)
}

/// Answers a call of a window (see `write.rs`).
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
fn call(window: WebviewWindow, host: State<'_, Host>, call: Call) -> Reply {
    decker_host::diagnosis::for_window(window.label(), || host.call(call))
}

/// What the window that asks is to show, `None` for the start screen.
// As above.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
fn asked(window: WebviewWindow, windows: State<'_, Windows>) -> Option<Shown> {
    windows.all().get(window.label()).cloned().flatten()
}

/// Notes which file a window shows, chosen on its start screen: the next one who asks for that
/// file gets this window.
// As above.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
fn showing(window: WebviewWindow, windows: State<'_, Windows>, kind: LibraryKind, path: String) {
    if let Err(error) = window.set_icon(icon_of(kind)) {
        log::warn!("the icon of the window did not change: {error}");
    }
    let shown = Shown { kind, path: Some(full(Path::new(&path))), from: None };
    windows.all().insert(window.label().to_string(), Some(shown));
}

/// Shows a library: its window comes to the front, or one is made.
fn show(app: &AppHandle, shown: Option<Shown>) {
    let windows = app.state::<Windows>();
    let shown = shown.map(|asked| {
        // Nothing named: the person's own library, when they have chosen one.
        let own = || app.state::<Host>().library_settings().library(asked.kind);
        Shown { path: asked.path.clone().or_else(own).map(|path| full(&path)), ..asked }
    });
    if let Some(label) = shown.as_ref().and_then(|shown| windows.holding(shown)) {
        if let Some(window) = app.get_webview_window(&label) {
            let from = shown.and_then(|shown| shown.from);
            // A window whose page is not there yet asks for this, and does not hear the event.
            if let Some(shown) = windows.all().get_mut(&label).and_then(Option::as_mut) {
                shown.from.clone_from(&from);
            }
            let _ = window.emit_to(&label, ASKED, from);
            if let Err(error) = window.unminimize().and_then(|()| window.show()).and_then(|()| window.set_focus()) {
                log::warn!("window {label} did not come to the front: {error}");
            }
            return;
        }
    }
    let label = format!("{PREFIX}{}", windows.last.fetch_add(1, Ordering::Relaxed) + 1);
    let kind = shown.as_ref().map(|shown| shown.kind);
    windows.all().insert(label.clone(), shown);
    if let Err(error) = make(app, &label, kind) {
        log::error!("no window could be made: {error}");
        windows.all().remove(&label);
    }
}

/// Closes the windows still on the start screen, once a file is shown: macOS starts the program
/// first and names the file after.
fn leave_start(app: &AppHandle) {
    let windows = app.state::<Windows>();
    let blank: Vec<String> =
        windows.all().iter().filter(|(_, shown)| shown.is_none()).map(|(label, _)| label.clone()).collect();
    for window in blank.iter().filter_map(|label| app.get_webview_window(label)) {
        if let Err(error) = window.close() {
            log::warn!("the start screen did not close: {error}");
        }
    }
}

/// The icon of the windows of a kind of library: it tells them apart in the task bar.
fn icon_of(kind: LibraryKind) -> tauri::image::Image<'static> {
    match kind {
        LibraryKind::Bibliography => tauri::include_image!("icons/library/bibliography.png"),
        LibraryKind::Notations => tauri::include_image!("icons/library/notations.png"),
        // It has none of its own yet: that of the app.
        LibraryKind::Pictures => tauri::include_image!("icons/library/icon.png"),
    }
}

/// Makes a window, whose title follows its page's.
fn make(app: &AppHandle, label: &str, kind: Option<LibraryKind>) -> tauri::Result<()> {
    let mut builder = WebviewWindowBuilder::new(app, label, identity::page(App::Library, ""))
        .title("decker Library")
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(480.0, 360.0);
    if let Some(kind) = kind {
        builder = builder.icon(icon_of(kind))?;
    }
    shell::titled(shell::made_alike(builder)).build()?;
    log::info!("window {label} made");
    Ok(())
}

/// Makes what the program keeps while it runs, then the first window.
fn set_up(app: &AppHandle, turn: Option<neighbors::Turn>, first: Option<Shown>) {
    let pushing = app.clone();
    let host = Host::new(move |push: Push| {
        let _ = pushing.emit(PUSH, &push);
    })
    .typesetting_first_elsewhere();
    let showing = app.clone();
    host.on_show(move |shown| {
        // The errand came on a thread of the door, where no window can be made on every system.
        let (app, shown) = (showing.clone(), shown.clone());
        if let Err(error) = showing.run_on_main_thread(move || show(&app, Some(shown))) {
            log::error!("the window asked for was not made: {error}");
        }
    });
    app.manage(Windows::default());
    app.manage(host.clone());
    match door::open(&host) {
        Ok(door) => {
            host.set_neighbors(door.neighbors());
            app.manage(door);
        }
        Err(error) => log::warn!("the other apps cannot be reached: {error}"),
    }
    if let Some(turn) = turn {
        app.manage(turn);
    }
    show(app, first);
    shell::windows_made(app);
}

/// Starts the program and runs it until its last window closes; or hands over to the one that
/// runs already.
pub fn run(start: Start) {
    // First of all: from here on, what the app does and what goes wrong is in its log.
    shell::start(&start);
    let first = neighbors::shown_by(start.arguments.iter().cloned());
    let turn = match neighbors::take_turn(first.as_ref()) {
        Ok(None) => {
            log::info!("decker Library runs already: it shows the window");
            decker_host::diagnosis::end();
            return;
        }
        Ok(turn) => turn,
        // A second program is better than no window.
        Err(error) => {
            log::warn!("could not tell whether decker Library runs already: {error}");
            None
        }
    };
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(move |app| {
            set_up(app.handle(), turn, first);
            Ok(())
        })
        .on_window_event(|window, event| {
            shell::window_event(window, event);
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<Windows>().all().remove(window.label());
            }
        })
        .invoke_handler(tauri::generate_handler![call, asked, showing]);
    shell::run_opening(App::Library, app, |app, file| {
        show(app, neighbors::shown_by([file.into_os_string()]));
        leave_start(app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_has_one_window_whichever_document_asks_for_it() {
        let windows = Windows::default();
        let shown = |path: &str, from: Option<&str>| Shown {
            kind: LibraryKind::Pictures,
            path: Some(path.into()),
            from: from.map(PathBuf::from),
        };
        // Chosen on the start screen, so that no document had asked.
        windows.all().insert("library-1".into(), Some(shown("/p/pictures.toml", None)));
        windows.all().insert("library-2".into(), None);
        let held = |path: &str, from: &str| windows.holding(&shown(path, Some(from)));
        assert_eq!(held("/p/pictures.toml", "/paper").as_deref(), Some("library-1"));
        assert_eq!(held("/p/pictures.toml", "/talk").as_deref(), Some("library-1"));
        assert_eq!(held("/other/pictures.toml", "/paper"), None);
    }
}
