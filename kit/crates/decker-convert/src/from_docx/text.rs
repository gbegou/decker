//! Small changes to texts: trimming the spaces at their ends, cutting a head off.
//!
//! A [`Text`] is cut by places (one per character of a run, one per atom), which are the
//! characters of [`Text::to_plain`]: these functions find where to cut in that string.

use decker_text::{Inline, InlineKind, Text};

/// A text without the white space at its start and its end.
pub(super) fn trimmed(text: Text) -> Text {
    let plain: Vec<char> = text.to_plain().chars().collect();
    let start = plain.iter().position(|c| !is_space(*c)).unwrap_or(plain.len());
    let end = plain.iter().rposition(|c| !is_space(*c)).map_or(start, |last| last + 1);
    if start == 0 && end == plain.len() {
        return text;
    }
    text.slice(start..end.max(start)).unwrap_or(text)
}

/// Whether a character is white space a paragraph may start or end with. A line break
/// is one, as decker's text puts it.
fn is_space(c: char) -> bool {
    c.is_whitespace() && c != decker_text::ATOM
}

/// The text after its first `places` places.
pub(super) fn after(text: &Text, places: usize) -> Text {
    let length = text.len();
    text.slice(places.min(length)..length).unwrap_or_default()
}

/// The text before its place `places`.
pub(super) fn before(text: &Text, places: usize) -> Text {
    text.slice(0..places.min(text.len())).unwrap_or_default()
}

/// The text with a head taken off: the characters that `cut` finds at the start of its
/// plain characters (a number of characters), then the spaces after them.
pub(super) fn cut_head(text: &Text, cut: impl Fn(&str) -> Option<usize>) -> Option<Text> {
    let plain = text.to_plain();
    let head = cut(&plain)?;
    let rest: String = plain.chars().skip(head).collect();
    let spaces = rest.chars().take_while(|c| c.is_whitespace()).count();
    Some(after(text, head + spaces))
}

/// Whether a text has nothing but white space and nothing else (no atom).
pub(super) fn is_blank(text: &Text) -> bool {
    text.inlines().iter().all(|inline| match &inline.kind {
        InlineKind::Run(run) => run.text.trim().is_empty(),
        _ => false,
    })
}

/// The tracked change all the elements of a text have, if they have the same.
pub(super) fn common_revision(text: &Text) -> Option<decker_text::Revision> {
    let first = text.inlines().first()?.revision.clone()?;
    text.inlines().iter().all(|inline| inline.revision.as_ref() == Some(&first)).then_some(first)
}

/// The text without the tracked change `revision` on its elements, which belongs to
/// their block.
pub(super) fn without_revision(text: Text, revision: &decker_text::Revision) -> Text {
    let inlines = text.into_inlines().into_iter().map(|inline| {
        let own = inline.revision.as_ref().is_some_and(|own| own == revision);
        Inline { revision: if own { None } else { inline.revision }, ..inline }
    });
    Text::from_inlines(inlines.collect())
}

/// The text with no character in bold: a title set in bold by hand, made a heading.
pub(super) fn unbolded(text: Text) -> Text {
    let inlines = text.into_inlines().into_iter().map(|mut inline| {
        if let InlineKind::Run(run) = &mut inline.kind {
            run.style.bold = false;
        }
        inline
    });
    Text::from_inlines(inlines.collect())
}

/// The text with its words in bold.
pub(super) fn bold(text: Text) -> Text {
    let inlines = text.into_inlines().into_iter().map(|mut inline| {
        if let InlineKind::Run(run) = &mut inline.kind {
            run.style.bold = true;
        }
        inline
    });
    Text::from_inlines(inlines.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_trimmed_and_cut() {
        assert_eq!(trimmed(Text::plain("  deep water \t")).to_plain(), "deep water");
        assert_eq!(trimmed(Text::plain("   ")).to_plain(), "");
        let cut = cut_head(&Text::plain("Figure 2: the tank"), |plain| plain.find(':').map(|at| at + 1));
        assert_eq!(cut.map(|text| text.to_plain()).as_deref(), Some("the tank"));
        assert!(is_blank(&Text::plain(" ")));
    }
}
