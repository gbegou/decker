//! Finding the words an assistant wants replaced.
//!
//! An assistant copies the words from what it read. It may join two lines or break one: the
//! spaces and the line ends of the two are therefore taken as the same, any number of them
//! as one.

use std::ops::Range;

/// The places of `wanted` in `text`, as ranges of bytes, from the first; two never overlap.
pub(super) fn places(text: &str, wanted: &str) -> Vec<Range<usize>> {
    let (text, wanted) = (joined(text), joined(wanted.trim()));
    let mut found = Vec::new();
    if wanted.is_empty() {
        return found;
    }
    let mut at = 0;
    while at + wanted.len() <= text.len() {
        let same = text[at..at + wanted.len()].iter().zip(&wanted).all(|(a, b)| a.0 == b.0);
        if same {
            found.push(text[at].1.start..text[at + wanted.len() - 1].1.end);
            at += wanted.len();
        } else {
            at += 1;
        }
    }
    found
}

/// The letters of a text, each with the bytes it stands for; a run of spaces and line ends
/// is one space.
fn joined(text: &str) -> Vec<(char, Range<usize>)> {
    let mut letters: Vec<(char, Range<usize>)> = Vec::new();
    for (start, c) in text.char_indices() {
        let end = start + c.len_utf8();
        match letters.last_mut() {
            Some((' ', range)) if c.is_whitespace() => range.end = end,
            _ => letters.push((if c.is_whitespace() { ' ' } else { c }, start..end)),
        }
    }
    letters
}

/// A text with some of its places replaced.
pub(super) fn replaced(text: &str, places: &[Range<usize>], with: &str) -> String {
    let mut out = String::new();
    let mut from = 0;
    for place in places {
        out.push_str(&text[from..place.start]);
        out.push_str(with);
        from = place.end;
    }
    out.push_str(&text[from..]);
    out
}

/// The first words of a text, for a list.
pub(super) fn start_of(text: &str) -> String {
    const LONG: usize = 60;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LONG {
        return line;
    }
    format!("{}…", line.chars().take(LONG).collect::<String>().trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_across_line_ends_and_replaced() {
        let text = "Deep water.\nIt is   cold. Deep water again.";
        let found = places(text, "water. It is cold");
        assert_eq!(found.len(), 1);
        assert_eq!(replaced(text, &found, "sea. It is warm"), "Deep sea. It is warm. Deep water again.");
        assert_eq!(places(text, "Deep water").len(), 2);
        assert!(places(text, " ").is_empty());
    }
}
