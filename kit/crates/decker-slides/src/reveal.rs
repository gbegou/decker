//! Revealing an element part by part: a list one paragraph a click, a table one row a
//! click, a plot one curve a click.
//!
//! A build step ([`crate::Step`]) changes an element as a whole. A [`Reveal`] says that the
//! element comes in parts: from a click on, each click shows one more of them. It is one
//! value on the element rather than a step a part, so a paragraph added to a list, or a
//! row to a table, is revealed in its turn with nothing to redo.
//!
//! The parts not reached yet keep their room on the page (nothing jumps when they come).
//! A Typst element is different: decker does not know its parts, so it is told how many
//! have come by the variable `step`, and its own markup draws what that asks for.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::element::{Element, ElementKind};

/// How many seconds a part takes to fade in, when it is presented.
pub const REVEAL_SECONDS: f64 = 0.3;

/// What the parts of an element are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum RevealBy {
    /// The paragraphs of a text box or of a shape (the points of a list).
    Paragraphs,
    /// The rows of a table under its header, which shows from the start.
    Rows,
    /// The columns of a table, the first one too.
    Columns,
    /// The steps of a Typst element, as many as said here: its markup reads the variable
    /// `step`, 0 before the first of them and this number after the last.
    Steps(u32),
}

/// That an element comes part by part: see the top of this file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Reveal {
    /// What its parts are.
    pub by: RevealBy,
    /// The click the first part comes at; each click after it brings the next. With 0 the
    /// first part is there when the slide comes in.
    pub from: u32,
}

impl Reveal {
    /// How many parts are shown at a click, out of `parts`.
    ///
    /// ```
    /// use decker_slides::{Reveal, RevealBy};
    ///
    /// let reveal = Reveal { by: RevealBy::Paragraphs, from: 2 };
    /// let shown: Vec<u32> = (0..6).map(|click| reveal.shown(3, click)).collect();
    /// assert_eq!(shown, [0, 0, 1, 2, 3, 3]);
    /// ```
    pub fn shown(self, parts: u32, click: u32) -> u32 {
        // `saturating_sub` stops at 0 rather than going below: unsigned numbers have no
        // negatives.
        (click + 1).saturating_sub(self.from).min(parts)
    }
}

/// A count as the numbers of clicks are kept (a slide never has four billion parts).
fn count(of: usize) -> u32 {
    u32::try_from(of).unwrap_or(u32::MAX)
}

impl Element {
    /// How many parts the element is revealed in: 0 when it is not revealed part by part,
    /// or when what it is has no such parts (the rows of a text box).
    pub fn reveal_parts(&self) -> u32 {
        let Some(reveal) = self.attrs.reveal else { return 0 };
        match (reveal.by, &self.kind) {
            (RevealBy::Paragraphs, ElementKind::Text(text_box)) => count(text_box.body.paragraphs.len()),
            (RevealBy::Paragraphs, ElementKind::Shape(shape)) => count(shape.body.paragraphs.len()),
            (RevealBy::Rows, ElementKind::Table(table)) => {
                count(table.table.rows.len().saturating_sub(table.table.header_rows))
            }
            (RevealBy::Columns, ElementKind::Table(table)) => count(table.table.columns.len()),
            (RevealBy::Steps(steps), ElementKind::Typst(_)) => steps,
            _ => 0,
        }
    }

    /// How many of its parts show at a click; `None` when the whole element does (it is
    /// not revealed part by part).
    pub fn revealed_at(&self, click: u32) -> Option<u32> {
        let parts = self.reveal_parts();
        let reveal = self.attrs.reveal.filter(|_| parts > 0)?;
        Some(reveal.shown(parts, click))
    }

    /// The click the last part comes at; 0 when the element is not revealed part by part.
    pub(crate) fn last_reveal(&self) -> u32 {
        let parts = self.reveal_parts();
        self.attrs.reveal.filter(|_| parts > 0).map_or(0, |reveal| reveal.from + parts - 1)
    }
}
