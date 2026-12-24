//! Bringing together two documents that were written from the same one.
//!
//! Two people start from the same version of a document (the *base*). Each changes
//! their copy: *ours* is the copy open here, *theirs* the one received. [`merge`] gives
//! our document with their changes made in it.
//!
//! It is not shown as such. The caller compares it with ours ([`diff`](super::diff)):
//! everything they changed then appears as tracked changes under their name, which the
//! person accepts or rejects. Rejecting all of them gives ours back.
//!
//! # How
//!
//! This is the classic "three-way merge", done on blocks rather than on lines of text:
//!
//! 1. The blocks that are exactly the same in the three documents are found. They cut
//!    the documents into stretches where something changed.
//! 2. In a stretch that only one side changed, that side's blocks are taken.
//! 3. In a stretch both changed, the blocks are looked at again more loosely: a
//!    paragraph that kept most of its words is the same paragraph, edited. For each
//!    such block: edited by one side, that side's is taken; edited by both, it is a
//!    **conflict** and theirs is taken (the comparison with ours then shows the two
//!    wordings as a change to accept or reject).
//! 4. Blocks both added at the same place are all kept, ours first.

use super::{align, alike, Step};
use crate::block::Block;
use crate::document::Document;
use crate::meta::Metadata;
use crate::operation::Operation;

/// What [`merge`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    /// Our document with their changes made in it.
    pub document: Document,
    /// How many places both sides changed in different ways. Their wording was taken
    /// there.
    pub conflicts: usize,
}

/// How strictly blocks are matched.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    /// The same content and the same attributes.
    Exact,
    /// The same block, perhaps edited (see `alike` in `diff/mod.rs`).
    Alike,
}

/// Our document with the changes they made since `base`.
///
/// ```
/// use decker_doc::{merge, BlockKind, Document, Paragraph};
/// use decker_text::Text;
///
/// let document = |words: &[&str]| {
///     let mut document = Document::new();
///     for words in words {
///         document.push(BlockKind::Paragraph(Paragraph { text: Text::plain(words) }));
///     }
///     document
/// };
/// let base = document(&["One.", "Two.", "Three."]);
/// let ours = document(&["One, edited here.", "Two.", "Three."]);
/// let theirs = document(&["One.", "Two.", "Three, edited there."]);
///
/// let merged = merge(&base, &ours, &theirs);
/// assert_eq!(merged.conflicts, 0);
/// assert_eq!(merged.document.blocks().len(), 3);
/// assert_eq!(merged.document.blocks()[0].kind, ours.blocks()[0].kind);
/// assert_eq!(merged.document.blocks()[2].kind, theirs.blocks()[2].kind);
/// ```
///
/// Each field of the title block, and the layout, is theirs if they changed it, ours otherwise.
pub fn merge(base: &Document, ours: &Document, theirs: &Document) -> Merged {
    // `iter().collect()` makes a list of references to the blocks: the functions below
    // pick among them without copying any.
    let (b, o, t): (Vec<&Block>, Vec<&Block>, Vec<&Block>) =
        (base.blocks().iter().collect(), ours.blocks().iter().collect(), theirs.blocks().iter().collect());
    let mut conflicts = 0;
    let blocks = three_way(&b, &o, &t, Level::Exact, &mut conflicts);

    let mut document = Document::new();
    document.meta = title_block(&base.meta, &ours.meta, &theirs.meta);
    document.layout = if theirs.layout == base.layout { ours.layout.clone() } else { theirs.layout.clone() };
    for block in blocks {
        document.insert(usize::MAX, block.attrs.clone(), block.kind.clone());
    }
    // Our comments, and those of theirs we do not have.
    let known = |id| ours.comments.iter().any(|comment| comment.id == id);
    let new = theirs.comments.iter().filter(|comment| !known(comment.id));
    for comment in ours.comments.iter().chain(new) {
        // Putting a comment cannot fail.
        let _ = document.apply(Operation::PutComment { comment: comment.clone() });
    }
    Merged { document, conflicts }
}

/// The title block, field by field. A co-author who works in Word sees neither the choices of the
/// document nor, when they are hidden, its authors: a title they correct must not take those away.
fn title_block(base: &Metadata, ours: &Metadata, theirs: &Metadata) -> Metadata {
    /// A field: theirs when it is not the one of the base.
    macro_rules! merged {
        ($($field:ident),*) => {
            Metadata { $($field: if theirs.$field == base.$field { &ours.$field } else { &theirs.$field }.clone()),* }
        };
    }
    let mut meta = merged!(
        title,
        authors,
        affiliations,
        summary,
        keywords,
        date,
        language,
        bibliography,
        track_changes,
        numbers_on_demand,
        hide_authors,
        file
    );
    // Authors point at their institutions by rank: the two lists go together.
    if theirs.authors != base.authors || theirs.affiliations != base.affiliations {
        meta.authors.clone_from(&theirs.authors);
        meta.affiliations.clone_from(&theirs.affiliations);
    }
    meta
}

/// Whether two blocks are the same block, unchanged.
fn exact(a: &Block, b: &Block) -> bool {
    a.kind == b.kind && a.attrs == b.attrs
}

/// Whether two stretches hold the same blocks, unchanged.
fn all_exact(a: &[&Block], b: &[&Block]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| exact(a, b))
}

/// For each block of `base`, the rank of the block of `other` it is matched with.
fn matched(base: &[&Block], other: &[&Block], level: Level) -> Vec<Option<usize>> {
    let same = |a: &&Block, b: &&Block| match level {
        Level::Exact => exact(a, b),
        Level::Alike => alike(a, b),
    };
    let mut ranks = vec![None; base.len()];
    for step in align(base, other, same) {
        if let Step::Same(a, b) = step {
            ranks[a] = Some(b);
        }
    }
    ranks
}

/// The blocks of the merged document for these three stretches.
fn three_way<'a>(
    base: &[&'a Block],
    ours: &[&'a Block],
    theirs: &[&'a Block],
    level: Level,
    conflicts: &mut usize,
) -> Vec<&'a Block> {
    let (in_ours, in_theirs) = (matched(base, ours, level), matched(base, theirs, level));
    let mut merged = Vec::new();
    // Where the stretch being looked at starts in each document.
    let (mut b, mut o, mut t) = (0, 0, 0);
    for at in 0..base.len() {
        // A block of the base that both still have cuts the documents in two.
        let (Some(in_o), Some(in_t)) = (in_ours[at], in_theirs[at]) else { continue };
        merged.extend(stretch(&base[b..at], &ours[o..in_o], &theirs[t..in_t], level, conflicts));
        merged.push(one(base[at], ours[in_o], theirs[in_t], conflicts));
        (b, o, t) = (at + 1, in_o + 1, in_t + 1);
    }
    merged.extend(stretch(&base[b..], &ours[o..], &theirs[t..], level, conflicts));
    merged
}

/// The merged form of one block that the three documents have.
fn one<'a>(base: &Block, ours: &'a Block, theirs: &'a Block, conflicts: &mut usize) -> &'a Block {
    if exact(theirs, base) {
        return ours;
    }
    if !exact(ours, base) && !exact(ours, theirs) {
        // Both edited it, differently.
        *conflicts += 1;
    }
    theirs
}

/// The merged form of a stretch between two blocks the three documents have.
fn stretch<'a>(
    base: &[&'a Block],
    ours: &[&'a Block],
    theirs: &[&'a Block],
    level: Level,
    conflicts: &mut usize,
) -> Vec<&'a Block> {
    if all_exact(theirs, base) {
        return ours.to_vec();
    }
    if all_exact(ours, base) || all_exact(ours, theirs) {
        return theirs.to_vec();
    }
    // Both changed something here.
    match level {
        Level::Exact => three_way(base, ours, theirs, Level::Alike, conflicts),
        // Nothing of the base is left on one side at least. With no base at all, both
        // added blocks here: all are kept.
        Level::Alike if base.is_empty() => ours.iter().chain(theirs).copied().collect(),
        Level::Alike => {
            *conflicts += 1;
            theirs.to_vec()
        }
    }
}

#[cfg(test)]
mod tests {
    use decker_text::Text;

    use super::merge;
    use crate::block::BlockKind;
    use crate::edit::{Decision, Editor, Scope, Stamp};
    use crate::{diff, Document, Paragraph};

    /// A document with these paragraphs.
    fn document(paragraphs: &[&str]) -> Document {
        let mut document = Document::new();
        for words in paragraphs {
            document.push(BlockKind::Paragraph(Paragraph { text: Text::plain(words) }));
        }
        document
    }

    #[test]
    fn a_title_corrected_in_word_does_not_take_away_what_word_does_not_show() {
        let base = document(&["One."]);
        let mut ours = base.clone();
        ours.meta.authors = vec![crate::Author { name: "Ana".into(), ..crate::Author::default() }];
        ours.meta.hide_authors = true;
        let mut theirs = base.clone();
        theirs.meta.title = Text::plain("Tides");
        let merged = merge(&base, &ours, &theirs).document.meta;
        assert_eq!(merged.title.to_plain(), "Tides");
        assert_eq!((merged.authors, merged.hide_authors), (ours.meta.authors, true));
    }

    /// The words of the paragraphs of a document.
    fn words(document: &Document) -> Vec<String> {
        let texts = document.blocks().iter().filter_map(|block| match &block.kind {
            BlockKind::Paragraph(paragraph) => Some(paragraph.text.to_plain()),
            _ => None,
        });
        texts.collect()
    }

    /// Merges and gives the words of the result, with the number of conflicts.
    fn merged(base: &[&str], ours: &[&str], theirs: &[&str]) -> (Vec<String>, usize) {
        let merged = merge(&document(base), &document(ours), &document(theirs));
        (words(&merged.document), merged.conflicts)
    }

    const BASE: [&str; 3] = ["The first paragraph of all.", "The second paragraph of all.", "The third one."];

    #[test]
    fn edits_of_neighbouring_paragraphs_are_both_kept() {
        let ours = [BASE[0], "The second paragraph of all, edited here.", BASE[2]];
        let theirs = [BASE[0], BASE[1], "The third one, edited there."];
        let (words, conflicts) = merged(&BASE, &ours, &theirs);
        assert_eq!(words, [BASE[0], ours[1], theirs[2]]);
        assert_eq!(conflicts, 0);
    }

    #[test]
    fn paragraphs_added_and_removed_on_each_side_are_followed() {
        let ours = ["Ours at the start.", BASE[0], BASE[1], BASE[2]];
        let theirs = [BASE[0], BASE[2], "Theirs at the end."];
        let (words, conflicts) = merged(&BASE, &ours, &theirs);
        assert_eq!(words, ["Ours at the start.", BASE[0], BASE[2], "Theirs at the end."]);
        assert_eq!(conflicts, 0);

        // Both add at the same place: both are kept, ours first.
        let ours = [BASE[0], "Ours in between.", BASE[1], BASE[2]];
        let theirs = [BASE[0], "Theirs in between.", BASE[1], BASE[2]];
        let (words, conflicts) = merged(&BASE, &ours, &theirs);
        assert_eq!(words, [BASE[0], "Ours in between.", "Theirs in between.", BASE[1], BASE[2]]);
        assert_eq!(conflicts, 0);
    }

    #[test]
    fn a_paragraph_both_edited_is_a_conflict_shown_as_their_change_to_ours() {
        let ours = document(&[BASE[0], "The second paragraph of all, ours.", BASE[2]]);
        let theirs = document(&[BASE[0], "The second paragraph of all, theirs.", BASE[2]]);
        let merged = merge(&document(&BASE), &ours, &theirs);
        assert_eq!(merged.conflicts, 1);
        assert_eq!(words(&merged.document)[1], "The second paragraph of all, theirs.");

        // Shown as tracked changes to ours, rejecting them all gives ours back.
        let mut shown = diff(&ours, &merged.document, &Stamp { author: "Them".into(), date: String::new() });
        Editor::new(&mut shown, Stamp::default()).decide(&Scope::All, Decision::Reject).expect("rejected");
        assert_eq!(words(&shown), words(&ours));
    }

    #[test]
    fn the_same_change_on_both_sides_is_no_conflict() {
        let both = [BASE[0], "The second paragraph of all, edited.", BASE[2]];
        let (words, conflicts) = merged(&BASE, &both, &both);
        assert_eq!(words, both);
        assert_eq!(conflicts, 0);
    }
}
