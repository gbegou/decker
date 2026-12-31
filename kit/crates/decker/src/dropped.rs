//! The files dropped on a window of decker Write or decker Stage, on Linux.
//!
//! A page is told of a drop by its web view, with the files in it. WebKitGTK gives none any more: it hides the files of
//! another program from the page, and opens what is dropped in the place of the app. There, Tauri takes the drop
//! before the web view, and tells the page only the paths. The page asks for the files here, and hands them to itself as the
//! drop it would have had (`ui/src/backend/dropped.ts`).
//!
//! ```text
//! another program ── WindowEvent::DragDrop ──▶ Dropped ◀── invoke("take_dropped", rank) ── the page: the bytes
//! ```
//!
//! Only what the person dropped can be asked for, and once: a page names no path.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use tauri::ipc::Response;
use tauri::{DragDropEvent, Manager, State, WebviewWindow, Window};

/// The files dropped last on each window, by the name Tauri knows it by; `None` for one that was taken.
#[derive(Default)]
pub struct Dropped(Mutex<HashMap<String, Vec<Option<PathBuf>>>>);

impl Dropped {
    /// Keeps the files dropped on a window, in the place of those of before.
    fn keep(&self, window: &str, paths: &[PathBuf]) {
        let paths = paths.iter().cloned().map(Some).collect();
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(window.to_string(), paths);
    }

    /// Gives one of them, once.
    fn take(&self, window: &str, rank: usize) -> Option<PathBuf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_mut(window)?.get_mut(rank)?.take()
    }
}

/// Keeps what is dropped on a window for its page.
pub fn heard(window: &Window, event: &DragDropEvent) {
    if let DragDropEvent::Drop { paths, .. } = event {
        log::debug!("window {}: {} dropped", window.label(), paths.len());
        if let Some(dropped) = window.try_state::<Dropped>() {
            dropped.keep(window.label(), paths);
        }
    }
}

/// Gives the page one of the files dropped last on its window, by its place among them. A folder, or a file that cannot
/// be read, is refused.
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command(async)]
pub fn take_dropped(window: WebviewWindow, dropped: State<'_, Dropped>, rank: usize) -> Result<Response, String> {
    let path = dropped.take(window.label(), rank).ok_or("nothing was dropped")?;
    std::fs::read(&path).map(Response::new).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_gets_its_own_files_and_each_once() {
        let dropped = Dropped::default();
        dropped.keep("write", &[PathBuf::from("a.png"), PathBuf::from("b.bib")]);
        assert_eq!(dropped.take("chapter-1", 0), None);
        assert_eq!(dropped.take("write", 1), Some(PathBuf::from("b.bib")));
        assert_eq!(dropped.take("write", 1), None);
        assert_eq!(dropped.take("write", 2), None);
        dropped.keep("write", &[PathBuf::from("c.png")]);
        assert_eq!(dropped.take("write", 0), Some(PathBuf::from("c.png")), "the last drop");
    }
}
