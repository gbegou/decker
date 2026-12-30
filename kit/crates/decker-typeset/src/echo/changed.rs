//! What changed between two states of a document, and whether an echo can show it.
//!
//! When there is a doubt the answer is no: without an echo the pages come a moment later, and with a
//! wrong one they would show what is not so.

use std::ops::Range;

use decker_doc::{row_length, Block, BlockKind, Document, Part};
use decker_layout::{FloatPlace, ResolvedLayout};
use decker_text::{InlineKind, Text};

/// The blocks that changed: a stretch of the document before, and the stretch that took its
/// place. Both are whole: a list is taken with all its items, a theorem with its paragraphs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Changed {
    /// The ranks of the blocks before.
    pub(super) old: Range<usize>,
    /// The ranks of the blocks now.
    pub(super) new: Range<usize>,
}

/// Where each thing that is written alone starts (see `Writer::write_blocks`): a block with
/// those that continue it, a list with all its items.
fn starts_alone(blocks: &[Block], at: usize) -> bool {
    let Some(block) = blocks.get(at) else { return true };
    if at == 0 {
        return true;
    }
    if block.attrs.continues {
        return false;
    }
    if row_length(&blocks[at - 1..]) > 1 {
        return false;
    }
    // An item goes on the list before it, or the list of the item its neighbor continues.
    let is_item = |block: &Block| matches!(block.kind, BlockKind::ListItem(_));
    let before = blocks[..at].iter().rev().find(|block| !block.attrs.continues);
    !(is_item(block) && before.is_some_and(is_item))
}

/// The stretch that changed; `None` when nothing did, or when what changed is not in the
/// blocks (the layout, the title block), which can touch every page.
pub(super) fn changed(before: &Document, now: &Document) -> Option<Changed> {
    if before.meta != now.meta || before.layout != now.layout {
        return None;
    }
    let (old, new) = (before.blocks(), now.blocks());
    let same_start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    if same_start == old.len() && same_start == new.len() {
        return None;
    }
    let shorter = old.len().min(new.len()) - same_start;
    let same_end = old.iter().rev().zip(new.iter().rev()).take(shorter).take_while(|(a, b)| a == b).count();
    // Widened to where something starts alone in both.
    let both = |at: &usize| starts_alone(old, *at) && starts_alone(new, *at);
    let mut start = (0..=same_start).rev().find(both)?;
    let kept =
        (0..=same_end).rev().find(|kept| starts_alone(old, old.len() - kept) && starts_alone(new, new.len() - kept))?;
    // A block added has nothing before it to take the place of: the one before it is taken too.
    if start == old.len() - kept || start == new.len() - kept {
        start = (0..start).rev().find(both)?;
    }
    Some(Changed { old: start..old.len() - kept, new: start..new.len() - kept })
}

/// Whether blocks can be typeset by themselves and put on the page where they were: they are
/// printed where they stand, and nothing they hold decides of other pages.
pub(super) fn can_stand_alone(blocks: &[Block], layout: &ResolvedLayout) -> bool {
    // What is counted apart, S1, S2…, is numbered on the whole document.
    let mut open: Option<u8> = None;
    let mut is_apart = |block: &Block| {
        let depth = block.attrs.depth();
        if open.is_none_or(|open| depth <= open) {
            open = block.tags().next().is_some().then_some(depth);
        }
        open.is_some()
    };
    let is_numbered =
        |block: &Block| !matches!(block.kind, BlockKind::Paragraph(_) | BlockKind::ListItem(_) | BlockKind::Theorem(_));
    if blocks.iter().any(|block| is_apart(block) && is_numbered(block)) {
        return false;
    }
    blocks.iter().enumerate().all(|(rank, block)| {
        let kind = match &block.kind {
            // Another space moves the question it is kept with.
            BlockKind::Answer(_) | BlockKind::PageBreak | BlockKind::Listing(_) | BlockKind::Raw(_) => false,
            // A chapter starts a page: only as the first thing is it where it was.
            BlockKind::Heading(heading) => {
                !heading.appendix && (rank == 0 || !layout.headings.chapters || heading.level > 1)
            }
            // A drawing is typeset before the document, by itself.
            BlockKind::Figure(figure) => !figure.pictures.iter().any(decker_doc::Picture::is_drawing),
            _ => true,
        };
        let place = block.attrs.place.unwrap_or(layout.floats);
        let floats = place != FloatPlace::Here && matches!(block.kind, BlockKind::Figure(_) | BlockKind::Table(_));
        kind && !floats && !block.attrs.landscape && !block.attrs.wide
    })
}

/// Whether a layout lets an echo be made: not when lines are numbered, since the numbers of
/// all that follows would be wrong.
pub(super) fn layout_allows(layout: &ResolvedLayout) -> bool {
    !layout.text.line_numbers
}

/// The texts of the notes of some blocks, in order. A note is printed at the foot of the page,
/// where an echo does not go: it is made only when they are the same.
pub(super) fn notes(blocks: &[Block]) -> Vec<&Text> {
    let mut found = Vec::new();
    for block in blocks {
        for part in block.kind.parts() {
            if let Some(text) = block.kind.text(&part).filter(|_| !matches!(part, Part::Note { .. })) {
                notes_of(text, &mut found);
            }
        }
    }
    found
}

/// Adds the notes of a text, and those inside them.
fn notes_of<'a>(text: &'a Text, found: &mut Vec<&'a Text>) {
    for inline in text.inlines() {
        if let InlineKind::Note(note) = &inline.kind {
            found.push(&note.content);
            notes_of(&note.content, found);
        }
    }
}
