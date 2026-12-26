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

use std::borrow::Cow;

use super::{align, alike, exact, Step};
use crate::block::{Block, BlockId, BlockKind};
use crate::comment_ids::SharedIds;
use crate::document::Document;
use crate::meta::Metadata;
use crate::operation::Operation;
use crate::picture_info::PictureInfo;

/// What [`merge`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    /// Our document with their changes made in it.
    pub document: Document,
    /// How many places both sides changed in different ways. Their wording was taken
    /// there.
    pub conflicts: usize,
    /// The files of the chapters those places are in, each once: with many chapters, a number
    /// alone does not say where to look.
    pub conflict_files: Vec<String>,
}

/// The first block of a place both sides changed, in ours and in theirs. A side that removed
/// it has none.
type Conflict = (Option<BlockId>, Option<BlockId>);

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
///
/// So is the file a chapter is kept in, apart from the rest of its heading: a co-author who
/// corrects a title in Word, which knows no files, does not put the chapter back in the main one.
pub fn merge(base: &Document, ours: &Document, theirs: &Document) -> Merged {
    // Each copy numbered its comments on its own.
    let mut ids = SharedIds::default();
    let ours = &ids.of(ours);
    let (base, theirs) = (&ids.of(base), &ids.of(theirs));
    // `iter().collect()` makes a list of references to the blocks: the functions below
    // pick among them without copying any.
    let (b, o, t): (Vec<&Block>, Vec<&Block>, Vec<&Block>) =
        (base.blocks().iter().collect(), ours.blocks().iter().collect(), theirs.blocks().iter().collect());
    let mut conflicts = Vec::new();
    let blocks = three_way(&b, &o, &t, Level::Exact, &mut conflicts);

    let mut document = Document::new();
    document.meta = title_block(&base.meta, &ours.meta, &theirs.meta);
    document.layout = if theirs.layout == base.layout { ours.layout.clone() } else { theirs.layout.clone() };
    document.proposals = document.proposals_of_both(ours, theirs);
    for block in blocks {
        let block = block.into_owned();
        document.insert(usize::MAX, block.attrs, block.kind);
    }
    // Our comments, and those of theirs we do not have.
    let known = |id| ours.comments.iter().any(|comment| comment.id == id);
    let new = theirs.comments.iter().filter(|comment| !known(comment.id));
    for comment in ours.comments.iter().chain(new) {
        // Putting a comment cannot fail.
        let _ = document.apply(Operation::PutComment { comment: comment.clone() });
    }
    let mut conflict_files: Vec<String> = Vec::new();
    for (in_ours, in_theirs) in &conflicts {
        let file = in_theirs.and_then(|id| kept_in(theirs, id)).or_else(|| in_ours.and_then(|id| kept_in(ours, id)));
        if let Some(file) = file.filter(|file| !conflict_files.iter().any(|known| known == file)) {
            conflict_files.push(file.to_string());
        }
    }
    Merged { document, conflicts: conflicts.len(), conflict_files }
}

/// What is known of the pictures, picture by picture: theirs where they changed it, else ours.
fn pictures(base: &[PictureInfo], ours: &[PictureInfo], theirs: &[PictureInfo]) -> Vec<PictureInfo> {
    let of = |infos: &[PictureInfo], file: &str| infos.iter().find(|info| info.file == file).cloned();
    let mut merged = Metadata { pictures: ours.to_vec(), ..Metadata::default() };
    for file in base.iter().chain(theirs).map(|info| &info.file) {
        let new = of(theirs, file);
        if new != of(base, file) {
            merged.set_picture(new.unwrap_or_else(|| PictureInfo { file: file.clone(), ..PictureInfo::default() }));
        }
    }
    merged.pictures
}

/// The file of the chapter a block is in, when that chapter has one.
fn kept_in(document: &Document, block: BlockId) -> Option<&str> {
    let rank = document.index_of(block)?;
    document.chapter_files().into_iter().find(|chapter| chapter.blocks.contains(&rank)).map(|chapter| chapter.file)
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
        file,
        pictures
    );
    meta.pictures = pictures(&base.pictures, &ours.pictures, &theirs.pictures);
    // Authors point at their institutions by rank: the two lists go together.
    if theirs.authors != base.authors || theirs.affiliations != base.affiliations {
        meta.authors.clone_from(&theirs.authors);
        meta.affiliations.clone_from(&theirs.affiliations);
    }
    meta
}

/// Whether two stretches hold the same blocks, unchanged. A chapter put in a file is a change
/// at first, so that its heading is looked at by itself ([`one`]), and none when nothing
/// more can be matched.
fn all_same(a: &[&Block], b: &[&Block], level: Level) -> bool {
    let files = |a: &Block, b: &Block| level == Level::Alike || file_of(a) == file_of(b);
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| exact(a, b) && files(a, b))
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
    conflicts: &mut Vec<Conflict>,
) -> Vec<Cow<'a, Block>> {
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

/// The file of the chapter a block starts, when it is the heading of one that has a file.
fn file_of(block: &Block) -> Option<&String> {
    match &block.kind {
        BlockKind::Heading(heading) => heading.file.as_ref(),
        _ => None,
    }
}

/// The merged form of one block that the three documents have. `Cow` ("clone on write") is a
/// block of one of them, or a new one made of two.
fn one<'a>(base: &Block, ours: &'a Block, theirs: &'a Block, conflicts: &mut Vec<Conflict>) -> Cow<'a, Block> {
    let taken = if exact(theirs, base) {
        ours
    } else {
        if !exact(ours, base) && !exact(ours, theirs) {
            // Both edited it, differently.
            conflicts.push((Some(ours.id), Some(theirs.id)));
        }
        theirs
    };
    in_file(taken, merged_file(base, ours, theirs))
}

/// The file of a chapter whose heading the three documents have: theirs when they changed it.
fn merged_file<'a>(base: &Block, ours: &'a Block, theirs: &'a Block) -> Option<&'a String> {
    file_of(if file_of(theirs) == file_of(base) { ours } else { theirs })
}

/// A block, the heading of a chapter kept in this file.
fn in_file<'a>(block: &'a Block, file: Option<&String>) -> Cow<'a, Block> {
    if file == file_of(block) {
        return Cow::Borrowed(block);
    }
    let mut block = block.clone();
    if let BlockKind::Heading(heading) = &mut block.kind {
        heading.file = file.cloned();
    }
    Cow::Owned(block)
}

/// Their blocks, taken where their titles of chapters have nothing of those of the base ("Tides" became "The sea").
/// When nobody added or removed a chapter there, each title still takes the place of one, and its chapter stays in
/// the file it is in.
fn taken_from_them<'a>(base: &[&'a Block], ours: &[&'a Block], theirs: &[&'a Block]) -> Vec<Cow<'a, Block>> {
    let starts_chapter = |block: &&&'a Block| matches!(&block.kind, BlockKind::Heading(heading) if heading.level == 1);
    let titles = |blocks: &[&'a Block]| -> Vec<&'a Block> { blocks.iter().filter(starts_chapter).copied().collect() };
    let (in_base, in_ours) = (titles(base), titles(ours));
    let count = titles(theirs).len();
    if in_base.len() != count || in_ours.len() != count {
        return as_they_are(theirs);
    }
    let mut replaced = in_base.into_iter().zip(in_ours);
    let taken = theirs.iter().map(|block| match Some(block).filter(starts_chapter).and_then(|_| replaced.next()) {
        Some((base, ours)) => in_file(block, merged_file(base, ours, block)),
        None => Cow::Borrowed(*block),
    });
    taken.collect()
}

/// Blocks taken as they are.
fn as_they_are<'a>(blocks: &[&'a Block]) -> Vec<Cow<'a, Block>> {
    blocks.iter().map(|block| Cow::Borrowed(*block)).collect()
}

/// The merged form of a stretch between two blocks the three documents have.
fn stretch<'a>(
    base: &[&'a Block],
    ours: &[&'a Block],
    theirs: &[&'a Block],
    level: Level,
    conflicts: &mut Vec<Conflict>,
) -> Vec<Cow<'a, Block>> {
    if all_same(theirs, base, level) {
        return as_they_are(ours);
    }
    if all_same(ours, base, level) || all_same(ours, theirs, level) {
        return taken_from_them(base, ours, theirs);
    }
    // Both changed something here.
    match level {
        Level::Exact => three_way(base, ours, theirs, Level::Alike, conflicts),
        // Nothing of the base is left on one side at least. With no base at all, both
        // added blocks here: all are kept.
        Level::Alike if base.is_empty() => [as_they_are(ours), as_they_are(theirs)].concat(),
        Level::Alike => {
            conflicts.push((ours.first().map(|block| block.id), theirs.first().map(|block| block.id)));
            taken_from_them(base, ours, theirs)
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

    #[test]
    fn the_credits_two_people_wrote_for_two_pictures_are_both_kept() {
        let credited = |document: &mut Document, file: &str, author: &str| {
            let credit = crate::Credit { author: author.into(), ..crate::Credit::default() };
            document.meta.set_picture(crate::PictureInfo { file: file.into(), credit, ..Default::default() });
        };
        let mut base = document(&["One."]);
        credited(&mut base, "a.png", "Ana");
        let (mut ours, mut theirs) = (base.clone(), base.clone());
        credited(&mut ours, "b.png", "Ben");
        credited(&mut theirs, "c.png", "Cleo");
        theirs.meta.set_picture(crate::PictureInfo { file: "a.png".into(), ..Default::default() });
        let merged = merge(&base, &ours, &theirs).document.meta;
        let files: Vec<&str> = merged.pictures.iter().map(|info| info.file.as_str()).collect();
        assert_eq!(files, ["b.png", "c.png"]);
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

    /// A document from its text.
    fn read(source: &str) -> Document {
        crate::format::read(source, &std::collections::BTreeSet::new()).expect("a document")
    }

    #[test]
    fn a_title_corrected_by_one_and_a_chapter_put_in_a_file_by_the_other_are_both_kept() {
        let apart = "::: {.chapter file=\"a.md\"}\n# The wave tank\n\nWords.\n:::\n";
        let base = read("# The wave tank\n\nWords.\n");
        let theirs = read("# The long wave tank\n\nWords.\n");
        for (ours, theirs) in [(read(apart), theirs.clone()), (theirs, read(apart))] {
            let merged = merge(&base, &ours, &theirs);
            assert_eq!(merged.conflicts, 0);
            let BlockKind::Heading(heading) = &merged.document.blocks()[0].kind else { panic!("a heading") };
            assert_eq!(
                (heading.text.to_plain().as_str(), heading.file.as_deref()),
                ("The long wave tank", Some("a.md"))
            );
        }
        // Moving a chapter to a file alone is no change to show.
        let shown = diff(&base, &read(apart), &Stamp::default());
        assert!(crate::review(&shown).changes.is_empty());
    }

    #[test]
    fn comments_that_two_people_numbered_the_same_stay_apart() {
        let said = |id: u64, words: &str, on: &str| {
            format!("+++\n[[comments]]\nid = {id}\ntext = \"{words}\"\n+++\n\n[{on}]{{.comment id=\"{id}\"}}\n\nEnd.\n")
        };
        let base = read("One.\n\nEnd.\n");
        let (ours, theirs) = (read(&said(1, "Ours.", "One.")), read(&said(1, "Theirs.", "One.")));
        let merged = merge(&base, &ours, &theirs).document;
        let notes: Vec<_> = merged.comments.iter().map(|one| (one.id.0, one.note.text.as_str())).collect();
        assert_eq!(notes, [(1, "Ours."), (2, "Theirs.")]);

        // The same comment, numbered 1 here and 4 there, is no change.
        let (ours, theirs) = (read(&said(1, "Deep?", "One.")), read(&said(4, "Deep?", "One.")));
        let merged = merge(&theirs, &ours, &theirs);
        assert_eq!((merged.conflicts, &merged.document), (0, &ours));
    }

    #[test]
    fn a_conflict_says_in_which_chapter_file_it_is() {
        let text = |tank: &str, tides: &str| {
            format!(
                "::: {{.chapter file=\"a.md\"}}\n# Tank\n\n{tank}\n:::\n\n::: {{.chapter file=\"b.md\"}}\n# Tides\n\n{tides}\n:::\n"
            )
        };
        let read =
            |tank, tides| crate::format::read(&text(tank, tides), &std::collections::BTreeSet::new()).expect("read");
        let ours = read("The water is deep there.", "The sea rises twice a day here.");
        let theirs = read("The water is deep.", "The sea rises twice a day there.");
        let merged = merge(&read("The water is deep.", "The sea rises twice a day."), &ours, &theirs);
        assert_eq!((merged.conflicts, merged.conflict_files), (1, vec!["b.md".to_string()]));
    }

    #[test]
    fn the_same_change_on_both_sides_is_no_conflict() {
        let both = [BASE[0], "The second paragraph of all, edited.", BASE[2]];
        let (words, conflicts) = merged(&BASE, &both, &both);
        assert_eq!(words, both);
        assert_eq!(conflicts, 0);
    }
}
