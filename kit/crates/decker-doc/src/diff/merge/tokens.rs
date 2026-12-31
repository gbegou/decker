//! A text cut into words, for merging: each word with the tracked change it is in, and where the sentences meet.
//!
//! These words are cut finer than those of a comparison (`diff/words.rs`): "tank" with an "s" added and still to
//! accept is two of them, so that no word is half in a tracked change. A decimal number is one word, whole.

use std::ops::Range;

use decker_text::{Change, Inline, InlineKind, Revision, Run, Text};

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nature {
    /// Letters and digits.
    Word,
    /// A space.
    Space,
    /// Any other character.
    Sign,
    /// A formula, a note, a citation…
    Atom,
}

/// A word, a space, a sign, or an element that is not characters.
#[derive(Debug)]
pub(super) struct Token {
    /// Where its characters are in [`Words::cells`].
    pub cells: Range<usize>,
    /// What it is compared by.
    pub key: String,
    /// The tracked change it is in.
    pub revision: Option<Revision>,
    /// What it is.
    nature: Nature,
}

impl Token {
    /// Which kind of tracked change it is in; `None` for a word that waits for no decision.
    pub fn change(&self) -> Option<Change> {
        self.revision.as_ref().map(|revision| revision.change)
    }

    /// Whether it holds what another does. Its style is not looked at, nor its tracked change.
    pub fn is_the_same_as(&self, other: &Token) -> bool {
        self.nature == other.nature && self.key == other.key
    }

    /// Whether it is a space.
    pub fn is_space(&self) -> bool {
        self.nature == Nature::Space
    }

    /// Whether it counts when two changes are said to be near each other.
    fn is_word(&self) -> bool {
        matches!(self.nature, Nature::Word | Nature::Atom)
    }
}

/// A text as its tokens.
pub(super) struct Words {
    /// The text, one element for each character.
    pub cells: Vec<Inline>,
    /// The tokens, in order. Together they hold every cell.
    pub tokens: Vec<Token>,
}

/// The text as elements of one place each.
fn cells(text: &Text) -> Vec<Inline> {
    let mut cells = Vec::with_capacity(text.len());
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Run(run) => cells.extend(run.text.chars().map(|letter| Inline {
                kind: InlineKind::Run(Run { text: letter.to_string(), style: run.style.clone() }),
                ..inline.clone()
            })),
            _ => cells.push(inline.clone()),
        }
    }
    cells
}

/// The character of a cell; `None` for an element that is not one.
fn letter(cell: &Inline) -> Option<char> {
    match &cell.kind {
        InlineKind::Run(run) => run.text.chars().next(),
        _ => None,
    }
}

/// Whether the sign at a place is inside a number: the point of "10.5".
fn is_in_number(cells: &[Inline], at: usize) -> bool {
    let is_digit = |cell: Option<&Inline>| {
        let same = cell.filter(|cell| cell.revision == cells[at].revision);
        same.and_then(letter).is_some_and(|letter| letter.is_ascii_digit())
    };
    let before = at.checked_sub(1).and_then(|before| cells.get(before));
    matches!(letter(&cells[at]), Some('.' | ',')) && is_digit(before) && is_digit(cells.get(at + 1))
}

impl Words {
    /// Cuts a text.
    pub fn new(text: &Text) -> Words {
        let cells = cells(text);
        let mut tokens: Vec<Token> = Vec::new();
        for (at, cell) in cells.iter().enumerate() {
            let (nature, key) = match letter(cell) {
                Some(letter) if letter.is_alphanumeric() || is_in_number(&cells, at) => (Nature::Word, letter.into()),
                Some(letter) if letter.is_whitespace() => (Nature::Space, letter.into()),
                Some(letter) => (Nature::Sign, letter.into()),
                // `{:?}` writes a value as the debugger shows it: all that it holds.
                None => (Nature::Atom, format!("{:?}", cell.kind)),
            };
            match tokens.last_mut() {
                Some(last)
                    if nature == Nature::Word && last.nature == Nature::Word && last.revision == cell.revision =>
                {
                    last.cells.end += 1;
                    last.key.push_str(&key);
                }
                _ => tokens.push(Token { cells: at..at + 1, key, revision: cell.revision.clone(), nature }),
            }
        }
        Words { cells, tokens }
    }

    /// The content of the note a token is; `None` for anything else.
    pub fn note(&self, token: &Token) -> Option<&Text> {
        match &self.cells[token.cells.start].kind {
            InlineKind::Note(note) => Some(&note.content),
            _ => None,
        }
    }

    /// How many words there are between two places.
    pub fn count(&self, between: Range<usize>) -> usize {
        self.tokens[between].iter().filter(|token| token.is_word()).count()
    }

    /// Whether some tokens are whole sentences: they end as one does.
    pub fn are_sentences(&self, range: Range<usize>) -> bool {
        let last = self.tokens[range].iter().rev().find(|token| token.nature != Nature::Space);
        last.is_some_and(ends_sentence)
    }

    /// For each place between two tokens, the start and the end among them, whether two sentences meet there.
    ///
    /// The point of "Fig. 3" and of "e.g. water" ends nothing: what follows an end is a capital, or an element
    /// that is not characters, and what comes before it is not one of the usual abbreviations.
    pub fn meetings(&self) -> Vec<bool> {
        let count = self.tokens.len();
        let mut meets = vec![false; count + 1];
        meets[0] = true;
        for (at, token) in self.tokens.iter().enumerate() {
            if token.nature == Nature::Atom && token.key == "LineBreak" {
                (meets[at], meets[at + 1]) = (true, true);
            }
            if !ends_sentence(token) || is_short(&self.tokens[..at]) {
                continue;
            }
            let closes = |token: &&Token| matches!(token.key.as_str(), ")" | "\"" | "”" | "»" | "’");
            let end = at + 1 + self.tokens[at + 1..].iter().take_while(closes).count();
            let next = end + self.tokens[end..].iter().take_while(|token| token.nature == Nature::Space).count();
            let starts = |token: &Token| {
                token.nature != Nature::Word || token.key.chars().next().is_some_and(char::is_uppercase)
            };
            if next == count || (next > end && starts(&self.tokens[next])) {
                meets[end..=next].fill(true);
            }
        }
        meets
    }
}

/// Whether a token is a sign that ends a sentence.
fn ends_sentence(token: &Token) -> bool {
    matches!(token.key.as_str(), "." | "!" | "?" | "…")
}

/// Whether the last word is one that a point shortens: "Fig. A", "J. Smith", "e.g. Roe". A letter after a number is a
/// unit, and any other small letter is a symbol: "It is 10 m. It is cold." is two sentences.
fn is_short(before: &[Token]) -> bool {
    const SHORT: [&str; 14] =
        ["al", "cf", "ch", "dr", "eq", "eqs", "fig", "figs", "mr", "no", "ref", "sec", "tab", "vol"];
    let Some((word, before)) = before.split_last() else { return false };
    let mut letters = word.key.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        let last = before.iter().rev().find(|token| !token.is_space()).map_or("", |token| &token.key);
        let is_unit = last.ends_with(|end: char| end.is_ascii_digit());
        return letter.is_alphabetic() && !is_unit && (letter.is_uppercase() || last == ".");
    }
    SHORT.contains(&word.key.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text with a bar where sentences meet.
    fn cut(text: &str) -> String {
        let words = Words::new(&Text::plain(text));
        let mut shown = String::new();
        for (at, meets) in words.meetings().into_iter().enumerate() {
            shown.push_str(if meets { "|" } else { "" });
            shown.push_str(words.tokens.get(at).map_or("", |token| &token.key));
        }
        shown
    }

    #[test]
    fn sentences_end_where_a_reader_ends_them() {
        assert_eq!(cut("It is deep. It is cold."), "|It is deep.| |It is cold.|");
        assert_eq!(cut("See Fig. A and e.g. water, 10.5 m"), "|See Fig. A and e.g. water, 10.5 m");
        assert_eq!(cut("(Is it?) Yes"), "|(Is it?)| |Yes");
        assert_eq!(cut("By J. Smith, e.g. Roe"), "|By J. Smith, e.g. Roe");
        assert_eq!(cut("It is 10 m. At 5 K. The"), "|It is 10 m.| |At 5 K.| |The");
    }

    #[test]
    fn a_number_is_one_word_and_a_word_half_tracked_is_two() {
        let keys = |text: &Text| Words::new(text).tokens.iter().map(|token| token.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(&Text::plain("10.5 m.")), ["10.5", " ", "m", "."]);
        let mut text = Text::plain("tank");
        let revision = Revision { change: Change::Inserted, author: "Ana".into(), date: String::new() };
        text.append(super::super::super::words::marked(Text::plain("s"), &revision));
        assert_eq!(keys(&text), ["tank", "s"]);
    }
}
