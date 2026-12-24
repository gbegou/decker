//! The passages of comments: which elements of a text a comment is about.
//!
//! A comment (who said what, the replies) belongs to the document. The text carries only
//! the id of the comment on each element of its passage, as it carries a tracked change.
//! The passage therefore follows its words when text is typed before it, cut and pasted,
//! split into two paragraphs or merged by someone else's revision, with no offsets to keep
//! right.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::inline::{Inline, InlineKind};
use crate::text::Text;

impl Text {
    /// The text with every element marked as part of the passage of a comment.
    ///
    /// Apply it to a slice and put the result back with [`Text::replace`] to attach a
    /// comment to a range.
    pub fn with_comment(self, id: u64) -> Text {
        let mark = |mut inline: Inline| {
            if !inline.comments.contains(&id) {
                inline.comments.push(id);
                inline.comments.sort_unstable();
            }
            inline
        };
        Text::from_inlines(self.into_inlines().into_iter().map(mark).collect())
    }

    /// The text with a comment taken off every element: what deleting or moving a comment
    /// does to its old passage.
    pub fn without_comment(self, id: u64) -> Text {
        let unmark = |mut inline: Inline| {
            // `retain` keeps the items for which the test holds.
            inline.comments.retain(|own| *own != id);
            inline
        };
        Text::from_inlines(self.into_inlines().into_iter().map(unmark).collect())
    }

    /// The text with each id of a comment changed by `id`, in its notes too: for a text that
    /// goes into a document whose comments have other ids.
    ///
    /// `&dyn Fn` is any function, called through a pointer: the text of a note calls the
    /// same one again.
    pub fn renumber_comments(self, id: &dyn Fn(u64) -> u64) -> Text {
        let change = |mut inline: Inline| {
            for own in &mut inline.comments {
                *own = id(*own);
            }
            inline.comments.sort_unstable();
            if let InlineKind::Note(note) = &mut inline.kind {
                note.content = std::mem::take(&mut note.content).renumber_comments(id);
            }
            inline
        };
        Text::from_inlines(self.into_inlines().into_iter().map(change).collect())
    }

    /// The ids of the comments whose passages are in the text or in its notes.
    pub fn comment_ids(&self) -> BTreeSet<u64> {
        let mut ids = BTreeSet::new();
        for inline in self.inlines() {
            ids.extend(&inline.comments);
            if let InlineKind::Note(note) = &inline.kind {
                ids.extend(note.content.comment_ids());
            }
        }
        ids
    }

    /// The passages of comments in the text: each range of places with the id of its
    /// comment, in the order of their starts. A passage cut in two (by text typed inside
    /// it without the comment) is given as two ranges.
    pub fn comment_ranges(&self) -> Vec<(Range<usize>, u64)> {
        let mut found: Vec<(Range<usize>, u64)> = Vec::new();
        let mut start = 0;
        for inline in self.inlines() {
            let end = start + inline.len();
            for id in &inline.comments {
                // The passage continues if a range of this comment ends where this
                // element starts.
                match found.iter_mut().find(|(range, own)| own == id && range.end == start) {
                    Some((range, _)) => range.end = end,
                    None => found.push((start..end, *id)),
                }
            }
            start = end;
        }
        found.sort_by_key(|(range, id)| (range.start, *id));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{self, Names};

    /// "Deep cold water" with comment 3 on "cold water" and comment 7 on "Deep cold".
    fn commented() -> Text {
        let mut text = Text::plain("Deep cold water");
        let passage = text.slice(5..15).unwrap().with_comment(3);
        text.replace(5..15, passage).unwrap();
        let passage = text.slice(0..9).unwrap().with_comment(7);
        text.replace(0..9, passage).unwrap();
        text
    }

    #[test]
    fn passages_overlap_and_are_listed_whole() {
        assert_eq!(commented().comment_ranges(), [(0..9, 7), (5..15, 3)]);
    }

    #[test]
    fn a_passage_follows_its_words() {
        let mut text = commented();
        text.replace(0..0, Text::plain("Very ")).unwrap();
        assert_eq!(text.comment_ranges(), [(5..14, 7), (10..20, 3)]);
        // Deleting the words of a passage leaves no trace of it in the text.
        text.replace(10..20, Text::new()).unwrap();
        assert_eq!(text.comment_ranges(), [(5..10, 7)]);
    }

    #[test]
    fn a_comment_is_taken_off() {
        let text = commented().without_comment(7);
        assert_eq!(text.comment_ranges(), [(5..15, 3)]);
        assert_eq!(text.without_comment(3), Text::plain("Deep cold water"));
    }

    #[test]
    fn passages_are_written_as_spans_and_read_back() {
        let text = commented();
        let written = markdown::write_on_one_line(&text);
        assert_eq!(written, r#"[Deep ]{.comment id="7"}[[cold]{.comment id="7"} water]{.comment id="3"}"#);
        assert_eq!(markdown::read(&written, &Names::default()), text);
    }
}
