//! The difference between two texts, word by word, as tracked changes.
//!
//! Words rather than characters, because a person reads "tank" replaced by "basin", not a few
//! letters changed among those that stay. A change of style alone is not shown: the text is the same.

use std::ops::Range;

use decker_text::{Change, Inline, InlineKind, Revision, Text};

use super::align::{align, Step};

/// A word of a text, or a sign, a space or an element that is not characters (a formula,
/// a citation): the unit texts are compared by.
pub(super) struct Token {
    /// Where it is in its text.
    pub(super) range: Range<usize>,
    /// What it is compared by: its characters, or for an element that is not characters,
    /// all that it holds. The style of characters (bold, a color) is not compared.
    pub(super) key: String,
}

impl Token {
    /// Whether it is more than a space or a sign.
    pub(super) fn is_word(&self) -> bool {
        self.key.chars().any(char::is_alphanumeric)
    }
}

/// Cuts a text into tokens: each run of letters and digits is one, anything else is one
/// by itself.
pub(super) fn tokens(text: &Text) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut place = 0;
    // Whether the last token is a word the next letter goes on with. It is kept from one
    // run to the next: a word can run over a change of style.
    let mut in_word = false;
    for inline in text.inlines() {
        let InlineKind::Run(run) = &inline.kind else {
            // `{:?}` writes a value as the debugger shows it: all of its content.
            tokens.push(Token { range: place..place + 1, key: format!("{:?}", inline.kind) });
            place += 1;
            in_word = false;
            continue;
        };
        for c in run.text.chars() {
            let letter = c.is_alphanumeric();
            match tokens.last_mut() {
                Some(word) if letter && in_word => {
                    word.range.end += 1;
                    word.key.push(c);
                }
                _ => tokens.push(Token { range: place..place + 1, key: c.to_string() }),
            }
            in_word = letter;
            place += 1;
        }
    }
    tokens
}

/// A text with all of it marked as a tracked change, whatever it was marked as before.
pub(super) fn marked(text: Text, revision: &Revision) -> Text {
    let mark = |inline: Inline| Inline { revision: Some(revision.clone()), ..inline };
    Text::from_inlines(text.into_inlines().into_iter().map(mark).collect())
}

/// A text without the marks of comments, in its notes too.
pub(super) fn without_comments(text: &Text) -> Text {
    let mut inlines = text.inlines().to_vec();
    for inline in &mut inlines {
        inline.comments.clear();
        if let InlineKind::Note(note) = &mut inline.kind {
            note.content = without_comments(&note.content);
        }
    }
    Text::from_inlines(inlines)
}

/// The new text with what differs from the old one shown as tracked changes: the words
/// that are gone come back marked as deleted, the words that are new are marked as
/// inserted. Accepting the changes gives `new` exactly.
pub(super) fn diff_text(old: &Text, new: &Text, author: &str, date: &str) -> Text {
    let revision = |change| Revision { change, author: author.to_string(), date: date.to_string() };
    let (deleted, inserted) = (revision(Change::Deleted), revision(Change::Inserted));
    let (old_tokens, new_tokens) = (tokens(old), tokens(new));
    let mut result = Text::new();
    for step in align(&old_tokens, &new_tokens, |a, b| a.key == b.key) {
        // The ranges come from the texts themselves, so the slices are always there; an
        // empty text stands in for the impossible.
        let piece = match step {
            Step::Same(_, b) => new.slice(new_tokens[b].range.clone()).unwrap_or_default(),
            // What is gone comes back without its comments: they were the old document's.
            Step::Removed(a) => {
                marked(without_comments(&old.slice(old_tokens[a].range.clone()).unwrap_or_default()), &deleted)
            }
            Step::Added(b) => marked(new.slice(new_tokens[b].range.clone()).unwrap_or_default(), &inserted),
        };
        result.append(piece);
    }
    result
}

/// A text given anew while changes are tracked (by a script): its words, with those that are gone kept as deleted and
/// those that are new marked as inserted. A word that is still there keeps its style, its marks and its comments when
/// the new text says nothing of them.
pub(crate) fn retyped(old: &Text, new: &Text, author: &str, date: &str) -> Text {
    // Words struck in the old text are no longer in it: the new ones do not stand for them.
    let marked = |text: &Text| -> Vec<(Token, bool)> {
        let is_struck = |token: &Token| {
            let word = text.slice(token.range.clone()).unwrap_or_default();
            word.inlines().iter().any(|one| one.revision.as_ref().is_some_and(|mark| mark.change == Change::Deleted))
        };
        let with = |token: Token| {
            let struck = is_struck(&token);
            (token, struck)
        };
        tokens(text).into_iter().map(with).collect()
    };
    let (old_marked, new_marked) = (marked(old), marked(new));
    let steps = align(&old_marked, &new_marked, |(a, struck), (b, too)| a.key == b.key && struck == too);
    let of = |marked: Vec<(Token, bool)>| marked.into_iter().map(|(token, _)| token).collect::<Vec<_>>();
    let (old_tokens, new_tokens) = (of(old_marked), of(new_marked));
    let mut result = Text::new();
    for step in steps {
        let was = |a: usize| old.slice(old_tokens[a].range.clone()).unwrap_or_default();
        let is = |b: usize| new.slice(new_tokens[b].range.clone()).unwrap_or_default();
        let piece = match step {
            Step::Same(a, b) if is(b) == Text::plain(&new_tokens[b].key) => was(a),
            Step::Same(_, b) => is(b),
            Step::Removed(a) => was(a).deleted_by(author, date),
            Step::Added(b) if is(b).revisions().is_empty() => is(b).inserted_by(author, date),
            Step::Added(b) => is(b),
        };
        result.append(piece);
    }
    result
}

/// The words two texts have in common, in order, and how many words each has. Spaces and signs say nothing: two
/// sentences of as many words have the same ones. They count only when a text has nothing else.
fn in_common(old: &Text, new: &Text) -> (usize, usize, usize) {
    let words = |text: &Text| {
        let mut words = tokens(text);
        if words.iter().any(Token::is_word) {
            words.retain(Token::is_word);
        }
        words
    };
    let (old, new) = (words(old), words(new));
    let steps = align(&old, &new, |a, b| a.key == b.key);
    (steps.iter().filter(|step| matches!(step, Step::Same(..))).count(), old.len(), new.len())
}

/// The part one count is of another, from 0 to 1; 1 when there is nothing.
// Counts are small: the conversion to a fraction loses nothing that matters.
#[allow(clippy::cast_precision_loss)]
fn share(some: usize, all: usize) -> f64 {
    if all == 0 {
        return 1.0;
    }
    some as f64 / all as f64
}

/// How alike two texts are, from 0 (no word in common) to 1 (the same words): the share
/// of their words that line up.
pub(super) fn likeness(old: &Text, new: &Text) -> f64 {
    let (same, old, new) = in_common(old, new);
    share(2 * same, old + new)
}

/// How likely two texts are to be one that somebody changed: how alike they are, or how much of the shorter one is
/// in the other. A paragraph that lost most of its sentences is still that paragraph.
pub(super) fn likely_one(old: &Text, new: &Text) -> f64 {
    /// What a text wholly found in another is worth: less than one that is the same.
    const FOUND: f64 = 0.8;
    let (same, old, new) = in_common(old, new);
    share(2 * same, old + new).max(FOUND * share(same, old.min(new)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text with its tracked changes shown: `{+inserted+}`, `{-deleted-}`.
    fn shown(text: &Text) -> String {
        let mut shown = String::new();
        for inline in text.inlines() {
            let plain = Text::from_inlines(vec![Inline { revision: None, ..inline.clone() }]).to_plain();
            match inline.revision.as_ref().map(|revision| revision.change) {
                Some(Change::Inserted) => shown.push_str(&format!("{{+{plain}+}}")),
                Some(Change::Deleted) => shown.push_str(&format!("{{-{plain}-}}")),
                None => shown.push_str(&plain),
            }
        }
        shown
    }

    /// The difference between two plain texts, shown.
    fn diff(old: &str, new: &str) -> String {
        shown(&diff_text(&Text::plain(old), &Text::plain(new), "Ana", ""))
    }

    #[test]
    fn words_are_the_unit() {
        assert_eq!(diff("The deep water", "The deep cold water"), "The deep {+cold +}water");
        assert_eq!(diff("The deep water", "The shallow water"), "The {-deep-}{+shallow+} water");
        assert_eq!(diff("same", "same"), "same");
        assert_eq!(diff("", "new"), "{+new+}");
        assert_eq!(diff("old", ""), "{-old-}");
    }

    #[test]
    fn a_text_given_anew_keeps_what_it_says_nothing_of() {
        let mut old = Text::styled("deep", decker_text::CharStyle { bold: true, ..Default::default() });
        old.append(Text::plain(" water ").deleted_by("Ben", ""));
        old.append(Text::plain("then").inserted_by("Ana", ""));
        let result = retyped(&old, &Text::plain("deep tank"), "Ana", "");
        assert_eq!(shown(&result), "deep{- water -}{+ tank+}");
        assert_eq!(result.slice(0..4).unwrap(), old.slice(0..4).unwrap(), "still bold");
    }

    #[test]
    fn a_change_of_style_alone_is_no_change() {
        let bold = Text::styled("deep", decker_text::CharStyle { bold: true, ..Default::default() });
        let result = diff_text(&Text::plain("deep"), &bold, "Ana", "");
        assert_eq!(result, bold);
    }

    #[test]
    fn likeness_is_the_share_of_words_in_common() {
        let like = |old, new| likeness(&Text::plain(old), &Text::plain(new));
        assert!((like("deep water", "deep water") - 1.0).abs() < 1e-9);
        assert!(like("deep water", "tall waves") < 0.4);
        assert!(like("the deep cold water", "the deep water") > 0.7);
    }
}
