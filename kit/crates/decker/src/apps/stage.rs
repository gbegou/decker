//! The Rust side of decker Stage's window.
//!
//! It is thin on purpose, and the same as decker Write's: the window (the Svelte front
//! end in `kit/apps/stage/src`) sends *calls* and gets *replies*; sessions *push* pages and
//! selections to it. All three are defined in [`decker_host`], which also answers the
//! calls: this file only connects Tauri to it.
//!
//! ```text
//! the window ── invoke("call", …) ──▶ call() ──▶ Host::call ──▶ a session
//! the window ◀── event "push" ────── the function given to Host::new ◀── a session
//! ```
//!
//! The same calls can come from a browser instead, through `decker serve` (see
//! `decker-cli`): that is how the front end is developed and tested.

use decker_host::pipes::Relay;
use decker_host::{Call, Host, Push, Reply};
use tauri::{Emitter, Manager, State, WebviewWindow};

use crate::apps::{panels, present};
use crate::dropped;
use crate::handed;
use crate::pasted;
use crate::quitting;
use crate::shell;
use crate::unanswered;
use decker_mode::{App, Start};

/// The name of the event that carries a [`Push`] to the windows.
const PUSH: &str = "push";

/// The one command of the app: answers a call of the window.
///
/// `#[tauri::command(async)]` makes Tauri run it away from the thread that draws the
/// window, so that a slow call (opening a long presentation, writing a PDF) does not
/// freeze it. `State` is how a command gets what the app keeps (see `manage` below).
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
fn call(window: WebviewWindow, host: State<'_, Host>, call: Call) -> Reply {
    decker_host::diagnosis::for_window(window.label(), || host.call(call))
}

/// The presentation the app was started for: the first argument of the command line
/// that is not an option. This is what the system passes when a presentation is
/// opened from the file manager.
// As above: the state is handed over by value.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
fn start_document(asked: State<'_, Start>) -> Option<String> {
    asked.document(&[])
}

/// Starts the app and runs it until its last window closes.
pub fn run(asked: Start) {
    // First of all: from here on, what the app does and what goes wrong is in its log.
    shell::start(&asked);
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(move |app| {
            app.manage(asked);
            // The sessions tell the windows what to show through an event. A window
            // that is gone cannot be told: nothing to do about it.
            let handle = app.handle().clone();
            // decker Talk, when it presents for Stage, hears the pushes too (see present.rs).
            let relay = Relay::default();
            let relaying = relay.clone();
            let host = Host::new(move |push: Push| {
                let _ = handle.emit(PUSH, &push);
                relaying.send(&push);
            })
            .typesetting_first_elsewhere();
            app.manage(relay);
            // Assistants (`decker mcp`) work on what the window has open through this door. An
            // app that cannot open it works as before, without them.
            match decker_mcp::link::door::open(&host) {
                Ok(door) => {
                    host.set_neighbors(door.neighbors());
                    app.manage(door);
                }
                Err(error) => log::warn!("assistants cannot come in: {error}"),
            }
            // `manage` keeps the host for the life of the app; commands get it as
            // `State<Host>`.
            app.manage(host);
            // Last: the page calls the app as soon as it loads.
            shell::open_windows(app)?;
            Ok(())
        })
        // The window of the notations goes with that of the presentation.
        .on_window_event(|window, event| {
            shell::window_event(window, event);
            panels::window_event(window, event);
        })
        .invoke_handler(tauri::generate_handler![
            call,
            start_document,
            dropped::take_dropped,
            pasted::pasted_html,
            handed::take_handed,
            handed::open_another,
            quitting::quit,
            quitting::holds_unsaved,
            quitting::stay,
            unanswered::hears_close,
            present::present_with_talk,
            panels::open_panel,
            panels::close_panel,
            panels::close_panels_of,
            panels::close_self,
            panels::raise_self
        ]);
    shell::run(App::Stage, app);
}
