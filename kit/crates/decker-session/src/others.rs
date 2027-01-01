//! What is around a chapter that is open alone: the other blocks of its document.
//!
//! They are neither shown nor changed. They are needed for what a chapter shares with the others:
//! the numbers, which go on from one to the next, and the labels, which any chapter can refer to.

use std::collections::BTreeSet;

use decker_doc::{numbers_of, Block, BlockKind, Document, Numbers};
use decker_layout::ResolvedLayout;
use decker_text::{InlineKind, Text};

/// The blocks before and after those of the open document; none when it is whole.
#[derive(Debug, Clone, Copy, Default)]
pub struct Others<'a> {
    /// Those before.
    pub before: &'a [Block],
    /// Those after.
    pub after: &'a [Block],
}

impl<'a> Others<'a> {
    /// All the blocks of the document, those of `open` in their place.
    pub(crate) fn with(self, open: &'a Document) -> impl Iterator<Item = &'a Block> + Clone {
        self.before.iter().chain(open.blocks()).chain(self.after)
    }

    /// The others only.
    fn blocks(self) -> impl Iterator<Item = &'a Block> {
        self.before.iter().chain(self.after)
    }

    /// The numbers of the whole document, of which `open` is a part.
    pub(crate) fn numbers(self, open: &'a Document, layout: &ResolvedLayout) -> Numbers {
        numbers_of(self.with(open), &open.meta, layout)
    }

    /// The labels of the others.
    pub(crate) fn labels(self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        for block in self.blocks() {
            found.extend(block.attrs.label.clone());
            if let BlockKind::Figure(figure) = &block.kind {
                found.extend(figure.pictures.iter().filter_map(|picture| picture.label.clone()));
            }
        }
        found
    }

    /// Every label of the document, those of `open` included.
    pub(crate) fn labels_with(self, open: &Document) -> BTreeSet<String> {
        let mut found = self.labels();
        found.extend(open.labels());
        found
    }

    /// Whether one of the others refers to a label.
    pub(crate) fn refer_to(self, label: &str) -> bool {
        fn refers(text: &Text, label: &str) -> bool {
            text.inlines().iter().any(|inline| match &inline.kind {
                InlineKind::Reference(reference) => reference.labels().any(|one| one == label),
                InlineKind::Note(note) => refers(&note.content, label),
                _ => false,
            })
        }
        self.blocks().any(|block| {
            let texts = block.kind.parts().into_iter().filter_map(|part| block.kind.text(&part));
            texts.into_iter().any(|text| refers(text, label))
        })
    }
}
