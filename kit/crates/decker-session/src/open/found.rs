//! Where found words are on the pages: the find bar marks every one of them, not only the one
//! the person is at.

use decker_doc::edit::Query;
use decker_typeset::Spot;

use super::OpenDocument;

impl OpenDocument {
    /// The boxes of the finds of `query` that are drawn on the pages `first` to `last` (both
    /// included), one for each line a find runs over. Empty while the pages are not typeset.
    pub fn found_boxes(&self, query: &Query, first: usize, last: usize) -> Vec<Spot> {
        let Some(geometry) = self.view.geometry() else { return Vec::new() };
        let spans = self.document.find(query).into_iter();
        spans
            .flat_map(|span| geometry.stretch(span.block, &span.part, span.start, span.end))
            .filter(|spot: &Spot| (first..=last).contains(&spot.page))
            .collect()
    }
}
