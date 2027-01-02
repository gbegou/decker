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
//! **Presenting for decker Stage.** Started by Stage as `decker talk --follow 3 --from 12`,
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
use tauri::{
    AppHandle, Emitter, Manager, Monitor, PhysicalPosition, Position, State, WebviewWindow, Window, WindowEvent,
};

use crate::handed;
use crate::identity;
use crate::shell;
use decker_mode::{App, Start};

/// The name of the event that carries a [`Push`] to the windows.
const PUSH: &str = "push";

/// The label of the audience's window: Tauri knows windows by their labels.
const AUDIENCE: &str = "audience";

/// The label of the presenter's window.
const MAIN: &str = "talk";

/// The options that say what Stage asked Talk to present: they are followed by a value.
const OPTIONS: [&str; 2] = [FOLLOW, FROM];

/// The option that names Stage's session.
const FOLLOW: &str = "--follow";

/// The option that names the slide to start from.
const FROM: &str = "--from";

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
fn call(window: WebviewWindow, sessions: State<'_, Sessions>, call: Value) -> Value {
    // What is asked of the log and the diagnostics is about this program, whoever holds the
    // presentation: it never goes through the pipe.
    let about_itself = call.get("type").is_some_and(|name| name == "Diagnosis");
    let own = match &*sessions {
        Sessions::Stage(remote) if !about_itself => return remote.call(call),
        Sessions::Stage(_) => None,
        Sessions::Own(host) => Some(host),
    };
    let reply = match (serde_json::from_value::<Call>(call), own) {
        (Ok(Call::Diagnosis(call)), host) => decker_host::diagnosis::answer(call, host),
        (Ok(call), Some(host)) => decker_host::diagnosis::for_window(window.label(), || host.call(call)),
        (Ok(_), None) => decker_host::Reply::Failed("decker Stage was closed.".to_string()),
        (Err(error), _) => decker_host::Reply::Failed(format!("not a call: {error}")),
    };
    serde_json::to_value(reply).unwrap_or(Value::Null)
}

/// The presentation or PDF the app was started for: the first argument of the command line
/// that is not an option (nor the value of one).
// As above: the state is handed over by value.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
fn start_document(asked: State<'_, Start>) -> Option<String> {
    asked.document(&OPTIONS)
}

/// What Stage asked Talk to present, when Stage started it (`--follow`, `--from`).
fn following(asked: &Start) -> Option<Following> {
    let session = asked.value_of(FOLLOW)?.parse().ok()?;
    let slide = asked.value_of(FROM).and_then(|slide| slide.parse().ok());
    Some(Following { session, slide })
}

/// What Stage asked Talk to present; `None` when Talk was started on its own.
// As above: the state is handed over by value.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
fn start_following(asked: State<'_, Start>) -> Option<Following> {
    following(&asked)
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

/// Opens the audience's window on the page `query` asks for (the app's page, with the session to
/// follow in its query), full screen on the screen whose top left corner is (`x`, `y`) when
/// one is given; otherwise as an ordinary window. The window that is open already is moved there (the screens were
/// swapped), and shows the page when it is another one: a window closed now would keep its name for a moment more, and
/// no other could be made.
/// `folder` is the presentation's: its files (the videos) become readable by the windows.
///
/// `async` because a window made from a command that is not would wait for the thread
/// that draws the windows, which waits for the command (on Windows).
#[tauri::command(async)]
fn open_audience(app: AppHandle, query: String, folder: String, x: Option<i32>, y: Option<i32>) -> Result<(), String> {
    allow_presentation(&app, Path::new(&folder))?;
    if let Some(open) = app.get_webview_window(AUDIENCE) {
        show_again(&open, &query, x, y).map_err(|error| error.to_string())?;
        give_keyboard(&app);
        return Ok(());
    }
    let builder = tauri::WebviewWindowBuilder::new(&app, AUDIENCE, identity::page(App::Talk, &query))
        .title("decker Talk")
        .inner_size(960.0, 540.0)
        .focused(false)
        .visible(false);
    let window = shell::made_alike(builder).build().map_err(|error| error.to_string())?;
    if let (Some(x), Some(y)) = (x, y) {
        full_screen_at(&window, PhysicalPosition::new(x, y)).map_err(|error| error.to_string())?;
    }
    window.show().map_err(|error| error.to_string())?;
    give_keyboard(&app);
    Ok(())
}

/// Gives the presenter's window the keyboard: the system gives it to the window shown last. Some systems refuse it to
/// a program; the audience's window then passes the keys on (`kit/apps/talk/src/passedKeys.ts`).
fn give_keyboard(app: &AppHandle) {
    let given = app.get_webview_window(MAIN).map(|window| window.set_focus());
    if let Some(Err(error)) = given {
        log::warn!("the presenter's window was not given the keyboard: {error}");
    }
}

/// The events of the two windows. The audience's goes with the presenter's: alone, it would fill a screen with a slide
/// that nothing changes or closes.
fn window_event(window: &Window, event: &WindowEvent) {
    shell::window_event(window, event);
    if window.label() == MAIN && matches!(event, WindowEvent::Destroyed) {
        if let Err(why) = close_audience(window.app_handle().clone()) {
            log::warn!("the audience's window stays open: {why}");
        }
    }
}

/// Shows a page in the audience's window that is open, on the screen given.
fn show_again(window: &WebviewWindow, query: &str, x: Option<i32>, y: Option<i32>) -> tauri::Result<()> {
    let shown = window.url()?;
    let mut wanted = shown.clone();
    wanted.set_query(Some(query));
    if wanted != shown {
        window.navigate(wanted)?;
    }
    if let (Some(x), Some(y)) = (x, y) {
        full_screen_at(window, PhysicalPosition::new(x, y))?;
    }
    window.show()
}

/// Moves a window to the screen whose top left corner is given, and makes it fill that screen.
fn full_screen_at(window: &WebviewWindow, place: PhysicalPosition<i32>) -> tauri::Result<()> {
    window.set_fullscreen(false)?;
    window.set_position(Position::Physical(place))?;
    window.set_fullscreen(true)
}

/// Puts the presenter's window on the screen whose top left corner is given, filling it (the
/// screen the person chose for it, or the only one in the one-screen mode); with `full` false,
/// back to an ordinary window there.
#[tauri::command]
fn place_presenter(app: AppHandle, x: i32, y: i32, full: bool) -> Result<(), String> {
    let window = app.get_webview_window(MAIN).ok_or("the presenter's window is gone")?;
    if full {
        return full_screen_at(&window, PhysicalPosition::new(x, y)).map_err(|error| error.to_string());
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
    log::info!("the talk given for decker Stage is over");
    app.exit(0);
}

/// Where the calls go: Stage's host through the pipe when Stage started Talk, else a host of
/// the app's own. Every push goes to every window.
fn sessions(app: &AppHandle, asked: &Start) -> Sessions {
    if following(asked).is_some() {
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
    .typesetting_first_elsewhere()
    .for_viewing();
    Sessions::Own(host)
}

/// Starts the app and runs it until its last window closes.
pub fn run(asked: Start) {
    // First of all: from here on, what the app does and what goes wrong is in its log.
    shell::start(&asked);
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            // `manage` keeps the sessions for the life of the app; commands get them as
            // `State<Sessions>`.
            let sessions = sessions(app.handle(), &asked);
            app.manage(sessions);
            app.manage(asked);
            // Last: the page calls the app as soon as it loads.
            shell::open_windows(app)?;
            Ok(())
        })
        .on_window_event(window_event)
        .invoke_handler(tauri::generate_handler![
            call,
            start_document,
            handed::take_handed,
            handed::open_another,
            start_following,
            screens,
            open_audience,
            place_presenter,
            close_audience,
            finish
        ]);
    shell::run(App::Talk, app);
}
