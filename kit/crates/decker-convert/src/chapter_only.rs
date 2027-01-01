//! One chapter of a document, to write as a file of its own with the numbers it has in the whole.
//!
//! A reference to something in another chapter leads nowhere in that file: it's written as the words it
//! prints, "Figure 2.1".

use decker_doc::{
    references_in_words, Block, BlockId, BlockKind, Diagnostic, Document, InSentence, Numbers, Piece, Place, Says,
};
use decker_layout::{resolve, Counted, ResolvedLayout};
use decker_text::{InlineKind, Reference, Text};

use crate::ConvertError;

/// A chapter cut out of its document.
pub(crate) struct ChapterOnly {
    /// The title block and the layout of the document, with the blocks of the chapter.
    pub document: Document,
    /// The numbers the blocks have in the whole document; the labels and the citations are those of the chapter.
    pub numbers: Numbers,
    /// The number the headings of each level start from.
    pub starts: [usize; 6],
    /// What the chapter alone can't say.
    pub diagnostics: Vec<Diagnostic>,
}

/// Cuts the chapter kept in `file` out of a document.
///
/// # Errors
///
/// [`ConvertError::NoChapter`] when no chapter is kept in this file.
pub(crate) fn cut(document: &Document, file: &str) -> Result<ChapterOnly, ConvertError> {
    let found = document.chapter_files().into_iter().find(|chapter| chapter.file == file && !chapter.unread);
    let Some(range) = found.map(|chapter| chapter.blocks) else {
        return Err(ConvertError::NoChapter(file.to_string()));
    };
    let layout = resolve(&document.layout, &document.meta.language);
    let mut numbers = decker_doc::numbers(document, &layout);
    let blocks = &document.blocks()[range.clone()];
    let starts = starts(&document.blocks()[..range.end], range.start, &numbers);
    let is_here = |id: BlockId| blocks.iter().any(|block| block.id == id);
    let mut diagnostics = Vec::new();
    let written: Vec<Block> = blocks
        .iter()
        .map(|block| {
            let language = block.attrs.language.as_deref().unwrap_or(&document.meta.language);
            let mut block = block.clone();
            let is_away = |label: &str| numbers.labels.get(label).is_some_and(|target| !is_here(target.block));
            // Several things under one word are all written when one is elsewhere.
            let away = |reference: &Reference| reference.labels().any(|label| is_away(label));
            for part in block.kind.parts() {
                let Some(text) = block.kind.text(&part) else { continue };
                let Some(written) = references_in_words(text, language, &numbers.labels, &layout, &away) else {
                    continue;
                };
                if says_page(text, language, &numbers, &layout, &away) {
                    let message = "The page of something in another chapter is not known: \"?\" is written.";
                    diagnostics.push(Diagnostic::warning("chapter.page", Place::Block(block.id), message));
                }
                if let Some(place) = block.kind.text_mut(&part) {
                    *place = written;
                }
            }
            block
        })
        .collect();
    numbers.labels.retain(|_, target| is_here(target.block));
    let mut cut = document.excerpt(&written);
    cut.comments.clone_from(&document.comments);
    let ids = comments_in(&cut);
    cut.comments.retain(|comment| ids.contains(&comment.id.0));
    numbers.cited = decker_doc::numbers(&cut, &layout).cited;
    Ok(ChapterOnly { document: cut, numbers, starts, diagnostics })
}

/// The comments whose passages are in these blocks.
fn comments_in(document: &Document) -> Vec<u64> {
    let mut found = Vec::new();
    for block in document.blocks() {
        for part in block.kind.parts() {
            let Some(text) = block.kind.text(&part) else { continue };
            found.extend(text.inlines().iter().flat_map(|inline| &inline.comments));
        }
    }
    found
}

/// The number the headings of each level start from, in a chapter that begins at `start`: that of its first
/// numbered heading, under those of the levels above it.
fn starts(blocks: &[Block], start: usize, numbers: &Numbers) -> [usize; 6] {
    let mut counts = [0; 6];
    let mut appendix = false;
    for (rank, block) in blocks.iter().enumerate() {
        let BlockKind::Heading(heading) = &block.kind else { continue };
        let Some(number) = numbers.blocks.get(&block.id).filter(|number| number.count > 0) else { continue };
        // The appendices count again from A.
        if number.kind == Counted::Appendix && !std::mem::replace(&mut appendix, true) {
            counts = [0; 6];
        }
        let level = usize::from(heading.level.clamp(1, 6));
        counts[level - 1] = number.count;
        counts[level..].fill(0);
        if rank >= start {
            break;
        }
    }
    // Under the first heading, each level starts from 1.
    counts.map(|count| count.max(1))
}

/// Whether one of the references that `away` finds in a text, or in its notes, says a page.
fn says_page(
    text: &Text,
    language: &str,
    numbers: &Numbers,
    layout: &ResolvedLayout,
    away: &dyn Fn(&Reference) -> bool,
) -> bool {
    let said = InSentence::of(text, language, &|label| numbers.labels.get(label), layout);
    let is_page = |piece: &Piece| matches!(piece, Piece::Place { shown: Says::Page, .. });
    let mut at = 0;
    text.inlines().iter().any(|inline| {
        let here = at;
        at += inline.len();
        match &inline.kind {
            InlineKind::Reference(reference) => away(reference) && said.pieces(here).iter().any(is_page),
            InlineKind::Note(note) => says_page(&note.content, language, numbers, layout, away),
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const THESIS: &str = "+++\n[layout.headings]\nchapters = true\n+++\n\n\
        ::: {.chapter file=\"chapters/a.md\"}\n# A {#sec:a}\n\n$$ x $$ {#eq:x}\n:::\n\n\
        ::: {.chapter file=\"chapters/b.md\"}\n# B {#sec:b}\n\n## Inside\n\nSee @eq:x of @sec:a and @sec:b.^[Or -@eq:x.]\n\n$$ y $$ {#eq:y}\n:::\n";

    #[test]
    fn a_chapter_keeps_its_numbers_and_says_what_is_elsewhere() {
        let document = decker_doc::format::read(THESIS, &[].into()).unwrap();
        let chapter = cut(&document, "chapters/b.md").unwrap();
        assert_eq!(chapter.starts, [2, 1, 1, 1, 1, 1]);
        assert_eq!(chapter.numbers.labels["eq:y"].number.text, "2");
        assert!(!chapter.numbers.labels.contains_key("eq:x"));
        let text = decker_doc::format::write_block(&chapter.document.blocks()[2]).replace('\u{a0}', " ");
        assert_eq!(text, "See Equation (1) of Chapter 1 and @sec:b.^[Or 1.]");
        assert!(matches!(cut(&document, "chapters/c.md"), Err(ConvertError::NoChapter(_))));
    }
}
