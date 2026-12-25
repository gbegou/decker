//! How many lines are numbered before a place of the pages: where the numbers of the lines of a
//! chapter open alone start (`write/chapter.rs`).
//!
//! Typst gives no counter of these to a document. Each number it prints steps one, though, and the
//! step is in the page beside the number: they are counted there.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `layout_line_number` of `typst-layout`, which
//! puts an update of the counter of `ParLineMarker` in front of each number.*

use typst::foundations::{Content, IntoValue, NativeElement, Selector, Value};
use typst::introspection::{CounterUpdateElem, Tag};
use typst::layout::{Frame, FrameItem, Point};
use typst::model::ParLineMarker;

use crate::engine::Compiled;
use crate::geometry::Spot;

/// Whether an element steps the counter of `marker`.
fn is_step(element: &Content, marker: &Value) -> bool {
    element.elem() == CounterUpdateElem::ELEM && element.field_by_name("key").as_ref() == Ok(marker)
}

/// The places of the numbers of lines in a frame that is at `from` on its page.
fn numbers(frame: &Frame, from: Point, marker: &Value, found: &mut Vec<Point>) {
    for (position, item) in frame.items() {
        let here = from + *position;
        match item {
            FrameItem::Group(group) => {
                let inside = here + Point::new(group.transform.tx, group.transform.ty);
                numbers(&group.frame, inside, marker, found);
            }
            FrameItem::Tag(Tag::Start(element, _)) if is_step(element, marker) => found.push(here),
            _ => {}
        }
    }
}

impl Compiled {
    /// How many lines have a number before `spot`, on pages of `columns` columns; before its page, when
    /// `columns` is `None`: a chapter that starts a page has a line above its title, "Chapter 2".
    pub fn lines_before(&self, spot: &Spot, columns: Option<usize>) -> usize {
        let marker = Selector::Elem(ParLineMarker::ELEM, None).into_value();
        let mut before = 0;
        for (rank, page) in self.document.pages.iter().enumerate().take(spot.page + 1) {
            let mut found = Vec::new();
            numbers(&page.frame, Point::zero(), &marker, &mut found);
            if rank < spot.page {
                before += found.len();
                continue;
            }
            // On the page itself, those of the columns before, and those above.
            let Some(columns) = columns else { break };
            let width = page.frame.width().to_pt() / columns.max(1) as f64;
            let column = |x: f64| (x / width).floor();
            let own = column(spot.left);
            let is_before = |at: &&Point| {
                let (x, y) = (column(at.x.to_pt()), at.y.to_pt());
                x < own || x <= own && y < spot.top
            };
            before += found.iter().filter(is_before).count();
        }
        before
    }
}
