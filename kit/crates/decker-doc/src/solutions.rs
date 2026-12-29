//! The solutions of an exam or of a set of exercises: `::: {.solution}`, printed for the teacher and left out for
//! the students.
//!
//! The document says whether they are printed ([`Solutions`], `solutions = "show"` in the file); one export can
//! say otherwise. A solution that is hidden is not written at all, in any format: the exports start from
//! [`Document::as_printed`], which has none. The window always shows them, since that is where they are written.
//!
//! The formulas, figures and tables in a solution are numbered apart, S1, S2…: the paper and its key then number
//! everything else alike.

use std::borrow::Cow;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::{Block, BlockId, BlockKind, Theorem};
use crate::document::Document;

/// Whether the solutions are printed and exported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Solutions {
    /// They are left out of every file made of the document.
    #[default]
    Hide,
    /// They are printed where they stand.
    Show,
}

/// Says of each block whether it is in a solution, while the blocks are read one after the other.
#[derive(Debug, Clone, Copy, Default)]
pub struct InSolution {
    /// How deep the solution being read is; `None` outside one.
    depth: Option<u8>,
}

impl InSolution {
    /// Whether the next block is a solution or in one.
    pub fn next(&mut self, block: &Block) -> bool {
        let depth = block.attrs.depth();
        if self.depth.is_none_or(|open| depth <= open) {
            self.depth = block.kind.is_solution().then_some(depth);
        }
        self.depth.is_some()
    }
}

impl BlockKind {
    /// Whether it is a solution: `::: {.solution}`.
    pub fn is_solution(&self) -> bool {
        matches!(self, BlockKind::Theorem(theorem) if theorem.kind == Theorem::SOLUTION)
    }
}

/// The files of the pictures in the figures of a document.
fn pictures_of(document: &Document) -> BTreeSet<String> {
    let figures = document.blocks().iter().filter_map(|block| match &block.kind {
        BlockKind::Figure(figure) => Some(&figure.pictures),
        _ => None,
    });
    figures.flatten().map(|picture| picture.source.clone()).collect()
}

impl Document {
    /// The blocks of the solutions, with all they hold.
    ///
    /// ```
    /// use decker_doc::format::read;
    ///
    /// let text = "1. Question.\n\n    ::: {.solution}\n    One.\n\n    Two.\n    :::\n\n    More.\n";
    /// let document = read(text, &Default::default())?;
    /// assert_eq!(document.in_solutions().len(), 2);
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn in_solutions(&self) -> BTreeSet<BlockId> {
        let mut reading = InSolution::default();
        self.blocks().iter().filter(|block| reading.next(block)).map(|block| block.id).collect()
    }

    /// Whether it has solutions that its files leave out.
    pub fn hides_solutions(&self) -> bool {
        self.meta.solutions == Solutions::Hide && self.blocks().iter().any(|block| block.kind.is_solution())
    }

    /// The document as it is with its solutions shown or hidden for one file; as it says itself for `None`.
    #[must_use]
    pub fn with_solutions(&self, asked: Option<Solutions>) -> Cow<'_, Document> {
        match asked.filter(|asked| *asked != self.meta.solutions) {
            Some(solutions) => {
                let mut document = self.clone();
                document.meta.solutions = solutions;
                Cow::Owned(document)
            }
            None => Cow::Borrowed(self),
        }
    }

    /// The document as its files show it: without its solutions when it hides them, nor the comments on them.
    ///
    /// ```
    /// use decker_doc::{format::read, Solutions};
    ///
    /// let mut document = read("Question.\n\n::: {.solution}\nAnswer.\n:::\n", &Default::default())?;
    /// assert_eq!(document.as_printed().blocks().len(), 1);
    /// document.meta.solutions = Solutions::Show;
    /// assert_eq!(document.as_printed().blocks().len(), 2);
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    #[must_use]
    pub fn as_printed(&self) -> Cow<'_, Document> {
        if !self.hides_solutions() {
            return Cow::Borrowed(self);
        }
        let hidden = self.in_solutions();
        let mut printed = self.clone();
        let before = pictures_of(self);
        printed.keep_blocks(|block| !hidden.contains(&block.id));
        // Nor what the title block knows of the pictures that only a solution shows.
        let still = pictures_of(&printed);
        printed.meta.pictures.retain(|one| still.contains(&one.file) || !before.contains(&one.file));
        // What is said of a solution would tell it. A comment stays only with the words it is on.
        let shown = printed.commented();
        printed.comments.retain(|comment| shown.contains(&comment.id.0));
        // What waits for a choice may hold one too, and is for those who write the document.
        printed.proposals.clear();
        printed.differences.clear();
        Cow::Owned(printed)
    }

    /// The ids of the comments whose passage is in the title block or in the blocks.
    pub fn commented(&self) -> BTreeSet<u64> {
        let mut texts = vec![&self.meta.title, &self.meta.summary];
        for block in self.blocks() {
            texts.extend(block.kind.parts().iter().filter_map(|part| block.kind.text(part)));
        }
        texts.into_iter().flat_map(|text| text.inlines()).flat_map(|inline| inline.comments.iter().copied()).collect()
    }
}
