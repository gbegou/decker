//! Tracked changes: inserting and deleting so that it shows, then accepting or rejecting.
//!
//! Each function here takes a text (usually a slice of a larger one) and gives the text to
//! put in its place with [`Text::replace`]. None changes anything by itself, which keeps
//! every tracked edit one `replace`, undone like any other.
//!
//! An element carries at most one tracked change. When someone deletes what another person
//! inserted and that is still pending, the element becomes a deletion by the second person:
//! the simpler record is kept, and rejecting that deletion leaves the text in place.

use std::ops::Range;

use crate::inline::{Change, Inline, Revision};
use crate::text::Text;

impl Text {
    /// The text marked as inserted: what someone types while changes are tracked.
    pub fn inserted_by(self, author: &str, date: &str) -> Text {
        let revision = Revision { change: Change::Inserted, author: author.to_string(), date: date.to_string() };
        let mark = |inline: Inline| Inline { revision: Some(revision.clone()), ..inline };
        Text::from_inlines(self.into_inlines().into_iter().map(mark).collect())
    }

    /// What a text becomes when `author` deletes it while changes are tracked:
    ///
    /// - what the same author had inserted and is still pending simply goes away;
    /// - what is already marked deleted stays as it is;
    /// - everything else stays, marked as deleted.
    pub fn deleted_by(self, author: &str, date: &str) -> Text {
        let revision = Revision { change: Change::Deleted, author: author.to_string(), date: date.to_string() };
        let mut kept = Vec::new();
        for inline in self.into_inlines() {
            match &inline.revision {
                Some(old) if old.change == Change::Inserted && old.author == author => {}
                Some(old) if old.change == Change::Deleted => kept.push(inline),
                _ => kept.push(Inline { revision: Some(revision.clone()), ..inline }),
            }
        }
        Text::from_inlines(kept)
    }

    /// The text with its tracked changes accepted: insertions become ordinary text,
    /// deletions go away.
    pub fn accepted(self) -> Text {
        self.settled(Change::Inserted)
    }

    /// The text with its tracked changes rejected: insertions go away, deletions become
    /// ordinary text again.
    pub fn rejected(self) -> Text {
        self.settled(Change::Deleted)
    }

    /// Settles the tracked changes: the elements whose change is `kept` become ordinary,
    /// those with the other change are removed.
    fn settled(self, kept: Change) -> Text {
        let mut inlines = Vec::new();
        for inline in self.into_inlines() {
            match &inline.revision {
                None => inlines.push(inline),
                Some(revision) if revision.change == kept => inlines.push(Inline { revision: None, ..inline }),
                Some(_) => {}
            }
        }
        Text::from_inlines(inlines)
    }

    /// The tracked changes of the text, each with the range of places it covers, in order.
    /// Neighbouring elements changed the same way by the same person are given as one
    /// range, with the date of the first: a word typed while the clock went from one
    /// second to the next is one insertion, not two.
    ///
    /// The changes inside a note are those of the note's own text and are not listed here.
    pub fn revisions(&self) -> Vec<(Range<usize>, &Revision)> {
        let mut found: Vec<(Range<usize>, &Revision)> = Vec::new();
        let mut start = 0;
        for inline in self.inlines() {
            let end = start + inline.len();
            if let Some(revision) = &inline.revision {
                match found.last_mut() {
                    // The same change continues: make its range longer.
                    Some((range, last))
                        if range.end == start && last.change == revision.change && last.author == revision.author =>
                    {
                        range.end = end;
                    }
                    _ => found.push((start..end, revision)),
                }
            }
            start = end;
        }
        found
    }

    /// Whether the text holds a tracked change.
    pub fn has_revisions(&self) -> bool {
        self.inlines().iter().any(|inline| inline.revision.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inline::InlineKind;

    /// "Deep water" where Ana typed " cold" after "Deep" and deleted "water"... built with
    /// the functions under test, as an editor would.
    fn revised() -> Text {
        let mut text = Text::plain("Deep water");
        text.replace(4..4, Text::plain(" cold").inserted_by("Ana", "2026-12-07T10:00:00Z")).unwrap();
        let water = text.slice(10..15).unwrap().deleted_by("Ben", "");
        text.replace(10..15, water).unwrap();
        text
    }

    #[test]
    fn tracked_changes_are_listed_with_their_ranges() {
        let text = revised();
        assert_eq!(text.to_plain(), "Deep cold water");
        let revisions = text.revisions();
        assert_eq!(revisions.len(), 2);
        assert_eq!((revisions[0].0.clone(), revisions[0].1.change), (4..9, Change::Inserted));
        assert_eq!((revisions[1].0.clone(), revisions[1].1.author.as_str()), (10..15, "Ben"));
    }

    #[test]
    fn accepting_keeps_insertions_and_drops_deletions() {
        assert_eq!(revised().accepted(), Text::plain("Deep cold "));
    }

    #[test]
    fn rejecting_gives_the_text_before_the_changes() {
        assert_eq!(revised().rejected(), Text::plain("Deep water"));
    }

    #[test]
    fn deleting_ones_own_pending_insertion_removes_it() {
        let text = revised();
        let own = text.slice(2..9).unwrap().deleted_by("Ana", "");
        // "ep" was ordinary text: it is marked. " cold" was Ana's own insertion: it is gone.
        assert_eq!(own.to_plain(), "ep");
        assert_eq!(own.revisions()[0].1.change, Change::Deleted);
    }

    #[test]
    fn deleting_anothers_insertion_marks_it_deleted() {
        let text = revised();
        let other = text.slice(4..9).unwrap().deleted_by("Ben", "");
        assert_eq!(other.to_plain(), " cold");
        assert_eq!((other.revisions()[0].1.change, other.revisions()[0].1.author.as_str()), (Change::Deleted, "Ben"));
    }

    #[test]
    fn what_is_already_deleted_stays_with_its_author() {
        let again = revised().slice(10..15).unwrap().deleted_by("Ana", "");
        assert_eq!(again.revisions()[0].1.author, "Ben");
    }

    #[test]
    fn an_atom_is_tracked_like_characters() {
        let formula = Text::from_inlines(vec![Inline::math("x")]).inserted_by("Ana", "");
        assert!(matches!(formula.inlines()[0].kind, InlineKind::Math(_)));
        assert!(formula.has_revisions());
        assert!(formula.rejected().is_empty());
    }

    #[test]
    fn neighbouring_insertions_of_one_person_are_one_change_whatever_their_dates() {
        let first = Text::plain(" add").inserted_by("Ana", "2026-12-08T10:00:00Z");
        let second = Text::plain("ed").inserted_by("Ana", "2026-12-08T10:00:01Z");
        let other = Text::plain("!").inserted_by("Ben", "2026-12-08T10:00:01Z");
        let inlines = [first, second, other].into_iter().flat_map(Text::into_inlines).collect();
        let text = Text::from_inlines(inlines);
        let revisions = text.revisions();
        assert_eq!(revisions.len(), 2);
        assert_eq!((revisions[0].0.clone(), revisions[0].1.date.as_str()), (0..6, "2026-12-08T10:00:00Z"));
        assert_eq!((revisions[1].0.clone(), revisions[1].1.author.as_str()), (6..7, "Ben"));
    }
}
