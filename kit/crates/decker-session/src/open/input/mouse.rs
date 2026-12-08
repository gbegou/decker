//! What the mouse does.

use decker_doc::{Position, Stop};

use super::{word_at, Selection, NEAR_A_LINE};
use crate::open::OpenDocument;

impl OpenDocument {
    /// A press of the mouse at a point of a page. Never changes the document.
    pub(super) fn click(&mut self, page: usize, x: f64, y: f64, extend: bool, count: u8) -> bool {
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
        nearest.map(Stop::At)
    }

    /// Whether a block is a figure: the one kind that has both text (its caption) and
    /// something else to click on (its pictures).
    fn is_figure(&self, block: decker_doc::BlockId) -> bool {
        self.document.block(block).is_some_and(|found| matches!(found.kind, decker_doc::BlockKind::Figure(_)))
    }
}
