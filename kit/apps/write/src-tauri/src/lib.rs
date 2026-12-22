//! The Rust side of decker Write's window.
//!
//! It is thin on purpose. The window (the Svelte front end in `../src`) sends
//! *calls* and gets *replies*; sessions *push* pages and carets to it. All three are
//! defined in [`decker_host`], which also answers the calls: this file only connects
//! Tauri to it.
//!
//! ```text
//! the window ── invoke("call", …) ──▶ call() ──▶ Host::call ──▶ a session
//! the window ◀── event "push" ────── the function given to Host::new ◀── a session
//! ```
//!
//! The same calls can come from a browser instead, through `decker serve` (see
//! `decker-cli`): that is how the front end is developed and tested.

use decker_host::{Call, Host, Push, Reply};
use tauri::{Emitter, Manager, State};

// The windows of the managers (notations, bibliography).
mod panels;

/// The name of the event that carries a [`Push`] to the windows.
const PUSH: &str = "push";

/// The one command of the app: answers a call of the window.
///
/// `#[tauri::command(async)]` makes Tauri run it away from the thread that draws the
/// window, so that a slow call (opening a long document, writing a PDF) does not
/// freeze it. `State` is how a command gets what the app keeps (see `manage` below).
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
fn call(host: State<'_, Host>, call: Call) -> Reply {
    host.call(call)
}

/// The document the app was started for: the first argument of the command line that
/// is not an option. This is what the system passes when a document is opened from
/// the file manager.
#[tauri::command]
fn start_document() -> Option<String> {
    // `skip(1)`: the first argument is the program itself.
    std::env::args().skip(1).find(|argument| !argument.starts_with('-'))
}

/// The app's settings (`tauri.conf.json`), with what a smoke test on Windows needs in its
/// window (see [`decker_host::webview`]); unchanged when a person starts the app.
fn context() -> tauri::Context {
    let mut context = tauri::generate_context!();
    if let Some(driven) = decker_host::webview::driven() {
        for window in &mut context.config_mut().app.windows {
            window.additional_browser_args = Some(driven.arguments.clone());
            window.data_directory.clone_from(&driven.data_folder);
        }
    }
    context
}

/// Makes the app's window as `tauri.conf.json` describes it (`create` is off there), with a
/// title that follows the page's: the name of the document and whether it is saved show in the
/// title bar, the taskbar and the window switcher. Tauri does not pass the page's title on.
fn open_window(app: &tauri::App) -> tauri::Result<()> {
    for described in &app.config().app.windows {
        tauri::WebviewWindowBuilder::from_config(app, described)?
            .on_document_title_changed(|window, title| {
                // A window that is gone needs no title.
                let _ = window.set_title(&title);
            })
            .build()?;
    }
    Ok(())
}

/// Starts the app and runs it until its last window closes.
///
/// # Panics
///
/// When the window cannot be created at all (no display, no web view installed):
/// there is nothing to show the reason in, so the program stops with it.
// The macros of Tauri write code that this lint would refuse.
#[allow(clippy::missing_panics_doc, clippy::expect_used)]
pub fn run() {
    // What goes wrong is written to the log file of the config folder, a panic included:
    // an app started from the Start menu has no terminal to say it in.
    decker_host::report::set_program("decker-write");
    decker_host::report::log_panics();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            // The sessions tell the windows what to show through an event. A window
            // that is gone cannot be told: nothing to do about it.
            let handle = app.handle().clone();
            let host = Host::new(move |push: Push| {
                let _ = handle.emit(PUSH, &push);
            });
            // Macros import the `decker` Python package the app ships, so the person installs
            // nothing: it is the `python` folder of the app's resources.
            if let Ok(resources) = app.path().resource_dir() {
                host.set_python_package(resources.join("python"));
            }
            // `manage` keeps the host for the life of the app; commands get it as
            // `State<Host>`.
            app.manage(host);
            // Last: the page calls the app as soon as it loads.
            open_window(app)?;
            Ok(())
        })
        // The managers' windows go when the main window does.
        .on_window_event(panels::window_event)
        .invoke_handler(tauri::generate_handler![
            call,
            start_document,
            panels::open_panel,
            panels::close_panel,
            panels::close_panels_of,
            panels::close_self,
            panels::raise_self
        ])
        .run(context())
        .expect("decker Write could not start");
}
