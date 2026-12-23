//! What decker Write, Stage, Talk and Library share around their windows.
//!
//! Each app is a thin Tauri program (`apps/*/src-tauri/src/lib.rs`) that says which calls
//! and windows it has. What is the same for all is here, once:
//!
//! - [`start`]: the log, the debug mode, the watch for failures, before anything else;
//! - [`configured`], [`open_windows`], [`made_alike`]: how a window is made, driven by a test or
//!   with the web inspector in debug mode;
//! - `watch_windows`: what the diagnostics may ask of the windows' library;
//! - [`window_event`]: the events of the windows, in the log;
//! - [`run`]: the life of the app, and its proper end.
//!
//! Nothing here knows what a document is.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use decker_host::diagnosis::{self, debug_is_on, Frame, Platform, Start, AFTER_CRASH};
use tauri::{AppHandle, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent};

mod failure;

/// The option that switches the debug mode on for one run.
const DEBUG: &str = "--debug";

/// Whether the windows were made: a failure before that is told outside a window.
static OPENED: AtomicBool = AtomicBool::new(false);

/// Starts an app: its log (named `decker-write`), the debug mode when `--debug` is given, the
/// reports of its failures. The first thing an app does.
pub fn start(program: &str) {
    let given = |option: &str| std::env::args().skip(1).any(|argument| argument == option);
    let how = Start { debug: given(DEBUG), app: true, after_crash: given(AFTER_CRASH) };
    diagnosis::start(program, how);
    failure::watch_main_thread();
}

/// The app's settings (`tauri.conf.json`), with what a smoke test on Windows needs in its
/// window (see [`decker_host::webview`]) and, in debug mode, the web inspector; unchanged when
/// a person starts the app as usual.
#[must_use]
pub fn configured(mut context: tauri::Context) -> tauri::Context {
    let driven = decker_host::webview::driven();
    for window in &mut context.config_mut().app.windows {
        window.devtools = Some(debug_is_on());
        if let Some(driven) = &driven {
            window.additional_browser_args = Some(driven.arguments.clone());
            window.data_directory.clone_from(&driven.data_folder);
        }
    }
    context
}

/// A window made while the app runs (a manager, the audience's), given what [`configured`]
/// gives the first: WebView2 refuses a second window whose arguments differ.
pub fn made_alike<'a, M: Manager<tauri::Wry>>(
    mut builder: WebviewWindowBuilder<'a, tauri::Wry, M>,
) -> WebviewWindowBuilder<'a, tauri::Wry, M> {
    builder = builder.devtools(debug_is_on());
    if let Some(driven) = decker_host::webview::driven() {
        builder = builder.additional_browser_args(&driven.arguments);
        if let Some(folder) = driven.data_folder {
            builder = builder.data_directory(folder);
        }
    }
    builder
}

/// Makes the app's windows as `tauri.conf.json` describes them (`create` is off there), with a
/// title that follows the page's: the name of the document and whether it is saved show in the
/// title bar, the taskbar and the window switcher. Tauri does not pass the page's title on.
///
/// # Errors
///
/// When the system cannot make a window.
pub fn open_windows(app: &tauri::App) -> tauri::Result<()> {
    watch_windows(app.handle());
    for described in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app, described)?
            .on_document_title_changed(|window, title| {
                // A window that is gone needs no title.
                let _ = window.set_title(&title);
            })
            .build()?;
        log::info!("window {} made", described.label);
    }
    OPENED.store(true, Ordering::Relaxed);
    Ok(())
}

/// Says that an app made its windows itself, as decker Library does (one for each file): the
/// diagnostics look at them, and a failure is told in them from now on.
pub fn windows_made(app: &AppHandle) {
    watch_windows(app);
    OPENED.store(true, Ordering::Relaxed);
}

/// Tells the diagnostics what they may ask of the windows' library.
fn watch_windows(app: &AppHandle) {
    let (facts, frames, inspected) = (app.clone(), app.clone(), app.clone());
    diagnosis::set_platform(Platform {
        facts: Box::new(move || describe(&facts)),
        windows: Box::new(move || seen(&frames)),
        inspect: Box::new(move |window| inspect(&inspected, window)),
    });
}

/// The web view, the screens and the windows, for the diagnostics.
fn describe(app: &AppHandle) -> Vec<(String, String)> {
    let mut facts = Vec::new();
    let mut say = |name: &str, value: String| facts.push((name.to_string(), value));
    say("web view", tauri::webview_version().unwrap_or_else(|error| format!("not known: {error}")));
    say("Tauri", tauri::VERSION.to_string());
    let windows = app.webview_windows();
    let screens = windows.values().next().and_then(|window| window.available_monitors().ok()).unwrap_or_default();
    for (rank, screen) in screens.iter().enumerate() {
        let (place, size) = (screen.position(), screen.size());
        let scale = screen.scale_factor();
        say(
            &format!("screen {}", rank + 1),
            format!("{}x{} at {},{}, scale {scale}", size.width, size.height, place.x, place.y),
        );
    }
    for (label, window) in &windows {
        say(&format!("window {label}"), state_of(window));
    }
    facts
}

/// How a window stands: its size, whether it is seen, whether it has the keyboard.
fn state_of(window: &WebviewWindow) -> String {
    let yes = |answer: tauri::Result<bool>, word: &str| {
        if answer.unwrap_or(false) {
            format!(", {word}")
        } else {
            String::new()
        }
    };
    let size = window.inner_size().map_or("unknown size".to_string(), |size| format!("{}x{}", size.width, size.height));
    format!(
        "{size}, scale {}{}{}{}{}{}",
        window.scale_factor().unwrap_or(1.0),
        yes(window.is_visible(), "visible"),
        yes(window.is_focused(), "focused"),
        yes(window.is_minimized(), "minimised"),
        yes(window.is_maximized(), "maximised"),
        yes(window.is_fullscreen(), "full screen"),
    )
}

/// Where the windows that can be seen are.
fn seen(app: &AppHandle) -> Vec<Frame> {
    let frame = |(label, window): (String, WebviewWindow)| {
        let shown = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
        let (place, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
        shown.then_some(Frame { window: label, x: place.x, y: place.y, width: size.width, height: size.height })
    };
    app.webview_windows().into_iter().filter_map(frame).collect()
}

/// Opens the web inspector of a window.
fn inspect(app: &AppHandle, label: &str) -> Result<(), String> {
    #[cfg(any(debug_assertions, not(target_os = "macos")))]
    {
        let window = app.get_webview_window(label).ok_or("The window is gone.")?;
        window.open_devtools();
        // A window keeps what it was made with: one made before the debug mode has none.
        if window.is_devtools_open() || cfg!(windows) {
            return Ok(());
        }
        Err("The inspector opens in windows made in debug mode: close decker and start it again.".to_string())
    }
    #[cfg(not(any(debug_assertions, not(target_os = "macos"))))]
    {
        let _ = (app, label);
        Err("The web inspector is not in this program on macOS.".to_string())
    }
}

/// Writes the events of the windows to the log: the keyboard given or taken (a page can only
/// hear keys while its window has it), the size, the screen, the closing.
pub fn window_event(window: &Window, event: &WindowEvent) {
    let label = window.label();
    match event {
        WindowEvent::Focused(has) => log::debug!("window {label}: {} the keyboard", if *has { "has" } else { "lost" }),
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => log::info!("window {label}: scale {scale_factor}"),
        WindowEvent::CloseRequested { .. } => log::info!("window {label}: asked to close"),
        WindowEvent::Destroyed => log::info!("window {label}: closed"),
        WindowEvent::Resized(size) => log::trace!("window {label}: {}x{}", size.width, size.height),
        WindowEvent::Moved(place) => log::trace!("window {label}: at {},{}", place.x, place.y),
        // Files dragged: how many, never which.
        WindowEvent::DragDrop(_) => log::trace!("window {label}: something is dragged over it"),
        _ => {}
    }
}

/// Runs the app until its last window closes. When it cannot start at all (no web view
/// installed, no screen), the reason is shown in a small window of the system.
pub fn run(builder: tauri::Builder<tauri::Wry>, context: tauri::Context) {
    run_opening(builder, context, |_, _| {});
}

/// Runs the app as [`run`] does, and tells it which files the system hands over while it runs:
/// macOS gives a program the files to open that way, never on its command line.
pub fn run_opening(
    builder: tauri::Builder<tauri::Wry>,
    context: tauri::Context,
    open: impl Fn(&AppHandle, PathBuf) + 'static,
) {
    match builder.build(configured(context)) {
        Ok(app) => app.run(move |app, event| match event {
            RunEvent::Exit => diagnosis::end(),
            #[cfg(target_os = "macos")]
            RunEvent::Opened { urls } => {
                for file in urls.iter().filter_map(|address| address.to_file_path().ok()) {
                    open(app, file);
                }
            }
            // Other systems name the files on the command line.
            _ => {
                let _ = (&open, app);
            }
        }),
        Err(error) => {
            log::error!("could not start: {error}");
            failure::tell(&format!("decker could not start: {error}"));
            // The reason was told: the next start need not say it failed.
            diagnosis::end();
            std::process::exit(1);
        }
    }
}

/// Whether the windows were made.
fn opened() -> bool {
    OPENED.load(Ordering::Relaxed)
}
