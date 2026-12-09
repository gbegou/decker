//! What is being presented of a presentation: the moment the audience sees.
//!
//! decker Talk has two windows on one presentation: the presenter's, which moves on,
//! and the audience's, which follows. The presenter's window says which moment it shows
//! (a [`Presenting`]); the host keeps it and pushes it to every window of the
//! presentation as an [`Event::Presenting`](crate::Event::Presenting), so the
//! audience's window shows the same slide at the same click. The session's thread is
//! not involved: nothing in the presentation changes.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use decker_slides::SlideId;

/// The moment presented: a slide at a click, or a black screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Presenting {
    /// The slide shown.
    pub slide: SlideId,
    /// The click: 0 is the slide as it first appears.
    pub click: u32,
    /// Whether the audience sees a black screen instead (the speaker pressed B).
    pub black: bool,
}
