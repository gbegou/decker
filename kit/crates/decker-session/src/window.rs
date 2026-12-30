//! What one window of a document asks of the other windows of the same document.
//!
//! A document can be shown in more than one window: its pages in the main window, and a
//! manager (notations, bibliography) in a window of its own. They all talk to the one
//! session, so what one does to the document shows in the others at once. A few things
//! are not changes of the document but a window asking another to do something with
//! itself: "show me the place I just chose", "put this panel back beside the pages". They
//! travel through the session too (never through shared state of the pages), as a
//! [`WindowRequest`] that the host pushes to every window as [`crate::Event::Window`];
//! the window it concerns answers and the others ignore it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Something a window asks of the other windows of its document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum WindowRequest {
    /// Show the selection: the window of the pages scrolls to it, comes to the front and
    /// takes the keyboard. What a manager asks after it cites an entry, inserts a
    /// notation or goes to one of its uses.
    Reveal,
    /// Put a panel back where it was before it had a window of its own: the window of
    /// the pages shows it beside the pages. `panel` is the panel's name (the same words
    /// the windows use for it in their address), so a panel declared later needs no
    /// change here.
    Dock {
        /// Which panel.
        panel: String,
    },
    /// Open the form of a new entry in a panel that is already open in a window of its
    /// own ("Insert > New notation" while the notation manager has its window).
    New {
        /// Which panel.
        panel: String,
    },
    /// decker Talk ended a talk it gave of a presentation decker Stage edits: Stage shows the
    /// slide the talk stopped at (see `decker-host/src/pipes.rs`).
    Presented {
        /// The slide shown last; `None` when the talk showed none.
        slide: Option<decker_slides::SlideId>,
    },
    /// The presenter's window of decker Talk presents another edition: the audience's window asks for its pages
    /// again, whose numbers are others. The host says it (`Call::SlidesPresentEdition`).
    PresentsEdition {
        /// The id of the edition; `None` for the talk.
        edition: Option<String>,
    },
}
