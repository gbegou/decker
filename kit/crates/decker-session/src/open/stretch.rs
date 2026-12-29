//! The few pages of a long document that are shown while the whole is being typeset for the first
//! time.
//!
//! A thesis takes seconds to open. Its first pages are there at once: a **stretch** of the document,
//! some three pages, is typeset by itself ([`OpenDocument::preview`]). When the person goes
//! elsewhere before the rest has come (a click in the outline, a search), the stretch around that
//! place takes its place ([`OpenDocument::preview_there`]). It can be typed in as any page.
//!
//! What is not at the start of the document is typeset as a chapter open alone is
//! ([`ChapterAlone`]): with the numbers and the references it has in the whole. Only the numbers of
//! its pages are not known yet, and count from 1.

use std::ops::RangeInclusive;
use std::sync::Arc;

use decker_doc::{Block, BlockId, BlockKind, Document};
use decker_typeset::{typeset, ChapterAlone, ChapterPlaces, Engine, Options};

use super::pages::EchoDelta;
use super::OpenDocument;
use crate::companions::read_template;
use crate::view::{page, PageView};
use crate::whole::{Before, Job, Whole};
use crate::Selection;

/// How much of a long document is typeset first, in letters: some three pages.
const FIRST: usize = 9000;

/// What a figure, a table or a formula counts for in [`FIRST`]: the letters that would take as
/// much room.
const TALL: usize = 600;

/// The most letters of its section that are shown before the place the person goes to: a page. After
/// more, the stretch starts at the place itself.
const BEFORE: usize = 3000;

impl OpenDocument {
    /// The first pages of a long document that was never typeset; `None` when it is short, or
    /// they cannot be shown alone.
    pub(crate) fn preview(&mut self, engine: &Engine) -> Option<EchoDelta> {
        if self.view.state().is_some() {
            return None;
        }
        let start = first_blocks(&self.document)?;
        // The person may have gone somewhere already.
        let there = self.gone_to().and_then(|block| self.document.index_of(block));
        let there = there.filter(|there| !start.contains(there));
        self.show_stretch(engine, there.map_or(start, |there| around(self.document.blocks(), there)))
    }

    /// Whether the person went to a place that is not on the pages there are, which are those of a
    /// stretch only.
    pub(crate) fn is_elsewhere(&self) -> bool {
        self.view.stretch().is_some() && self.gone_to().is_some_and(|block| !self.view.has(block))
    }

    /// The pages around the place the person went to; `None` when they cannot be shown alone.
    pub(crate) fn preview_there(&mut self, engine: &Engine) -> Option<EchoDelta> {
        let there = self.document.index_of(self.gone_to()?)?;
        self.show_stretch(engine, around(self.document.blocks(), there))
    }

    /// The block the caret is in, or that is selected.
    fn gone_to(&self) -> Option<BlockId> {
        match &self.selection {
            Selection::Nothing => None,
            Selection::Block(block) => Some(*block),
            Selection::Text { focus, .. } => Some(focus.block),
        }
    }

    /// A page of the document with a change proposed for its layout made to it: of the first pages, the first that
    /// looks different, else the first. `None` when there is no such change, or it no longer applies.
    ///
    /// # Errors
    ///
    /// A sentence, when Typst refuses the pages.
    pub fn proposed_layout_page(&self, engine: &Engine, proposal: u64) -> Result<Option<PageView>, String> {
        let Some(proposal) = self.document.proposals.iter().find(|one| one.id == proposal) else { return Ok(None) };
        let Ok(layout) = proposal.over(&self.document.layout) else { return Ok(None) };
        let blocks = self.document.blocks();
        let shown = first_blocks(&self.document).and_then(|ranks| blocks.get(ranks)).unwrap_or(blocks);
        let now = self.document.excerpt(shown);
        let mut then = now.clone();
        then.layout = layout;
        let files = self.files();
        let pages = |document: &Document| {
            let language = &document.meta.language;
            let named = decker_layout::resolve(&document.layout, language).typst_template;
            let template = read_template(&self.folder, &named).filter(|_| !named.is_empty());
            let options = Options { template, ..self.companions.options_for(document) };
            typeset(engine, document, &files, &options).map(|done| done.compiled).map_err(|error| error.to_string())
        };
        let (now, then) = (pages(&now)?, pages(&then)?);
        let other = (0..then.page_count()).find(|page| now.page_fingerprint(*page) != then.page_fingerprint(*page));
        Ok(page(&then, other.unwrap_or(0)))
    }

    /// Typesets a stretch of the document, given by the ranks of its blocks, and shows it.
    fn show_stretch(&mut self, engine: &Engine, ranks: RangeInclusive<usize>) -> Option<EchoDelta> {
        let blocks = self.document.blocks();
        let ends = (blocks.get(*ranks.start())?.id, blocks.get(*ranks.end())?.id);
        let (files, options) = self.sources();
        // On the thread of the session: nothing is waited for.
        let files = files.in_a_hurry();
        let (document, options) = self.cut_stretch(ends, options)?;
        let before = Before { ground: None, ..self.view.before() };
        let laid = Job { number: 0, state: self.state(), document, files, options, before };
        let Whole { laid: Some(mut laid), is_to_wait: false, .. } = laid.run(engine) else { return None };
        // The last page is not full: more comes on it with the rest of the document.
        if laid.prints.len() > 1 {
            laid.prints.pop();
        }
        self.view.open_with(laid, self.revision, ends);
        Some(self.echoed())
    }

    /// The document from one block to another, both in it, and what the typesetter is told for it: `options` are
    /// those of the whole. `None` when a block is no longer there.
    pub(super) fn cut_stretch(&self, ends: (BlockId, BlockId), options: Options) -> Option<(Document, Options)> {
        let blocks = self.document.blocks();
        let (first, last) = (self.document.index_of(ends.0)?, self.document.index_of(ends.1)?);
        let stretch = self.document.excerpt(blocks.get(first..=last)?);
        if first == 0 {
            return Some((stretch, options));
        }
        // The document may be a chapter open alone itself.
        let others = self.others();
        let before: Vec<Block> = others.before.iter().chain(&blocks[..first]).cloned().collect();
        let after: Vec<Block> = blocks[last + 1..].iter().chain(others.after).cloned().collect();
        let alone = Arc::new(ChapterAlone::new(&before, &stretch, &after, ChapterPlaces::default()));
        Some((stretch, Options { alone: Some(alone), held: None, ..options }))
    }
}

/// How much room a block takes, in letters.
fn size(block: &Block) -> usize {
    let texts = block.kind.parts().into_iter().filter_map(|part| block.kind.text(&part).map(decker_text::Text::len));
    let letters: usize = texts.sum();
    match block.kind {
        BlockKind::Paragraph(_) | BlockKind::Heading(_) | BlockKind::ListItem(_) => letters + 80,
        _ => letters + TALL,
    }
}

/// The rank of the block with which [`FIRST`] is reached from the block `first`; `None` when the document ends before.
fn full(blocks: &[Block], first: usize) -> Option<usize> {
    let mut room = FIRST;
    let last = blocks[first..].iter().position(|block| {
        room = room.saturating_sub(size(block));
        room == 0
    })?;
    Some(first + last)
}

/// The ranks of the blocks to typeset first; `None` when the document is not much longer.
fn first_blocks(document: &Document) -> Option<RangeInclusive<usize>> {
    let blocks = document.blocks();
    let last = full(blocks, 0)?;
    let left: usize = blocks[last + 1..].iter().map(size).sum();
    (left > FIRST).then_some(0..=last)
}

/// The ranks of the blocks to typeset around one: from the heading before it, when that is not far.
fn around(blocks: &[Block], there: usize) -> RangeInclusive<usize> {
    let mut room = BEFORE;
    let near = (0..=there).rev().take_while(|rank| {
        room = room.saturating_sub(if *rank == there { 0 } else { size(&blocks[*rank]) });
        room > 0
    });
    let heading = near.into_iter().find(|rank| matches!(blocks[*rank].kind, BlockKind::Heading(_)));
    let first = heading.unwrap_or_else(|| {
        // Not in the middle of a paragraph that a formula cuts.
        (0..=there).rev().find(|rank| !blocks[*rank].attrs.continues).unwrap_or(there)
    });
    first..=full(blocks, first).unwrap_or(blocks.len() - 1).max(there)
}

#[cfg(test)]
mod tests {
    use decker_doc::format::read;

    use super::*;

    #[test]
    fn a_stretch_starts_at_the_heading_when_it_is_near_and_holds_the_place() {
        let long = "word ".repeat(700);
        let text = format!("# One\n\nNear.\n\n{long}\n\nFar, before\n\n$$ a = b $$\n\n{long}\n\n{long}\n\n{long}\n");
        let document = read(&text, &Default::default()).expect("a document");
        let blocks = document.blocks();
        assert_eq!(around(blocks, 0), 0..=6);
        assert_eq!(around(blocks, 1), 0..=6, "from the heading");
        assert_eq!(*around(blocks, 3).start(), 3, "the heading is more than a page before");
        assert_eq!(around(blocks, 7), 7..=7, "to the end");
    }

    /// A document of twelve chapters of a page or two, open and never typeset.
    fn long() -> (OpenDocument, tempfile::TempDir) {
        let place = tempfile::tempdir().expect("a folder");
        let words = "The waves of the tank are measured. ".repeat(60);
        let chapter = |n| {
            format!("# Part {n} {{#sec:s{n}}}\n\nAfter @sec:s2, before @sec:s12.\n\n$$ a = b $$ {{#eq:e{n}}}\n\n{words}\n\n{words}\n\n")
        };
        let text: String = (1..=12).map(chapter).collect();
        std::fs::write(place.path().join("document.md"), text).expect("written");
        (OpenDocument::open(place.path(), "Ana").expect("opens").0, place)
    }

    /// Puts the caret in the text after the title of a part, and gives its block.
    fn go(open: &mut OpenDocument, part: usize) -> BlockId {
        let label = format!("sec:s{part}");
        let blocks = open.document.blocks();
        let title = blocks.iter().position(|block| block.attrs.label.as_ref() == Some(&label)).expect("there");
        let block = blocks[title + 1].id;
        let at = decker_doc::Position { block, part: decker_doc::Part::Body, offset: 0 };
        open.input(crate::Input::Select(Selection::caret(at))).expect("selected");
        block
    }

    /// The text of the first page there is.
    fn first_page(open: &OpenDocument) -> String {
        open.view.compiled().and_then(|compiled| compiled.page_text(0)).expect("a page")
    }

    #[test]
    fn the_pages_of_the_place_the_person_goes_to_have_the_numbers_of_the_whole() {
        let engine = Engine::new();
        let (mut open, _place) = long();
        open.preview(&engine).expect("the first pages");
        go(&mut open, 1);
        assert!(!open.is_elsewhere(), "it is on the first pages");
        let block = go(&mut open, 9);
        assert!(open.is_elsewhere() && open.shown().caret.is_none());

        let echo = open.preview_there(&engine).expect("the pages there");
        assert!(!open.is_elsewhere() && !open.is_settled() && open.shown().caret.is_some());
        assert!(echo.page_count < 5 && echo.pages.len() == echo.page_count, "{} pages", echo.page_count);
        let page = first_page(&open);
        assert!(page.contains("9 Part 9") && page.contains("After Section 2, before Section 12."), "{page}");
        assert!(page.contains("(9)"), "{page}");

        // It can be typed in.
        open.input(crate::Input::Type("So ".into())).expect("typed");
        let echo = open.echo(&engine).expect("shown at once");
        assert_eq!((echo.revision, echo.patches.len()), (1, 1));

        let whole = open.job().run(&engine);
        assert!(open.take(whole) && open.is_settled() && open.view.has(block) && !open.is_elsewhere());
        assert!(open.view.page_count() > 12);
        assert!(first_page(&open).contains("1 Part 1"));
    }

    #[test]
    fn someone_who_is_elsewhere_already_gets_the_pages_there_first() {
        let engine = Engine::new();
        let (mut open, _place) = long();
        go(&mut open, 9);
        open.preview(&engine).expect("the pages there");
        assert!(open.shown().caret.is_some() && first_page(&open).contains("9 Part 9"));
    }
}
