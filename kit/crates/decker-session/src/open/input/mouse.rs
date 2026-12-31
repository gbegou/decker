//! What the mouse does.

use decker_doc::{Part, Position, Stop};
use decker_typeset::TITLE_BLOCK;
use serde::Serialize;
use ts_rs::TS;

use super::{word_at, Selection, NEAR_A_LINE};
use crate::open::OpenDocument;

/// What of the title block is at a point of the pages. The layout decides where it prints and in
/// what form, so it is not written there: the window has a field for each of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub enum TitlePart {
    /// The title.
    Title,
    /// The authors, with their institutions, and the date.
    Authors,
    /// The abstract.
    Summary,
    /// The keywords, under the abstract.
    Keywords,
}

impl OpenDocument {
    /// A press of the mouse at a point of a page. Never changes the document.
    pub(super) fn click(&mut self, page: usize, x: f64, y: f64, extend: bool, count: u8) -> bool {
        self.title_part = self.title_part_at(page, x, y);
        if self.title_part.is_some() {
            // The caret stays where it was: it cannot go in the title block.
            return false;
        }
        let Some(target) = self.target(page, x, y) else { return false };
        self.selection = match (target, count) {
            (Stop::On(block), _) => Selection::Block(block),
            (Stop::At(position), 2) => word_at(&self.document, &position),
            (Stop::At(position), 3..) => Selection::Text {
                anchor: self.document.text_edge(&position, true),
                focus: self.document.text_edge(&position, false),
            },
            (stop, _) => self.moved_to(stop, extend),
        };
        false
    }

    /// The mouse moved with its button held: the selection follows it.
    pub(super) fn drag(&mut self, page: usize, x: f64, y: f64) -> bool {
        let hit = self.view.geometry().and_then(|geometry| geometry.hit(page, x, y));
        if let (Some(position), Selection::Text { .. }) = (hit, &self.selection) {
            self.selection = self.moved_to(Stop::At(position), true);
        }
        false
    }

    /// The part of the title block at a point of a page; `None` when the point is in the text, or
    /// when nothing of a title block is printed.
    fn title_part_at(&self, page: usize, x: f64, y: f64) -> Option<TitlePart> {
        let geometry = self.view.geometry()?;
        let meta = &self.document.meta;
        let titled = !meta.title.is_empty() || !meta.authors.is_empty() || !meta.summary.is_empty();
        if page != 0 || !titled {
            return None;
        }
        let nearest = geometry.hit(page, x, y);
        // Whether what is drawn of a text is all above the point, or all under it.
        let beyond = |part: Part, above: bool| {
            let text = geometry.texts().iter().find(|text| text.block == TITLE_BLOCK && text.part == part);
            let mut spots = text.into_iter().flat_map(|text| text.spots.iter().flatten()).peekable();
            spots.peek().is_some()
                && spots.all(|spot| {
                    spot.page > page || if above { spot.bottom + NEAR_A_LINE < y } else { spot.top - NEAR_A_LINE > y }
                })
        };
        if let Some(Position { block: TITLE_BLOCK, part, .. }) = nearest {
            // Near a text of the block: in it, or in what is printed with no place of its own.
            return Some(match part {
                Part::Body if beyond(Part::Body, true) && !meta.authors.is_empty() => TitlePart::Authors,
                Part::Body => TitlePart::Title,
                _ if beyond(Part::Caption, false) && !meta.authors.is_empty() => TitlePart::Authors,
                _ if beyond(Part::Caption, true) && !meta.keywords.is_empty() => TitlePart::Keywords,
                _ => TitlePart::Summary,
            });
        }
        // Nearest to the first line of the text, but above all of it: the last line of the title
        // block, or the space under it.
        let over = |spot: &decker_typeset::Spot| spot.page == 0 && spot.top - NEAR_A_LINE <= y;
        let texts = geometry.texts().iter().filter(|text| text.block != TITLE_BLOCK);
        let in_text = texts.flat_map(|text| text.spots.iter().chain([&text.anchor]).flatten()).any(over);
        if in_text || geometry.block_at(page, x, y).is_some() {
            return None;
        }
        Some(match (meta.summary.is_empty(), meta.authors.is_empty()) {
            (false, _) if !meta.keywords.is_empty() => TitlePart::Keywords,
            (false, _) => TitlePart::Summary,
            (true, false) => TitlePart::Authors,
            (true, true) => TitlePart::Title,
        })
    }

    /// What is at a point of a page: a place in a text when the point is on or near a
    /// line of it, else the block drawn there (a picture, an equation), else the
    /// nearest text.
    fn target(&self, page: usize, x: f64, y: f64) -> Option<Stop> {
        let geometry = self.view.geometry()?;
        let nearest: Option<Position> = geometry.hit(page, x, y);
        let on_its_line = nearest
            .as_ref()
            .and_then(|position| geometry.caret(position))
            .is_some_and(|caret| caret.page == page && y >= caret.top - NEAR_A_LINE && y <= caret.bottom + NEAR_A_LINE);
        if !on_its_line {
            if let Some(block) = geometry.block_at(page, x, y) {
                // A block with text of its own under the point, away from its lines:
                // the point is on its picture, or between the rows of its table. A
                // paragraph is never selected as a whole by a click: the caret goes in.
                let texts = self.document.block(block).map(|found| found.kind.parts().len());
                let nearest_is_inside = nearest.as_ref().is_some_and(|position| position.block == block);
                if texts == Some(0) || !nearest_is_inside || self.is_figure(block) {
                    return Some(Stop::On(block));
                }
            }
        }
        // Under all there is on the page, the caret goes to the end of the last line.
        if let Some(at) = nearest.as_ref().filter(|_| !on_its_line && geometry.is_under_all(page, y)) {
            let offset = geometry.line(at).map_or(at.offset, |(_, end)| end);
            return Some(Stop::At(Position { offset, ..at.clone() }));
        }
        nearest.map(Stop::At)
    }

    /// Whether a block is a figure: the one kind that has both text (its caption) and
    /// something else to click on (its pictures).
    fn is_figure(&self, block: decker_doc::BlockId) -> bool {
        self.document.block(block).is_some_and(|found| matches!(found.kind, decker_doc::BlockKind::Figure(_)))
    }
}
