//! The windows of the managers (notations, bibliography) of decker Write.
//!
//! A manager can be shown in a window of its own. It is a second window of the same app, on
//! the same sessions: it asks the same [`Host`](decker_host::Host) the same calls and hears the
//! same pushes (Tauri gives every push to every window), and what it asks of the main window
//! goes through the session (see `decker_host::Call::Tell`), not through anything shared here.
//! So this file only makes, finds and closes windows.
//!
//! The windows are named `panel-<panel>-<session>`: one for each panel of each open document,
//! so a document opened twice has its own managers each time. Their page is the app's page
//! with the panel and the session in its address (see `kit/apps/ui/src/panels/panels.ts`).

use serde::Deserialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, Window, WindowEvent};

/// What every panel window's name starts with.
const PREFIX: &str = "panel-";

/// The label of the main window: when it goes, the windows of its managers go too.
const MAIN: &str = "main";

/// Where and how big a window was left, in logical pixels (what the page measures).
#[derive(Deserialize)]
pub struct Frame {
    /// The width of the page.
    width: f64,
    /// The height of the page.
    height: f64,
    /// The left edge of the window on the screen, if the person ever moved it.
    x: Option<f64>,
    /// The top edge.
    y: Option<f64>,
}

/// Opens the window of a panel, or brings it to the front when it is open already.
///
/// `address` is the page of the app with the panel and the session in its query. `frame` is the
/// size and place the person left the window at, or a first size; a place that no screen shows
/// any more (a screen was unplugged) is dropped, and the system chooses one.
///
/// `async` because a window made from a command that is not would wait for the thread that
/// draws the windows, which waits for the command (on Windows).
#[tauri::command(async)]
pub fn open_panel(
    app: AppHandle,
    label: String,
    address: String,
    title: String,
    frame: Option<Frame>,
) -> Result<(), String> {
    if !label.starts_with(PREFIX) {
        return Err(format!("{label} is not the name of a panel window"));
    }
    if let Some(window) = app.get_webview_window(&label) {
        // A window of the panel is there: it comes forward, as it is.
        window.unminimize().map_err(|error| error.to_string())?;
        window.show().map_err(|error| error.to_string())?;
        return window.set_focus().map_err(|error| error.to_string());
    }
    let (width, height) = frame.as_ref().map_or((920.0, 680.0), |frame| (frame.width, frame.height));
    let mut builder = tauri::WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(address.into()))
        .title(title)
        .inner_size(width, height)
        .min_inner_size(360.0, 300.0)
        .visible(false);
    // A window of a driven app must be made as the first one was (see `context`).
    if let Some(driven) = decker_host::webview::driven() {
        builder = builder.additional_browser_args(&driven.arguments);
        if let Some(folder) = driven.data_folder {
            builder = builder.data_directory(folder);
        }
    }
    let window = builder.build().map_err(|error| error.to_string())?;
    match frame.and_then(|frame| frame.x.zip(frame.y)) {
        Some((x, y)) if on_a_screen(&window, x, y) => {
            window
                .set_position(tauri::Position::Logical(tauri::LogicalPosition::new(x, y)))
                .map_err(|error| error.to_string())?;
        }
        _ => window.center().map_err(|error| error.to_string())?,
    }
    window.show().map_err(|error| error.to_string())
}

/// Whether a point (logical pixels) is on one of the screens: a window left there can be seen.
fn on_a_screen(window: &WebviewWindow, x: f64, y: f64) -> bool {
    let Ok(screens) = window.available_monitors() else { return false };
    screens.iter().any(|screen| {
        let scale = screen.scale_factor();
        let (left, top) = (f64::from(screen.position().x) / scale, f64::from(screen.position().y) / scale);
        let (width, height) = (f64::from(screen.size().width) / scale, f64::from(screen.size().height) / scale);
        // A margin inside the screen, so that the title bar can be grabbed.
        x >= left - 40.0 && x < left + width - 80.0 && y >= top - 10.0 && y < top + height - 80.0
    })
}

/// Closes one panel window, if it is open.
#[tauri::command]
pub fn close_panel(app: AppHandle, label: String) -> Result<(), String> {
    match app.get_webview_window(&label).filter(|_| label.starts_with(PREFIX)) {
        Some(window) => window.destroy().map_err(|error| error.to_string()),
        None => Ok(()),
    }
}

/// Closes the panel windows of a document (a session): the document was closed.
#[tauri::command]
pub fn close_panels_of(app: AppHandle, session: u32) -> Result<(), String> {
    close_where(&app, |label| label.ends_with(&format!("-{session}")))
}

/// Closes the panel windows whose names a test accepts.
fn close_where(app: &AppHandle, wanted: impl Fn(&str) -> bool) -> Result<(), String> {
    for (label, window) in app.webview_windows() {
        if label.starts_with(PREFIX) && wanted(&label) {
            window.destroy().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Closes the window that asks: a panel's window asked to be closed (its Dock button, or Ctrl+W).
#[tauri::command]
pub fn close_self(window: WebviewWindow) -> Result<(), String> {
    window.destroy().map_err(|error| error.to_string())
}

/// Brings the window that asks to the front and gives it the keyboard: a manager asked the
/// main window to show the selection.
#[tauri::command]
pub fn raise_self(window: WebviewWindow) -> Result<(), String> {
    window.unminimize().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

/// What the app does when a window changes: when the main window is gone, so are the windows
/// of its managers (nothing is left for them to show). Given to `on_window_event`.
pub fn window_event(window: &Window, event: &WindowEvent) {
    if window.label() == MAIN && matches!(event, WindowEvent::Destroyed) {
        // A window that cannot be closed (it is gone already) is nothing to report.
        let _ = close_where(window.app_handle(), |_| true);
    }
}
