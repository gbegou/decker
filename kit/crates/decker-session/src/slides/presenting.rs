//! What is being presented: the moment the audience sees, and the ink drawn over it.
//!
//! decker Talk has two windows on one presentation, or on one PDF: the presenter's, which
//! moves on, and the audience's, which follows. The presenter's window says what it shows
//! (a [`Presenting`]); the host keeps it and pushes it to every window as an
//! [`Event::Presenting`](crate::Event::Presenting), so the audience's window shows the same
//! slide at the same click. The session's thread is not involved: nothing in the
//! presentation changes.
//!
//! The pen and the highlighter draw strokes over a slide ([`InkStroke`]). Each change the
//! presenter makes is sent as an [`InkChange`]; the host keeps the strokes of every slide
//! ([`Ink`]) for a window that comes late, and pushes the change as
//! [`Event::Ink`](crate::Event::Ink). The strokes live as long as the talk: they are never
//! written into the presentation.

use std::collections::HashMap;

use decker_typeset::pdf_pages::PagePart;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use decker_slides::SlideId;

/// What the audience is to see now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Presenting {
    /// The slide, or the page of a PDF, shown.
    pub showing: Showing,
    /// Whether the screen is covered: black or white instead of the slide.
    pub cover: Cover,
    /// Where the speaker points on the slide, drawn as a red dot for the audience; `None`
    /// (left out of the JSON) when the speaker does not point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pointer: Option<Pointer>,
}

/// What is shown: a slide of a presentation at a click, or a page of a PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Showing {
    /// A slide at a click.
    Slide {
        /// The slide.
        slide: SlideId,
        /// The click: 0 is the slide as it first appears.
        click: u32,
    },
    /// A page of a PDF.
    Page {
        /// Its rank, from 0.
        page: u32,
        /// The part of it the audience sees: the left half when the right half holds the
        /// speaker's notes (Beamer's "notes on second screen").
        part: PagePart,
    },
}

impl Showing {
    /// Where ink drawn while this is shown belongs: the slide (whatever the click), or the page.
    #[must_use]
    pub fn place(self) -> InkPlace {
        match self {
            Showing::Slide { slide, .. } => InkPlace::Slide(slide),
            Showing::Page { page, .. } => InkPlace::Page(page),
        }
    }
}

/// What covers the audience's screen, if anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Cover {
    /// Nothing: the slide is seen.
    Nothing,
    /// A black screen (B or the full stop of a clicker): the audience looks at the speaker.
    Black,
    /// A white screen (W or the comma): the projector lights a whiteboard.
    White,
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

/// Where strokes are drawn: on a slide (they stay through its clicks), or on a page of a PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum InkPlace {
    /// A slide.
    Slide(SlideId),
    /// A page of a PDF, by its rank from 0.
    Page(u32),
}

/// What draws a stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum InkTool {
    /// A pen: an opaque line, thinner or thicker with the pressure of a stylus.
    Pen,
    /// A highlighter: a broad see-through line, the same width all along.
    Highlighter,
}

/// One point of a stroke: across and down in ten-thousandths of the slide's width and height
/// (fine enough for a large screen), and the pressure of the stylus from 0 to 100 (50 for a
/// mouse or a finger, which give none). Written as a list of three numbers, to keep long
/// strokes short in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct InkPoint(pub u16, pub u16, pub u8);

/// A line drawn over a slide with the pen or the highlighter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct InkStroke {
    /// What drew it.
    pub tool: InkTool,
    /// Its colour, as CSS writes it (`#d81b60`).
    pub color: String,
    /// Its width at the usual pressure, in ten-thousandths of the slide's width.
    pub width: u16,
    /// Its points, in the order drawn.
    pub points: Vec<InkPoint>,
}

/// A change of the ink of one place, as the presenter's window makes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct InkChange {
    /// The slide or page it is drawn on.
    pub place: InkPlace,
    /// What changes.
    pub edit: InkEdit,
}

/// What changes in the ink of a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum InkEdit {
    /// A new stroke starts, with its first points.
    Start(InkStroke),
    /// The stroke being drawn (the last) goes on with more points.
    Extend(Vec<InkPoint>),
    /// The last stroke is taken back.
    Undo,
    /// The stroke at a rank (from 0, the first drawn) is rubbed out.
    Erase(u32),
    /// Every stroke of the place is rubbed out.
    Clear,
}

/// The strokes of one place, as a window that comes late receives them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct PlaceInk {
    /// The slide or page.
    pub place: InkPlace,
    /// Its strokes, the first drawn first.
    pub strokes: Vec<InkStroke>,
}

/// The ink of a whole talk: the strokes of every place drawn on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ink {
    /// The strokes of each place, the first drawn first.
    places: HashMap<InkPlace, Vec<InkStroke>>,
}

impl Ink {
    /// Makes a change, as the windows make it too (`ui/src/talk/ink.ts`). A change that
    /// names no stroke (extending or undoing where nothing is drawn) does nothing.
    pub fn apply(&mut self, change: InkChange) {
        let strokes = self.places.entry(change.place).or_default();
        match change.edit {
            InkEdit::Start(stroke) => strokes.push(stroke),
            InkEdit::Extend(points) => {
                if let Some(last) = strokes.last_mut() {
                    last.points.extend(points);
                }
            }
            InkEdit::Undo => {
                strokes.pop();
            }
            InkEdit::Erase(rank) => {
                if let Some(rank) = usize::try_from(rank).ok().filter(|rank| *rank < strokes.len()) {
                    strokes.remove(rank);
                }
            }
            InkEdit::Clear => strokes.clear(),
        }
        if strokes.is_empty() {
            self.places.remove(&change.place);
        }
    }

    /// Every place drawn on, with its strokes.
    #[must_use]
    pub fn all(&self) -> Vec<PlaceInk> {
        self.places.iter().map(|(place, strokes)| PlaceInk { place: *place, strokes: strokes.clone() }).collect()
    }

    /// The strokes of a place: none when nothing is drawn there.
    #[must_use]
    pub fn of(&self, place: InkPlace) -> &[InkStroke] {
        self.places.get(&place).map_or(&[], Vec::as_slice)
    }
}
