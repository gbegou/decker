//! Where the person left a document, said so that the place is found again at the next opening.
//!
//! The blocks get new ids each time a document is read, and someone else may have changed the text
//! meanwhile. So a place is said by its section, and how far in it the caret was. When the section
//! is no longer there, nothing is found: a wrong place is worse than none.

use decker_doc::{BlockId, BlockKind, Part};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::input::Selection;
use super::OpenDocument;

/// A place in a document, as it is kept from one opening to the next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftAt {
    /// The title of the section.
    section: String,
    /// How many sections with the same title are before it: a thesis has many "Results".
    same_before: usize,
    /// How many blocks after its heading the caret was.
    after: usize,
}

/// The place found again in the document as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct FoundAgain {
    /// The block where the caret was.
    pub block: BlockId,
    /// The title of its section, as plain words.
    pub section: String,
}

impl OpenDocument {
    /// The headings that have a title, with their ranks among the blocks.
    fn titled(&self) -> impl DoubleEndedIterator<Item = (usize, String)> + '_ {
        self.document.blocks().iter().enumerate().filter_map(|(rank, block)| {
            let BlockKind::Heading(_) = &block.kind else { return None };
            let title = block.kind.text(&Part::Body)?.to_plain().trim().to_string();
            (!title.is_empty()).then_some((rank, title))
        })
    }

    /// Where the caret is, to be kept. `None` when it was not taken anywhere (it is put on the
    /// first block at each opening, where the next one starts anyway) and before the first section,
    /// which there is no name for.
    pub fn left_at(&self) -> Option<LeftAt> {
        let block = match &self.selection {
            Selection::Nothing => return None,
            Selection::Text { focus, .. } => focus.block,
            Selection::Block(block) => *block,
        };
        let at = self.document.index_of(block).filter(|rank| *rank > 0)?;
        let before: Vec<(usize, String)> = self.titled().take_while(|(rank, _)| *rank <= at).collect();
        let ((rank, section), others) = before.split_last()?;
        let same_before = others.iter().filter(|(_, title)| title == section).count();
        Some(LeftAt { section: section.clone(), same_before, after: at - rank })
    }

    /// The place `left` as the document is now; `None` when its section is gone. In a section that
    /// became shorter, it is the end.
    pub fn found_again(&self, left: &LeftAt) -> Option<FoundAgain> {
        let mut same = self.titled().filter(|(_, title)| *title == left.section);
        let (heading, section) = same.nth(left.same_before)?;
        let blocks = self.document.blocks();
        let next = self.titled().map(|(rank, _)| rank).find(|rank| *rank > heading).unwrap_or(blocks.len());
        let block = blocks.get((heading + left.after).min(next - 1))?.id;
        Some(FoundAgain { block, section })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_doc::Position;

    /// A document with a text, in a folder that is gone when it is read.
    fn document(text: &str) -> OpenDocument {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("document.md"), text).unwrap();
        OpenDocument::open(folder.path(), "Ana").unwrap().0
    }

    /// What is kept with the caret in the block of rank `at`.
    fn left(open: &mut OpenDocument, at: usize) -> Option<LeftAt> {
        let block = open.document.blocks()[at].id;
        open.selection = Selection::caret(Position::body(block, 0));
        open.left_at()
    }

    const TWO: &str = "Before.\n\n# Tank\n\n## Results\n\nOne.\n\n# Flume\n\n## Results\n\nTwo.\n\nThree.\n";

    #[test]
    fn a_place_is_found_again_by_its_section_and_how_far_in_it() {
        let mut open = document(TWO);
        assert_eq!(open.left_at(), None, "nobody went anywhere");
        assert_eq!(left(&mut open, 0), None, "the start");
        let place = left(&mut open, 7).unwrap();
        // Someone else wrote a paragraph before: the second "Results" is still the one.
        let later = document(&TWO.replace("One.", "One.\n\nAnd a half."));
        let found = later.found_again(&place).unwrap();
        assert_eq!((found.section.as_str(), found.block), ("Results", later.document.blocks()[8].id));
    }

    #[test]
    fn a_shorter_section_gives_its_end_and_a_section_gone_nothing() {
        let mut open = document(TWO);
        let place = left(&mut open, 7).unwrap();
        let shorter = document(&TWO.replace("\n\nThree.", "\n\n# End\n\nLast."));
        assert_eq!(shorter.found_again(&place).unwrap().block, shorter.document.blocks()[6].id);
        assert_eq!(document(&TWO.replacen("## Results\n\nTwo", "## Findings\n\nTwo", 1)).found_again(&place), None);
        assert_eq!(document("Nothing.\n").found_again(&place), None);
    }

    #[test]
    fn before_the_first_section_there_is_no_name_to_give() {
        let mut open = document("One.\n\nTwo.\n\n# Tank\n");
        assert_eq!(left(&mut open, 1), None);
        assert!(left(&mut open, 2).is_some());
        // Where each opening puts the caret: whoever only had a look keeps the place of the day before.
        let mut open = document("# Tank\n\nDeep.\n");
        assert_eq!(left(&mut open, 0), None);
        assert!(left(&mut open, 1).is_some());
    }
}
