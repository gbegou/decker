//! Bringing together two documents that were written from the same one.
//!
//! Two people start from the same version of a document (the *base*). Each changes their copy: *ours* is the copy
//! open here, *theirs* the one received. [`merge`] gives our document with each of their changes on it, as a tracked
//! change they sign. The person accepts or rejects it; rejecting all gives ours back.
//!
//! The rule: no word, comment, reply or mark either of them wrote is gone unless one of them is asked. Where the two
//! cannot both be right (the same words changed in two ways), the result shows both and the person chooses.
//! `docs/dev/architecture/sharing.md` has the rules, case by case.
//!
//! # How
//!
//! 1. Blocks of the three documents that are the same one are matched, moved or not (`pairs.rs`).
//! 2. The order of the result is ours, with what they added and moved put in (`order.rs`).
//! 3. A block that both have is merged inside: `blocks.rs`, with `words.rs` for its texts and `table.rs` for tables.

mod blocks;
mod comments;
mod fields;
mod layout;
mod moved;
mod order;
mod pairs;
mod renamed;
mod resaved;
mod spots;
mod table;
mod title;
mod tokens;
mod translated;
mod words;

pub use resaved::resaved;
pub(crate) use resaved::{each_formula, each_inline};
pub use translated::translated;

use std::collections::BTreeSet;

use decker_text::{Change, Inline, Revision, Text};

use super::{each_text, exact, Draft};
use crate::block::{Block, BlockId, BlockKind};
use crate::comment_ids::SharedIds;
use crate::difference::Difference;
use crate::document::Document;
use crate::edit::Stamp;
use crate::operation::Operation;
use order::{Rules, Sequences, Slot};

/// What [`merge`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    /// Our document, with what they changed marked as tracked changes.
    pub document: Document,
    /// How many places both changed in ways that cannot be joined: ours and theirs both show there, and somebody has
    /// to choose.
    pub conflicts: usize,
    /// How many things outside the text both changed differently: lines of the title block, pictures, the options of
    /// the layout. Ours stay, and theirs wait in [`Document::differences`] and [`Document::proposals`].
    pub differences: usize,
    /// The files of the chapters those places are in, each once: with many chapters, a number
    /// alone does not say where to look.
    pub conflict_files: Vec<String>,
    /// How many sentences have changes of both, each in other words: right word by word, and worth reading again.
    pub same_sentence: usize,
    /// What they did that nothing marks in the text, each in a sentence without its full stop: "Section 3.2 moved
    /// after Section 4.1", "The layout has changed". It is done here too.
    pub moved: Vec<String>,
}

/// Who the changes received are of, and what became of the comments: what the merge of any text has to know.
struct By {
    /// The mark of what they inserted.
    inserted: Revision,
    /// The mark of what they removed.
    deleted: Revision,
    /// The ids of the comments that are in neither copy any more.
    gone: BTreeSet<u64>,
}

/// What a merge counts on its way.
#[derive(Debug, Clone, Default)]
struct Tally {
    /// The places where somebody has to choose.
    choices: usize,
    /// The sentences both changed, in other words.
    close: usize,
    /// The tables whose rows or columns they put in another order.
    reordered: Vec<BlockId>,
}

impl By {
    /// The marks of a person.
    fn new(stamp: &Stamp, gone: BTreeSet<u64>) -> By {
        let revision = |change| Revision { change, author: stamp.author.clone(), date: stamp.date.clone() };
        By { inserted: revision(Change::Inserted), deleted: revision(Change::Deleted), gone }
    }

    /// An element marked as changed by them. One that waits for a decision already keeps the mark it has.
    fn mark(&self, inline: &Inline, change: Change) -> Inline {
        let mut marked = self.noted(inline);
        if marked.revision.is_none() {
            marked.revision =
                Some(if change == Change::Inserted { self.inserted.clone() } else { self.deleted.clone() });
        }
        marked
    }

    /// An element without the marks of the comments that are gone.
    fn noted(&self, inline: &Inline) -> Inline {
        let mut noted = inline.clone();
        noted.comments.retain(|id| !self.gone.contains(id));
        noted
    }

    /// The comments on an element that both copies have.
    fn comments(&self, ours: &Inline, theirs: &Inline) -> Vec<u64> {
        let all: BTreeSet<u64> = ours.comments.iter().chain(&theirs.comments).copied().collect();
        all.difference(&self.gone).copied().collect()
    }

    /// Takes the marks of the comments that are gone out of a block.
    fn without_gone(&self, kind: &mut BlockKind) {
        if !self.gone.is_empty() {
            each_text(kind, |_, text| {
                *text = Text::from_inlines(text.inlines().iter().map(|one| self.noted(one)).collect());
            });
        }
    }
}

/// Our document with the changes they made since `base`, marked as tracked changes signed by `stamp`.
///
/// ```
/// use decker_doc::edit::Stamp;
/// use decker_doc::format::{read, write};
///
/// let document = |text: &str| read(text, &std::collections::BTreeSet::new()).unwrap();
/// let base = document("The tank is deep. The water is cold.\n");
/// let ours = document("The long tank is deep. The water is cold.\n");
/// let theirs = document("The tank is deep. The water is warm.\n");
///
/// let merged = decker_doc::merge(&base, &ours, &theirs, &Stamp { author: "Ben".into(), date: String::new() });
/// assert_eq!(merged.conflicts, 0);
/// assert_eq!(
///     write(&merged.document).unwrap(),
///     "The long tank is deep.\nThe water is \
///      [cold]{.deletion author=\"Ben\"}[warm]{.insertion author=\"Ben\"}.\n"
/// );
/// ```
///
/// Each field of the title block, and each option of the layout, is theirs if only they changed it, ours otherwise.
/// Theirs is not lost when both did: see [`Merged::differences`].
///
/// So is the file a chapter is kept in, apart from the rest of its heading: a co-author who
/// corrects a title in Word, which knows no files, does not put the chapter back in the main one.
pub fn merge(base: &Document, ours: &Document, theirs: &Document, stamp: &Stamp) -> Merged {
    // Each copy numbered its comments on its own.
    let mut ids = SharedIds::default();
    let mut ours = ids.of(ours);
    let (mut base, mut theirs) = (ids.of(base), ids.of(theirs));
    let (comments, gone) = comments::merged(&base, &ours, &theirs);
    // A comment we deleted and they answered comes back: as if the base never had it, so that its marks are news.
    for comment in comments.iter().filter(|one| !ours.comments.iter().any(|own| own.id == one.id)) {
        let forget = |text: Text| text.without_comment(comment.id.0);
        base.kinds_mut().for_each(|kind| each_text(kind, |_, text| *text = forget(std::mem::take(text))));
    }
    let by = By::new(stamp, gone);
    let in_ours = pairs::pairs(base.blocks(), ours.blocks());
    let in_theirs = pairs::pairs(base.blocks(), theirs.blocks());
    follow_labels(&mut base, (&mut ours, &in_ours), (&mut theirs, &in_theirs));
    let ordered = in_order(&ours, &theirs, &in_ours, &in_theirs);

    let mut tally = Tally::default();
    let mut found = Found { by: &by, base: &base, ours: &ours, theirs: &theirs, files: Vec::new() };
    let mut document = Document::new();
    let (meta, clashes) = title::merged(&by, (&base.meta, &ours.meta, &theirs.meta), &mut tally);
    document.meta = meta;
    document.differences.clone_from(&ours.differences);
    // One that was in the base was chosen here since, or waits here still.
    let is_known =
        |one: &Difference| base.differences.iter().any(|old| Difference { id: old.id, ..one.clone() } == *old);
    document.add_differences(theirs.differences.iter().filter(|one| !is_known(one)).cloned().collect());
    let mut differences = clashes.len();
    document.add_differences(clashes);
    differences += usize::from(layout::merge(&mut document, (&base, &ours, &theirs), stamp));
    for slot in &ordered.slots {
        for (attrs, kind) in found.drafts(slot, &mut tally) {
            document.insert(usize::MAX, attrs, kind);
        }
    }
    for base in &ordered.clashes {
        tally.choices += 1;
        found.note(&Slot { ours: in_ours[*base], ..Slot::default() });
    }
    for (own, their) in &ordered.replaced {
        tally.choices += 1;
        found.note(&Slot { ours: Some(*own), theirs: Some(*their), ..Slot::default() });
    }
    for comment in comments {
        // Putting a comment cannot fail.
        let _ = document.apply(Operation::PutComment { comment });
    }
    let mut moved = moved::told(&ordered.slots, &ours);
    moved.extend(moved::reordered(&ours, &tally.reordered));
    // Neither can hold a tracked change.
    let unmarked = [(document.meta != ours.meta, "The title block"), (document.layout != ours.layout, "The layout")];
    moved.extend(unmarked.iter().filter(|(is_changed, _)| *is_changed).map(|(_, what)| format!("{what} has changed")));
    Merged {
        document,
        conflicts: tally.choices,
        differences,
        conflict_files: found.files,
        same_sentence: tally.close,
        moved,
    }
}

/// Makes the labels that one of us renamed the same in the three documents, with the references to them.
fn follow_labels(
    base: &mut Document,
    (ours, in_ours): (&mut Document, &[Option<usize>]),
    (theirs, in_theirs): (&mut Document, &[Option<usize>]),
) {
    let own = renamed::renamings(base, ours, in_ours);
    let their = renamed::renamings(base, theirs, in_theirs);
    // A label both renamed takes the name we gave it.
    let (both, their): (Vec<_>, Vec<_>) = their.into_iter().partition(|(old, _)| own.iter().any(|(one, _)| one == old));
    for (old, name) in both {
        let ours = own.iter().find(|(one, _)| *one == old).map(|(_, ours)| ours.clone()).unwrap_or_default();
        renamed::rename(theirs, &[(name, ours)]);
    }
    renamed::rename(theirs, &own);
    renamed::rename(ours, &their);
    renamed::rename(base, &own);
    renamed::rename(base, &their);
}

/// The order of the blocks of the merged document.
fn in_order(
    ours: &Document,
    theirs: &Document,
    in_ours: &[Option<usize>],
    in_theirs: &[Option<usize>],
) -> order::Ordered {
    let (own, their) = (ours.blocks(), theirs.blocks());
    let is_title = |block: &Block| matches!(block.kind, BlockKind::Heading(_));
    // What we added after a block stays with it, up to a title, which starts something else. A block of theirs that
    // goes on with a theorem or an item stands right after it.
    let belongs = |own_rank: usize, their_rank: Option<usize>| match their_rank.map(|rank| &their[rank]) {
        Some(block) if block.attrs.continues => own[own_rank].attrs.depth() >= block.attrs.depth(),
        Some(block) => is_title(block) || !is_title(&own[own_rank]),
        None => !is_title(&own[own_rank]),
    };
    let rules = Rules { is_same: &|a, b| exact(&own[a], &their[b]), belongs: &belongs };
    order::merged(&Sequences { in_ours, in_theirs, ours: own.len(), theirs: their.len() }, &rules)
}

/// The three documents while the blocks of the fourth are made.
struct Found<'a> {
    /// The marks to put.
    by: &'a By,
    /// The document both started from.
    base: &'a Document,
    /// Our copy.
    ours: &'a Document,
    /// Their copy.
    theirs: &'a Document,
    /// The files of the chapters where somebody has to choose, each once.
    files: Vec<String>,
}

impl Found<'_> {
    /// The blocks that stand at a place of the merged document: none, one, or ours struck and theirs beside it.
    fn drafts(&mut self, slot: &Slot, tally: &mut Tally) -> Vec<Draft> {
        let before = tally.choices;
        let of = |document: &'_ Document, rank: Option<usize>| rank.map(|rank| document.blocks()[rank].clone());
        let (base, ours, theirs) = (of(self.base, slot.base), of(self.ours, slot.ours), of(self.theirs, slot.theirs));
        let drafts = match (base, ours, theirs) {
            (Some(base), Some(ours), Some(theirs)) if !is_same(&theirs, &base) => {
                blocks::merged(self.by, (&base, &ours, &theirs), tally)
            }
            (Some(base), Some(ours), None) => self.removed_there(&base, &ours, tally),
            (Some(base), None, Some(theirs)) => self.removed_here(&base, &theirs, tally),
            (None, None, Some(theirs)) => blocks::inserted(self.by, &theirs).into_iter().collect(),
            (_, Some(ours), _) => {
                let mut kind = ours.kind;
                self.by.without_gone(&mut kind);
                vec![(ours.attrs, kind)]
            }
            (_, None, _) => Vec::new(),
        };
        if tally.choices > before {
            self.note(slot);
        }
        drafts
    }

    /// A block they removed: struck, unless their removal settles what waited for a decision here.
    fn removed_there(&self, base: &Block, ours: &Block, tally: &mut Tally) -> Vec<Draft> {
        let is_changed = !is_same(&unmarked(ours), &unmarked(base));
        let waited = ours.attrs.revision.as_ref().map(|one| one.change);
        // They refused what was inserted, accepted that it goes, or took back what they had sent us.
        let is_settled = match &base.attrs.revision {
            Some(_) => ours.attrs.revision == base.attrs.revision,
            None => waited == Some(Change::Inserted),
        };
        if is_settled && !is_changed {
            return Vec::new();
        }
        tally.choices += usize::from(is_changed);
        vec![blocks::struck(self.by, ours)]
    }

    /// A block we removed: gone, unless they changed it or commented it since. It then comes back for a decision.
    fn removed_here(&self, base: &Block, theirs: &Block, tally: &mut Tally) -> Vec<Draft> {
        // They kept what somebody proposed to remove, or accepted what was proposed.
        let is_kept = base.attrs.revision.is_some() && theirs.attrs.revision.is_none();
        if !is_kept && is_same(&unmarked(theirs), &unmarked(base)) {
            return Vec::new();
        }
        let drafts: Vec<Draft> = blocks::inserted(self.by, theirs).into_iter().collect();
        tally.choices += drafts.len();
        drafts
    }

    /// Notes the file of the chapter where somebody has to choose.
    fn note(&mut self, slot: &Slot) {
        let file = slot.theirs.and_then(|rank| kept_in(self.theirs, rank));
        let file = file.or_else(|| slot.ours.and_then(|rank| kept_in(self.ours, rank)));
        if let Some(file) = file.filter(|file| !self.files.iter().any(|known| known == file)) {
            self.files.push(file.to_string());
        }
    }
}

/// A block without the tracked change it is part of as a whole.
fn unmarked(block: &Block) -> Block {
    let mut block = block.clone();
    block.attrs.revision = None;
    block
}

/// Whether nobody changed a block, the file its chapter is kept in included.
fn is_same(one: &Block, other: &Block) -> bool {
    one.kind == other.kind && one.attrs == other.attrs
}

/// The file of the chapter a block is in, when that chapter has one.
fn kept_in(document: &Document, rank: usize) -> Option<&str> {
    document.chapter_files().into_iter().find(|chapter| chapter.blocks.contains(&rank)).map(|chapter| chapter.file)
}

#[cfg(test)]
mod tests {
    use decker_text::Text;

    use super::Merged;
    use crate::block::BlockKind;
    use crate::edit::{Decision, Editor, Scope, Stamp};
    use crate::{diff, Document, Paragraph};

    /// Ours with the changes of somebody else, all accepted.
    fn merge(base: &Document, ours: &Document, theirs: &Document) -> Merged {
        let mut merged = super::merge(base, ours, theirs, &Stamp { author: "Them".into(), date: String::new() });
        Editor::new(&mut merged.document, Stamp::default()).decide(&Scope::All, Decision::Accept).expect("accepted");
        merged
    }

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
