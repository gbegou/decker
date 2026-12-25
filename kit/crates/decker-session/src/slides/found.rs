//! Where found words are on the slides: the find bar marks every one of them, not only the one the
//! person is at.

use decker_doc::edit::Query;
use decker_slides::SlideId;

use super::spell::SlideSquiggle;
use super::OpenPresentation;

impl OpenPresentation {
    /// The finds of `query` on the slides of rank `first` to `last` (both included), each with its
    /// boxes as those of a misspelled word are. Those in the notes are given without boxes.
    pub fn found_on_slides(&mut self, query: &Query, first: usize, last: usize) -> Vec<SlideSquiggle> {
        let wanted: Vec<SlideId> = self.slides_between(first, last);
        let finds = self.presentation.find(query).into_iter().filter(|find| wanted.contains(&find.slide)).collect();
        self.drawn(finds)
    }
}
