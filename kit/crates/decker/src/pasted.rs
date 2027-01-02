//! The HTML that another program put on the clipboard, for the pages of decker Write and decker Stage.
//!
//! The plugin of the clipboard reads text and pictures, and no HTML. A page can ask its web view, which gives it only
//! while the person's key is being answered: a moment too late it refuses, and the lists and the bold words of what was
//! copied were lost. So the program reads it itself.

/// The HTML on the clipboard; empty when it holds none.
///
/// `async`: another program hands it over, which must not hold the thread that draws the windows.
#[tauri::command(async)]
pub fn pasted_html() -> String {
    arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get().html()).unwrap_or_else(|why| {
        log::debug!("no HTML on the clipboard: {why}");
        String::new()
    })
}
