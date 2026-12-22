//! The Rust side of decker Talk's windows.
//!
//! It is thin on purpose, and much like decker Stage's, with more: Talk has two windows, the
//! presenter's (`main`) and the audience's (`audience`), which it places on the screens the
//! person chose (`screens`, `open_audience`, `place_presenter`).
//!
//! ```text
//! a window ── invoke("call", …) ──▶ call() ──▶ Host::call ──▶ a session
//! every window ◀── event "push" ── the function given to Host::new ◀── a session
//! ```
//!
//! Both windows share the one [`Host`] of the app, and a push goes to every window. So the
//! audience's window follows the presenter's session as it is: when the presenter moves on,
//! its window sends `TalkShow`, the host pushes it, and the audience's window shows it (see
//! `kit/apps/talk/src/Audience.svelte`).
//!
//! **Presenting for decker Stage.** Started by Stage as `decker-talk --follow 3 --from 12`,
//! Talk has no host of its own: its calls go to Stage's host through its standard input and
//! output ([`Remote`], `decker-host/src/pipes.rs`), so it presents the session Stage holds,
//! unsaved changes included. When the talk ends, or Stage goes, the app ends.

use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

use decker_host::pipes::Remote;
use decker_host::{Call, Host, Push};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, Position, State, WebviewUrl, WebviewWindow};

/// The name of the event that carries a [`Push`] to the windows.
const PUSH: &str = "push";

/// The label of the audience's window: Tauri knows windows by their labels.
const AUDIENCE: &str = "audience";

/// The label of the presenter's window.
const MAIN: &str = "main";

/// The file every presentation's folder holds.
const PRESENTATION: &str = "presentation.toml";

/// Where the calls of the windows go: the app's own host, or decker Stage's through a pipe.
enum Sessions {
    /// The app's own host: Talk opened what it presents.
    Own(Host),
    /// decker Stage's host, through the pipe Stage started Talk with.
    Stage(Arc<Remote>),
}

/// The session and slide Stage asked Talk to present (`--follow 3 --from 12`).
#[derive(Clone, Copy, Serialize)]
struct Following {
    /// Stage's session of the presentation.
    session: u32,
    /// The slide to start from; `None` for the first.
    slide: Option<u64>,
}

/// A screen, as the windows choose between them (`ui/src/talk/screens.ts`).
#[derive(Serialize)]
struct ScreenInfo {
    /// The system's name for it.
    name: String,
    /// Its left edge, in pixels of the desktop.
    x: i32,
    /// Its top edge.
    y: i32,
    /// Its width, in pixels.
    width: u32,
    /// Its height, in pixels.
    height: u32,
    /// Whether it is the system's main screen.
    primary: bool,
}

/// The one command that reaches the sessions: answers a call of a window. The call and the
/// reply travel as JSON, read here only to give them to the app's own host: through the pipe
/// to Stage they go as they are.
///
/// `#[tauri::command(async)]` makes Tauri run it away from the thread that draws the
/// windows, so that a slow call does not freeze them. `State` is how a command gets
/// what the app keeps (see `manage` below).
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
fn call(sessions: State<'_, Sessions>, call: Value) -> Value {
    match &*sessions {
        Sessions::Stage(remote) => remote.call(call),
        Sessions::Own(host) => {
            let reply = match serde_json::from_value::<Call>(call) {
                Ok(call) => host.call(call),
                Err(error) => decker_host::Reply::Failed(format!("not a call: {error}")),
            };
            serde_json::to_value(reply).unwrap_or(Value::Null)
        }
    }
}

/// The presentation or PDF the app was started for: the first argument of the command line
/// that is not an option (nor the value of one).
#[tauri::command]
fn start_document() -> Option<String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        if argument == "--follow" || argument == "--from" {
            rest.next();
        } else if !argument.starts_with('-') {
            return Some(argument.clone());
        }
    }
    None
}

/// What Stage asked Talk to present, when Stage started it (`--follow`, `--from`).
fn following() -> Option<Following> {
    let arguments: Vec<String> = std::env::args().collect();
    let value =
        |name: &str| arguments.iter().position(|argument| argument == name).and_then(|at| arguments.get(at + 1));
    let session = value("--follow")?.parse().ok()?;
    let slide = value("--from").and_then(|slide| slide.parse().ok());
    Some(Following { session, slide })
}

/// What Stage asked Talk to present; `None` when Talk was started on its own.
#[tauri::command]
fn start_following() -> Option<Following> {
    following()
}

/// The screens of the computer, for the person to choose where each window goes.
#[tauri::command]
fn screens(app: AppHandle) -> Vec<ScreenInfo> {
    let Some(window) = app.get_webview_window(MAIN) else { return Vec::new() };
    let main = window.primary_monitor().ok().flatten().map(|screen| *screen.position());
    let screens = window.available_monitors().unwrap_or_default();
    screens.iter().enumerate().map(|(rank, screen)| info(rank, screen, main)).collect()
}

/// How a screen is described to the windows. A screen with no name is named by its rank.
fn info(rank: usize, screen: &Monitor, main: Option<PhysicalPosition<i32>>) -> ScreenInfo {
    let (place, size) = (*screen.position(), *screen.size());
    ScreenInfo {
        name: screen.name().cloned().unwrap_or_else(|| format!("screen {}", rank + 1)),
        x: place.x,
        y: place.y,
        width: size.width,
        height: size.height,
        primary: Some(place) == main,
    }
}

/// Opens the audience's window on the page at `address` (the app's page, with the session to
/// follow in its query), full screen on the screen whose top left corner is (`x`, `y`) when
/// one is given; otherwise as an ordinary window. A window opened before is closed first.
/// `folder` is the presentation's: its files (the videos) become readable by the windows.
///
/// `async` because a window made from a command that is not would wait for the thread
/// that draws the windows, which waits for the command (on Windows).
#[tauri::command(async)]
fn open_audience(
    app: AppHandle,
    address: String,
    folder: String,
    x: Option<i32>,
    y: Option<i32>,
) -> Result<(), String> {
    allow_presentation(&app, Path::new(&folder))?;
    if let Some(old) = app.get_webview_window(AUDIENCE) {
        old.destroy().map_err(|error| error.to_string())?;
    }
    let mut builder = tauri::WebviewWindowBuilder::new(&app, AUDIENCE, WebviewUrl::App(address.into()))
        .title("decker Talk")
        .inner_size(960.0, 540.0)
        .visible(false);
    // A window of a driven app must be made as the first one was (see `context`).
    if let Some(driven) = decker_host::webview::driven() {
        builder = builder.additional_browser_args(&driven.arguments);
        if let Some(folder) = driven.data_folder {
            builder = builder.data_directory(folder);
        }
    }
    let window = builder.build().map_err(|error| error.to_string())?;
    if let (Some(x), Some(y)) = (x, y) {
        full_screen_at(&window, PhysicalPosition::new(x, y))?;
    }
    window.show().map_err(|error| error.to_string())
}

/// Moves a window to the screen whose top left corner is given, and makes it fill that screen.
fn full_screen_at(window: &WebviewWindow, place: PhysicalPosition<i32>) -> Result<(), String> {
    window.set_fullscreen(false).map_err(|error| error.to_string())?;
    window.set_position(Position::Physical(place)).map_err(|error| error.to_string())?;
    window.set_fullscreen(true).map_err(|error| error.to_string())
}

/// Puts the presenter's window on the screen whose top left corner is given, filling it (the
/// screen the person chose for it, or the only one in the one-screen mode); with `full` false,
/// back to an ordinary window there.
#[tauri::command]
fn place_presenter(app: AppHandle, x: i32, y: i32, full: bool) -> Result<(), String> {
    let window = app.get_webview_window(MAIN).ok_or("the presenter's window is gone")?;
    if full {
        return full_screen_at(&window, PhysicalPosition::new(x, y));
    }
    window.set_fullscreen(false).map_err(|error| error.to_string())?;
    window
        .set_position(Position::Physical(PhysicalPosition::new(x + 40, y + 40)))
        .map_err(|error| error.to_string())?;
    window.maximize().map_err(|error| error.to_string())
}

/// Lets the windows read the files of a presentation's folder through the asset protocol
/// (`asset://`), which is how the audience's window plays its videos.
///
/// The app starts with no file allowed (`"scope": []` in tauri.conf.json), and each
/// presentation shown adds its own folder, so a page cannot read the rest of the disk.
/// Only a folder that holds a presentation is taken; for a PDF (which has no videos) nothing
/// is allowed.
fn allow_presentation(app: &AppHandle, folder: &Path) -> Result<(), String> {
    if !folder.join(PRESENTATION).is_file() {
        return Ok(());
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

/// Ends the app: a talk given for decker Stage is over, and Stage takes it from there.
#[tauri::command]
fn finish(app: AppHandle) {
    app.exit(0);
}

/// Where the calls go: Stage's host through the pipe when Stage started Talk, else a host of
/// the app's own. Every push goes to every window.
fn sessions(app: &AppHandle) -> Sessions {
    if following().is_some() {
        let pushing = app.clone();
        let ending = app.clone();
        let remote = Remote::start(
            BufReader::new(std::io::stdin()),
            std::io::stdout(),
            move |push: Value| {
                let _ = pushing.emit(PUSH, push);
            },
            // Stage has gone: there is nothing left to present.
            move || ending.exit(0),
        );
        return Sessions::Stage(remote);
    }
    let handle = app.clone();
    // Talk only looks at presentations: a `.dks` file is opened as a private copy, so that it
    // can be presented while it is open in decker Stage.
    let host = Host::new(move |push: Push| {
        let _ = handle.emit(PUSH, &push);
    })
    .for_viewing();
    Sessions::Own(host)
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
    decker_host::report::set_program("decker-talk");
    decker_host::report::log_panics();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // `manage` keeps the sessions for the life of the app; commands get them as
            // `State<Sessions>`.
            let sessions = sessions(app.handle());
            app.manage(sessions);
            // Last: the page calls the app as soon as it loads.
            open_window(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            call,
            start_document,
            start_following,
            screens,
            open_audience,
            place_presenter,
            close_audience,
            finish
        ])
        .run(context())
        .expect("decker Talk could not start");
}
