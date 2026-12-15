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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Presenting {
    /// The slide shown.
    pub slide: SlideId,
    /// The click: 0 is the slide as it first appears.
    pub click: u32,
    /// Whether the audience sees a black screen instead (the speaker pressed B).
    pub black: bool,
    /// Where the speaker points on the slide, drawn as a red dot for the audience; `None`
    /// (left out of the JSON) when the speaker does not point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pointer: Option<Pointer>,
}

/// A place on the slide the speaker points at, in thousandths of the slide's width and
/// height from its top left corner: (500, 500) is the middle, whatever the size of the
/// windows. Whole numbers keep the moment comparable as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Pointer {
    /// Across, from 0 (left edge) to 1000 (right edge).
    pub x: u16,
    /// Down, from 0 (top edge) to 1000 (bottom edge).
    pub y: u16,
}
