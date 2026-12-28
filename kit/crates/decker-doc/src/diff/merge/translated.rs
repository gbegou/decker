//! A copy that went through a format which does not hold everything: Word prints the notation `$speed$` as a letter,
//! and the letter is what comes back.
//!
//! Three documents are known: the one that was sent, the same as it comes back from the format when nobody touches
//! it (*seen*), and the one that came back (*theirs*). Whatever is in theirs as it was seen is put back as it was
//! sent. What is left is what the co-author did, in the words of the document they were sent: it can be merged with
//! ours like any other copy.

use std::ops::Range;

use decker_text::Text;

use super::pairs::pairs;
use super::spots::Copy;
use super::tokens::Words;
use super::{merge, Merged};
use crate::block::{BlockKind, Part};
use crate::document::Document;
use crate::edit::{Decision, Editor, Scope, Stamp};

/// Their copy with what the format changed put back as it was sent.
///
/// ```
/// use decker_doc::format::{read, write};
///
/// let document = |text: &str| read(text, &std::collections::BTreeSet::new()).unwrap();
/// let sent = document("The speed $speed$ is low.\n");
/// let seen = document("The speed $u$ is low.\n");
/// let theirs = document("The speed $u$ is very low.\n");
/// assert_eq!(write(&decker_doc::translated(&sent, &seen, &theirs)).unwrap(), "The speed $speed$ is very low.\n");
/// ```
pub fn translated(sent: &Document, seen: &Document, theirs: &Document) -> Document {
    let (mut seen, mut theirs) = (seen.clone(), theirs.clone());
    let to_sent = pairs(seen.blocks(), sent.blocks());
    let to_theirs = pairs(seen.blocks(), theirs.blocks());
    let mut their_kinds: Vec<&mut BlockKind> = theirs.kinds_mut().collect();
    for (rank, kind) in seen.kinds_mut().enumerate() {
        let Some(sent) = to_sent[rank].map(|at| &sent.blocks()[at].kind) else { continue };
        if let Some(theirs) = to_theirs[rank].map(|at| &mut *their_kinds[at]) {
            put_back(sent, kind, theirs);
        }
        for part in kind.parts() {
            if let (Some(text), Some(sent)) = (kind.text_mut(&part), sent.text(&part)) {
                text.clone_from(sent);
            }
        }
    }
    // What is no text (a formula, a picture, a width) is what was sent when they left it as it was seen.
    let Merged { mut document, .. } = merge(&seen, sent, &theirs, &Stamp::default());
    for one in std::mem::take(&mut document.differences) {
        if let Some(meta) = document.meta_with_theirs(&one, &Default::default()) {
            document.meta = meta;
        }
    }
    document.differences.clone_from(&sent.differences);
    // Accepting cannot fail for the whole document; if it did, the marks would show what is not certain.
    let _ = Editor::new(&mut document, Stamp::default()).decide(&Scope::All, Decision::Accept);
    document
}

/// Puts the texts of a block back.
fn put_back(sent: &BlockKind, seen: &BlockKind, theirs: &mut BlockKind) {
    if let (BlockKind::Table(sent), BlockKind::Table(seen), BlockKind::Table(theirs)) = (sent, seen, &mut *theirs) {
        // A cell they did not touch is the same wherever its row went.
        let same_shape = seen.rows.len() == theirs.rows.len()
            && seen.rows.iter().zip(&theirs.rows).all(|(one, other)| one.len() == other.len());
        for (at, row) in theirs.rows.iter_mut().enumerate() {
            for (column, cell) in row.iter_mut().enumerate() {
                let found = |row: usize| Some((sent.rows.get(row)?.get(column)?, seen.rows.get(row)?.get(column)?));
                let own = found(at).filter(|(_, seen)| same_shape || *seen == cell);
                let known = own.or_else(|| (0..seen.rows.len()).filter_map(found).find(|(_, seen)| *seen == cell));
                if let Some((sent, seen)) = known {
                    *cell = text_put_back(sent, seen, cell);
                }
            }
        }
    }
    let is_cell = |part: &Part| matches!(part, Part::Cell { .. });
    for part in theirs.parts().into_iter().filter(|part| !is_cell(part)) {
        if let (Some(sent), Some(seen), Some(text)) = (sent.text(&part), seen.text(&part), theirs.text_mut(&part)) {
            *text = text_put_back(sent, seen, text);
        }
    }
}

/// Their text, with each stretch they left as it was seen put back as it was sent.
fn text_put_back(sent: &Text, seen: &Text, theirs: &Text) -> Text {
    if seen == theirs {
        return sent.clone();
    }
    let (sent, seen, theirs) = (Words::new(sent), Words::new(seen), Words::new(theirs));
    let meetings = seen.meetings();
    let (from, to) = (Copy::new(&seen, &sent, &meetings), Copy::new(&seen, &theirs, &meetings));
    let mut out = Vec::new();
    let mut put = |words: &Words, at: usize| {
        out.extend(words.cells[words.tokens[at].cells.clone()].iter().cloned());
    };
    // Whether the word at a place, if there is one, is still in theirs.
    let is_there = |place: Option<usize>| place.is_none_or(|place| to.kept.get(place).is_none_or(Option::is_some));
    let mut at = 0;
    while at <= seen.tokens.len() {
        to.added[at].clone().for_each(|token| put(&theirs, token));
        // A stretch the format changed goes up to the next word that is in both.
        let end = at + from.kept[at..].iter().take_while(|kept| kept.is_none()).count();
        let is_left = if end == at {
            // What the format dropped goes with the words beside it.
            is_there(at.checked_sub(1)) && is_there(Some(at))
        } else {
            to.kept[at..end].iter().all(Option::is_some) && to.added[at + 1..end].iter().all(Range::is_empty)
        };
        if is_left {
            from.added[at..=end].iter().flat_map(Clone::clone).for_each(|token| put(&sent, token));
        } else {
            for place in at..end {
                let before = if place > at { to.added[place].clone() } else { 0..0 };
                before.chain(to.kept[place]).for_each(|token| put(&theirs, token));
            }
        }
        if end > at {
            to.added[end].clone().for_each(|token| put(&theirs, token));
        }
        if let (Some(Some(own)), Some(Some(their))) = (from.kept.get(end), to.kept.get(end)) {
            // The same word: its style is theirs only if they changed it.
            let cells = |words: &Words, at: usize| words.cells[words.tokens[at].cells.clone()].to_vec();
            if cells(&seen, end) == cells(&theirs, *their) {
                put(&sent, *own);
            } else {
                put(&theirs, *their);
            }
        }
        at = end + 1;
    }
    Text::from_inlines(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{read, write};

    /// Their copy put back, as text.
    fn back(sent: &str, seen: &str, theirs: &str) -> String {
        let of = |text: &str| read(text, &std::collections::BTreeSet::new()).expect("a document");
        write(&translated(&of(sent), &of(seen), &of(theirs))).expect("written")
    }

    #[test]
    fn what_they_left_is_as_it_was_sent_and_what_they_did_is_kept() {
        let (sent, seen) = ("The $speed$, or $speed$, of @dns.[]{.index entry=\"x\"}\n", "The $u$, or $u$, of DNS.\n");
        assert_eq!(back(sent, seen, seen), sent);
        let moved = back(
            "One long line about $speed$.\n\nTwo $depth$.\n",
            "One long line about $u$.\n\nTwo $h$.\n",
            "Two $h$.\n\nOne very long line about $u$.\n",
        );
        assert_eq!(moved, "Two $depth$.\n\nOne very long line about $speed$.\n");
        // A letter they wrote is theirs.
        assert_eq!(back("The $speed$.\n", "The $u$.\n", "The $v$.\n"), "The $v$.\n");
        assert_eq!(back("The $speed$ is low.\n", "The $u$ is low.\n", "The is low.\n"), "The is low.\n");
        assert_eq!(back("See $speed$ now.\n", "See $u$ now.\n", "See a $u$ b now.\n"), "See a $speed$ b now.\n");
    }

    #[test]
    fn a_table_and_a_formula_are_put_back_where_they_left_them() {
        let table = |speed: &str, value: &str, more: &str| {
            format!("| A | B |\n| --- | --- |\n| Speed {speed} | {value} |\n{more}| Depth {speed} | 3 |\n\n: Of {speed}.\n\n$$ {} $$\n", speed.trim_matches('$'))
        };
        let (sent, seen) = (table("$speed$", "2", ""), table("$u$", "2", ""));
        assert_eq!(back(&sent, &seen, &table("$u$", "4", "")), table("$speed$", "4", ""));
        assert_eq!(back(&sent, &seen, &table("$u$", "2", "| New | 1 |\n")), table("$speed$", "2", "| New | 1 |\n"));
    }
}
