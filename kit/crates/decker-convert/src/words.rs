//! A text in words alone, for the places of a file that hold nothing else: an entry of a table of contents,
//! the title among the properties of the file.

use decker_text::{InlineKind, Text};

/// The words of a text on one line. A formula is its source, which reads better than nothing; what is
/// only a mark in the text (a note, a citation, an index mark) is left out.
///
/// [`Text::to_plain`] is not for this: it puts one character of no meaning (U+FFFC) for each formula, which
/// the programs of an office print as a box.
pub(crate) fn words(text: &Text) -> String {
    let mut out = String::new();
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Run(run) => out.push_str(&run.text),
            InlineKind::Math(math) => out.push_str(&math.source),
            InlineKind::Acronym(acronym) => out.push_str(&acronym.key),
            InlineKind::LineBreak => out.push(' '),
            InlineKind::Note(_) | InlineKind::Citation(_) | InlineKind::Reference(_) | InlineKind::IndexMark(_) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use decker_text::{CharStyle, Inline};

    use super::*;

    #[test]
    fn a_formula_is_its_source_and_a_mark_is_nothing() {
        let text = Text::from_inlines(vec![
            Inline::run("Waves at ", CharStyle::default()),
            Inline::math("h_0"),
            Inline::new(InlineKind::LineBreak),
            Inline::run("in a tank", CharStyle::default()),
        ]);
        assert_eq!(words(&text), "Waves at h_0 in a tank");
    }
}
