//! The Rust side of decker Talk's windows.
//!
//! It is thin on purpose, and the same as decker Stage's, with one thing more: Talk has
//! two windows, the presenter's (`main`) and the audience's (`audience`), which it opens
//! on the second screen when there is one.
//!
//! ```text
//! a window ── invoke("call", …) ──▶ call() ──▶ Host::call ──▶ a session
//! every window ◀── event "push" ── the function given to Host::new ◀── a session
//! ```
//!
//! Both windows share the one [`Host`] of the app, and a push goes to every window. So
//! the audience's window follows the presenter's session as it is: when the presenter
//! moves on, its window sends [`Call::SlidesShowMoment`], the host pushes the moment, and
//! the audience's window shows it (see `kit/apps/talk/src/Audience.svelte`).

use std::path::Path;

use decker_host::{Call, Host, Push, Reply};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Position, State, WebviewUrl, WebviewWindow};

// `serde_json` is not called here: it is named in Cargo.toml only to turn on its
// feature `float_roundtrip` for Tauri (see there). `use … as _` tells the compiler the
// dependency is wanted.
use serde_json as _;

/// The name of the event that carries a [`Push`] to the windows.
const PUSH: &str = "push";

/// The label of the audience's window: Tauri knows windows by their labels.
const AUDIENCE: &str = "audience";

/// The file every presentation's folder holds.
const PRESENTATION: &str = "presentation.toml";

/// The one command that reaches the sessions: answers a call of a window.
///
/// `#[tauri::command(async)]` makes Tauri run it away from the thread that draws the
/// windows, so that a slow call does not freeze them. `State` is how a command gets
/// what the app keeps (see `manage` below).
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
fn call(host: State<'_, Host>, call: Call) -> Reply {
    host.call(call)
}

/// The presentation the app was started for: the first argument of the command line
/// that is not an option.
#[tauri::command]
fn start_document() -> Option<String> {
    // `skip(1)`: the first argument is the program itself.
    std::env::args().skip(1).find(|argument| !argument.starts_with('-'))
}

/// Opens the audience's window on the page at `address` (the app's page, with the
/// session to follow in its query), full screen on the second screen when there is
/// one; on the only screen, as an ordinary window, for rehearsing. A window opened
/// before is closed first. `folder` is the presentation's: its files (the videos)
/// become readable by the windows.
///
/// `async` because a window made from a command that is not would wait for the thread
/// that draws the windows, which waits for the command (on Windows).
#[tauri::command(async)]
fn open_audience(app: AppHandle, address: String, folder: String) -> Result<(), String> {
    allow_presentation(&app, Path::new(&folder))?;
    if let Some(old) = app.get_webview_window(AUDIENCE) {
        old.destroy().map_err(|error| error.to_string())?;
    }
    let window = tauri::WebviewWindowBuilder::new(&app, AUDIENCE, WebviewUrl::App(address.into()))
        .title("decker Talk")
        .inner_size(960.0, 540.0)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?;
    if let Some(place) = second_screen(&window) {
        window.set_position(Position::Physical(place)).map_err(|error| error.to_string())?;
        window.set_fullscreen(true).map_err(|error| error.to_string())?;
    }
    window.show().map_err(|error| error.to_string())
}

/// Lets the windows read the files of a presentation's folder through the asset
/// protocol (`asset://`), which is how the audience's window plays its videos.
///
/// The app starts with no file allowed (`"scope": []` in tauri.conf.json), and each
/// presentation shown adds its own folder, so a page cannot read the rest of the disk.
/// Only a folder that holds a presentation is taken.
fn allow_presentation(app: &AppHandle, folder: &Path) -> Result<(), String> {
    if !folder.join(PRESENTATION).is_file() {
        return Err(format!("{} holds no presentation", folder.display()));
    }
    app.asset_protocol_scope().allow_directory(folder, true).map_err(|error| error.to_string())
}

/// Closes the audience's window, if it is open: the talk is over.
#[tauri::command]
fn close_audience(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window(AUDIENCE) {
        Some(window) => window.destroy().map_err(|error| error.to_string()),
        None => Ok(()),
    }
}

/// The top left corner of a screen that is not the main one, if there is such a screen.
fn second_screen(window: &WebviewWindow) -> Option<PhysicalPosition<i32>> {
    let main = window.primary_monitor().ok().flatten();
    let screens = window.available_monitors().ok()?;
    // Screens are told apart by their place: two screens cannot be at the same one.
    let main_place = main.map(|screen| *screen.position());
    screens.iter().map(|screen| *screen.position()).find(|place| Some(*place) != main_place)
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
    decker_host::report::set_program("decker-talk");
    decker_host::report::log_panics();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // The sessions tell the windows what to show through an event, which every
            // window hears. A window that is gone cannot be told: nothing to do about it.
            let handle = app.handle().clone();
            // Talk only looks at presentations: a `.dks` file is opened as a private copy, so
            // that it can be presented while it is open in decker Stage.
            let host = Host::new(move |push: Push| {
                let _ = handle.emit(PUSH, &push);
            })
            .for_viewing();
            // `manage` keeps the host for the life of the app; commands get it as
            // `State<Host>`.
            app.manage(host);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, start_document, open_audience, close_audience])
        .run(tauri::generate_context!())
        .expect("decker Talk could not start");
}
