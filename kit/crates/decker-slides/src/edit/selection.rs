//! What is selected: slides, elements, or a place in a text.
//!
//! A place in a text is an element, a [`Part`] (which of its texts: a paragraph, a cell,
//! a caption) and an offset, as a place in a document is a block, a part and an offset
//! (`decker_doc::Position`). The two cannot be one type, since one names a block and the
//! other an element, but they read the same.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{top, EditError};
use crate::element::{ElementId, Part};
use crate::presentation::{Container, Presentation};
use crate::slide::SlideId;

/// A place in a text of an element: before the character at `offset`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
// In TypeScript it is `SlidePosition`: a window also knows the document's `Position`, and the two
// would be written to one file.
#[ts(rename = "SlidePosition")]
#[schemars(rename = "SlidePosition")]
pub struct Position {
    /// The element.
    pub element: ElementId,
    /// Which of its texts.
    pub part: Part,
    /// The number of places (characters and atoms) before it in that text.
    pub offset: usize,
}

impl Position {
    /// A place in a paragraph of a text box or a shape.
    pub fn paragraph(element: ElementId, paragraph: usize, offset: usize) -> Position {
        Position { element, part: Part::Paragraph(paragraph), offset }
    }

    /// Whether this place comes before another of the same element, or is the same: in
    /// one text by their offsets, across paragraphs by the paragraphs. Places in texts
    /// that are not in an order (two cells) give `None`.
    fn not_after(&self, other: &Position) -> Option<bool> {
        if self.part == other.part {
            return Some(self.offset <= other.offset);
        }
        match (&self.part, &other.part) {
            (Part::Paragraph(one), Part::Paragraph(two)) => Some(one < two),
            _ => None,
        }
    }
}

/// What is selected in a window: what most commands act on.
///
/// The variants are adjacently tagged for JSON, as every enumeration that travels:
/// `{"type": "Slides", "value": [3, 4]}`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
// In TypeScript it is `SlideSelection`: a window also knows the selection of a document's session, and the two
// would be written to one file.
#[ts(rename = "SlideSelection")]
#[schemars(rename = "SlideSelection")]
pub enum Selection {
    /// Nothing: no slide is shown.
    #[default]
    Nothing,
    /// Slides, in the sorter: one or several, in the order they were chosen.
    Slides(Vec<SlideId>),
    /// Elements of one slide (or of a layout, a theme, a group being edited). The list may
    /// be empty: the slide is shown, and nothing on it is chosen; new elements go there.
    Elements {
        /// Where the elements are.
        container: Container,
        /// The elements chosen, in the order they were chosen.
        elements: Vec<ElementId>,
    },
    /// A caret, or a stretch of text, in an element: from one place to another, in either
    /// order. Both are in the same element: in the same text, or in two paragraphs of a
    /// text box or a shape. A caret is a stretch that starts where it ends.
    Text {
        /// Where the selection started (the anchor).
        from: Position,
        /// Where it ends (where the caret is drawn).
        to: Position,
    },
}

impl Selection {
    /// A caret at a place.
    pub fn caret(at: Position) -> Selection {
        Selection::Text { from: at.clone(), to: at }
    }

    /// A slide or another container shown with nothing on it chosen.
    pub fn on(container: Container) -> Selection {
        Selection::Elements { container, elements: Vec::new() }
    }

    /// Elements chosen in a container.
    pub fn elements(container: Container, elements: Vec<ElementId>) -> Selection {
        Selection::Elements { container, elements }
    }

    /// The elements the selection is about: those chosen, or the one the caret is in.
    pub fn element_ids(&self) -> Vec<ElementId> {
        match self {
            Selection::Elements { elements, .. } => elements.clone(),
            Selection::Text { from, .. } => vec![from.element],
            Selection::Nothing | Selection::Slides(_) => Vec::new(),
        }
    }

    /// The slides the selection is about: those chosen in the sorter, or the slide shown.
    /// A selection in a layout or a theme is about no slide.
    pub fn slides(&self, presentation: &Presentation) -> Vec<SlideId> {
        if let Selection::Slides(slides) = self {
            return slides.clone();
        }
        match self.container(presentation) {
            Some(Container::Slide(slide)) => vec![slide],
            _ => Vec::new(),
        }
    }

    /// Where new elements go: the slide (or layout, or theme) shown, at its top level;
    /// the first slide chosen in the sorter; `None` when nothing is shown.
    pub fn container(&self, presentation: &Presentation) -> Option<Container> {
        match self {
            Selection::Nothing => None,
            Selection::Slides(slides) => slides.first().map(|slide| Container::Slide(*slide)),
            Selection::Elements { container, .. } => Some(top(presentation, container)),
            Selection::Text { from, .. } => {
                let (container, _) = presentation.locate(from.element)?;
                Some(top(presentation, &container))
            }
        }
    }

    /// The two ends of a selection in a text, the first first.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when the selection is not in a text, or its ends are in two
    /// elements or in texts that are not in an order (two cells).
    pub fn text_range(&self) -> Result<(Position, Position), EditError> {
        let Selection::Text { from, to } = self else {
            return Err(EditError::Unfit(
                "Place the cursor in a text \
         first.",
            ));
        };
        if from.element != to.element {
            return Err(EditError::Unfit("Select text in a single element."));
        }
        match from.not_after(to) {
            Some(true) => Ok((from.clone(), to.clone())),
            Some(false) => Ok((to.clone(), from.clone())),
            None => Err(EditError::Unfit("Select text in a single cell or caption, or across paragraphs.")),
        }
    }

    /// The selection with what no longer exists taken out: slides and elements that are
    /// gone, a caret in a text that is gone or shorter (it goes to the element, chosen).
    /// What is left of nothing is [`Selection::Nothing`].
    pub fn kept(&self, presentation: &Presentation) -> Selection {
        match self {
            Selection::Nothing => Selection::Nothing,
            Selection::Slides(slides) => {
                let kept: Vec<SlideId> =
                    slides.iter().copied().filter(|id| presentation.slide(*id).is_some()).collect();
                if kept.is_empty() {
                    Selection::Nothing
                } else {
                    Selection::Slides(kept)
                }
            }
            Selection::Elements { container, elements } => {
                if presentation.elements(container).is_none() {
                    return Selection::Nothing;
                }
                let inside = |id: &ElementId| presentation.locate(*id).is_some_and(|(own, _)| &own == container);
                Selection::Elements {
                    container: container.clone(),
                    elements: elements.iter().copied().filter(inside).collect(),
                }
            }
            Selection::Text { from, to } => {
                if fits(presentation, from) && fits(presentation, to) {
                    return self.clone();
                }
                match presentation.locate(from.element) {
                    Some((container, _)) => Selection::Elements { container, elements: vec![from.element] },
                    None => Selection::Nothing,
                }
            }
        }
    }
}

/// Whether a place is in a text that exists and is long enough, or where the first one of a blank
/// shape will be.
fn fits(presentation: &Presentation, at: &Position) -> bool {
    let Some(element) = presentation.element(at.element) else { return false };
    match element.kind.text(&at.part) {
        Some(text) => at.offset <= text.len(),
        None => element.kind.is_blank() && at.part == Part::Paragraph(0) && at.offset == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_of_a_stretch_come_in_order() {
        let element = ElementId(1);
        let later = Position::paragraph(element, 1, 0);
        let earlier = Position::paragraph(element, 0, 5);
        let selection = Selection::Text { from: later.clone(), to: earlier.clone() };
        assert_eq!(selection.text_range(), Ok((earlier, later)));
        let cell = Position { element, part: Part::Cell { row: 0, column: 0 }, offset: 0 };
        let across = Selection::Text { from: cell, to: Position::paragraph(element, 0, 0) };
        assert!(across.text_range().is_err());
    }
}
