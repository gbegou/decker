//! What there is to review in a document: its tracked changes and its comments, as a
//! list a window can show beside the pages.
//!
//! The changes and the marks of the comments live in the texts (see
//! [`decker_text::Revision`]); this module only collects them, in the order of the
//! document, each with where it is. Deciding a change or answering a comment is a
//! command of [`Editor`](crate::edit::Editor).

use std::ops::Range;

use decker_text::{Revision, Text};
use serde::Serialize;
use ts_rs::TS;

use crate::block::{Block, Part};
use crate::comment::Comment;
use crate::difference::ShownDifference;
use crate::document::Document;
use crate::edit::{Scope, Span};
use crate::layout_proposal::ProposedLayout;

/// How many characters of a passage are given with a change or a comment: enough to
/// recognize it in a list.
const QUOTED: usize = 80;

/// The tracked changes and the comments of a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Review {
    /// Whether the document records edits as tracked changes.
    pub tracking: bool,
    /// The tracked changes, in the order of the document.
    pub changes: Vec<TrackedChange>,
    /// The comments, in the order of the passages they are about; those whose passage
    /// is gone come last.
    pub comments: Vec<PlacedComment>,
    /// The changes proposed for the layout, oldest first.
    pub layouts: Vec<ProposedLayout>,
    /// What a co-author changed otherwise than we did outside the text: entries, notations, files, the title block.
    pub differences: Vec<ShownDifference>,
}

/// One tracked change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct TrackedChange {
    /// Where it is, as [`Editor::decide`](crate::edit::Editor::decide) takes it: a
    /// stretch of text, or a whole block that was added or removed.
    pub scope: Scope,
    /// Who inserted or deleted, and when.
    pub revision: Revision,
    /// The words inserted or deleted (the first ones, when there are many).
    pub words: String,
}

/// A comment, with the passage it is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct PlacedComment {
    /// The comment and its replies.
    pub comment: Comment,
    /// The passage; `None` when it is not in the document any more (it was deleted).
    pub span: Option<Span>,
    /// The words of the passage (the first ones, when there are many).
    pub quoted: String,
}

/// Collects what there is to review in a document.
///
/// ```
/// use decker_doc::edit::{Editor, Span, Stamp};
/// use decker_doc::{review, BlockKind, Document, Paragraph};
/// use decker_text::Text;
///
/// let mut document = Document::new();
/// let block = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water.") }));
/// let stamp = Stamp { author: "Ana".into(), date: String::new() };
/// Editor::new(&mut document, stamp).add_comment(&Span::body(block, 0, 4), "How deep?")?;
///
/// let found = review(&document);
/// assert_eq!(found.comments[0].quoted, "Deep");
/// assert_eq!(found.comments[0].comment.note.text, "How deep?");
/// assert!(found.changes.is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn review(document: &Document) -> Review {
    let mut changes = Vec::new();
    // Where the passage of each comment is, by the id of the comment.
    let mut places: Vec<(u64, Span, String)> = Vec::new();
    for block in document.blocks() {
        if let Some(revision) = &block.attrs.revision {
            changes.push(TrackedChange {
                scope: Scope::Block(block.id),
                revision: revision.clone(),
                words: block.kind.text(&Part::Body).map(|text| start_of(&text.to_plain())).unwrap_or_default(),
            });
        }
        for part in block.kind.parts() {
            let Some(text) = block.kind.text(&part) else { continue };
            for (range, revision) in text.revisions() {
                let words = quoted(text, &range);
                let scope = Scope::Span(span(block, &part, range));
                changes.push(TrackedChange { scope, revision: revision.clone(), words });
            }
            for (id, range) in commented(text) {
                let words = quoted(text, &range);
                places.push((id, span(block, &part, range), words));
            }
        }
    }
    Review {
        tracking: document.meta.track_changes,
        changes,
        comments: placed(document, places),
        layouts: document.proposed_layouts(),
        differences: document.shown_differences(),
    }
}

/// The comments of a document, each with its passage, in the order of the passages.
fn placed(document: &Document, places: Vec<(u64, Span, String)>) -> Vec<PlacedComment> {
    let find = |id: u64| document.comments.iter().find(|comment| comment.id.0 == id);
    let mut comments: Vec<PlacedComment> = places
        .into_iter()
        // A mark without its comment (a file edited by hand) is not shown.
        .filter_map(|(id, span, quoted)| Some(PlacedComment { comment: find(id)?.clone(), span: Some(span), quoted }))
        .collect();
    for comment in &document.comments {
        if !comments.iter().any(|placed| placed.comment.id == comment.id) {
            comments.push(PlacedComment { comment: comment.clone(), span: None, quoted: String::new() });
        }
    }
    comments
}

/// The passages of a text that comments are about: the id of each comment, with the
/// range from the first to the last element that carries its mark.
fn commented(text: &Text) -> Vec<(u64, Range<usize>)> {
    let mut found: Vec<(u64, Range<usize>)> = Vec::new();
    let mut start = 0;
    for inline in text.inlines() {
        let end = start + inline.len();
        for id in &inline.comments {
            match found.iter_mut().find(|(known, _)| known == id) {
                Some((_, range)) => range.end = end,
                None => found.push((*id, start..end)),
            }
        }
        start = end;
    }
    found
}

/// A stretch of a text of a block.
fn span(block: &Block, part: &Part, range: Range<usize>) -> Span {
    Span { block: block.id, part: part.clone(), start: range.start, end: range.end }
}

/// The words of a stretch of a text, cut short.
fn quoted(text: &Text, range: &Range<usize>) -> String {
    // The range comes from the text itself: `slice` cannot refuse it.
    text.slice(range.clone()).map(|passage| start_of(&passage.to_plain())).unwrap_or_default()
}

/// The first characters of some words, with "…" when there were more.
fn start_of(words: &str) -> String {
    if words.chars().count() <= QUOTED {
        return words.to_string();
    }
    let mut short: String = words.chars().take(QUOTED).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use decker_text::Change;

    use super::*;
    use crate::block::BlockKind;
    use crate::edit::{Editor, Stamp};
    use crate::Paragraph;

    /// A stamp of Ana.
    fn ana() -> Stamp {
        Stamp { author: "Ana".into(), date: "2026-12-07T10:00:00Z".into() }
    }

    #[test]
    fn tracked_typing_and_deleting_are_listed_where_they_are() {
        let mut document = Document::new();
        let block = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water.") }));
        document.meta.track_changes = true;
        let mut editor = Editor::new(&mut document, ana());
        editor.insert(&crate::Position::body(block, 4), Text::plain(" cold")).expect("typed");
        editor.delete(&Span::body(block, 10, 15)).expect("deleted");

        let found = review(&document);
        assert!(found.tracking);
        let seen: Vec<_> = found.changes.iter().map(|change| (change.revision.change, change.words.as_str())).collect();
        assert_eq!(seen, [(Change::Inserted, " cold"), (Change::Deleted, "water")]);
        assert_eq!(found.changes[0].scope, Scope::Span(Span::body(block, 4, 9)));
        assert_eq!(found.changes[0].revision.author, "Ana");
    }

    #[test]
    fn a_comment_whose_passage_is_gone_is_still_listed() {
        let mut document = Document::new();
        let block = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water.") }));
        let (id, _) =
            Editor::new(&mut document, ana()).add_comment(&Span::body(block, 5, 10), "Fresh?").expect("added");
        assert_eq!(review(&document).comments[0].span, Some(Span::body(block, 5, 10)));

        Editor::new(&mut document, ana()).delete(&Span::body(block, 4, 10)).expect("deleted");
        let found = review(&document);
        assert_eq!(found.comments.len(), 1);
        assert_eq!((found.comments[0].comment.id, &found.comments[0].span), (id, &None));
    }

    #[test]
    fn two_comments_on_the_same_words_keep_each_their_passage() {
        let mut document = Document::new();
        let block = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep cold water.") }));
        let mut editor = Editor::new(&mut document, ana());
        // The first is on more words than the second, which cuts them in several runs.
        let (wide_id, _) = editor.add_comment(&Span::body(block, 0, 15), "All of it?").expect("added");
        let (narrow_id, _) = editor.add_comment(&Span::body(block, 5, 9), "How cold?").expect("added");
        let found = review(&document);
        let seen: Vec<_> = found
            .comments
            .iter()
            .map(|one| (one.comment.id, one.comment.note.text.clone(), one.span.clone(), one.quoted.as_str()))
            .collect();
        let wide = (wide_id, "All of it?".to_string(), Some(Span::body(block, 0, 15)), "Deep cold water");
        assert_eq!(seen, [wide, (narrow_id, "How cold?".to_string(), Some(Span::body(block, 5, 9)), "cold")]);

        // The passage of the second goes: its comment stays, after the others.
        Editor::new(&mut document, ana()).delete(&Span::body(block, 4, 10)).expect("deleted");
        let seen: Vec<_> = review(&document).comments.into_iter().map(|one| (one.comment.id, one.span)).collect();
        assert_eq!(seen, [(wide_id, Some(Span::body(block, 0, 9))), (narrow_id, None)]);
    }

    #[test]
    fn long_passages_are_cut_short() {
        let long = "word ".repeat(40);
        assert_eq!(start_of(&long).chars().count(), QUOTED + 1);
        assert_eq!(start_of("short"), "short");
    }
}
