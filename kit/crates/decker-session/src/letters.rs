//! What is said of the letters decker has no font for ([`decker_typeset::LettersApart`]).

use std::collections::BTreeSet;

use decker_doc::{Diagnostic, Document, Place};
use decker_typeset::LettersApart;

/// How many letters a message shows: a page of Japanese has hundreds.
const MOST_SHOWN: usize = 12;

/// The diagnostics: a warning for the letters printed as boxes, a note for each font of the computer
/// that was used. `place` says where the first box is.
pub(crate) fn letters_said(apart: &LettersApart, place: impl Fn(&LettersApart) -> Place) -> Vec<Diagnostic> {
    let mut said = Vec::new();
    if !apart.missing.is_empty() {
        let message =
            format!("No font has these characters: {}. They are printed as empty boxes.", shown(&apart.missing));
        said.push(
            Diagnostic::warning("typeset.letter-missing", place(apart), message)
                .with_hint("Add a font that has them to the fonts folder of the document."),
        );
    }
    if !apart.spaced.is_empty() {
        let message = format!(
            "No font for reading has these characters: {}. They are printed with the letters of code, all as wide.",
            shown(&apart.spaced)
        );
        said.push(
            Diagnostic::warning("typeset.letter-spaced", place(apart), message).with_hint(
                "Add a font that has them to the fonts folder of the document, such as one of the Noto fonts.",
            ),
        );
    }
    said.extend(apart.borrowed.iter().map(|(family, letters)| {
        let message = format!("These characters are printed with {family}, a font of this computer: {}.", shown(letters));
        let place = Place::File { name: decker_typeset::FONTS_FOLDER.to_string(), line: None };
        Diagnostic::note("typeset.letter-borrowed", place, message).with_hint(
            "Another computer may use another font. To keep this one, add its file to the fonts folder of the document.",
        )
    }));
    said
}

/// Where a document has one of the letters: the first block whose words have one no font has.
pub(crate) fn place_in(document: &Document, apart: &LettersApart) -> Place {
    let has = |text: &decker_text::Text| {
        text.to_plain().contains(|letter| apart.missing.contains(&letter) || apart.spaced.contains(&letter))
    };
    let found = document
        .blocks()
        .iter()
        .find(|block| block.kind.parts().iter().any(|part| block.kind.text(part).is_some_and(has)));
    found.map_or(Place::Document, |block| Place::Block(block.id))
}

/// The first letters, each followed by a space, and how many others there are.
fn shown(letters: &BTreeSet<char>) -> String {
    let first: Vec<String> = letters.iter().take(MOST_SHOWN).map(char::to_string).collect();
    match letters.len().saturating_sub(MOST_SHOWN) {
        0 => first.join(" "),
        more => format!("{} and {more} more", first.join(" ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_said_with_its_block_and_a_long_list_is_cut() {
        let document = decker_doc::format::read("Water.\n\nIce \u{378}.\n", &BTreeSet::new()).expect("a document");
        let missing: BTreeSet<char> = ('\u{378}'..='\u{378}').chain('\u{e000}'..='\u{e010}').collect();
        let apart = LettersApart { missing, page: Some(0), ..LettersApart::default() };
        let said = letters_said(&apart, |apart| place_in(&document, apart));
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].place, Place::Block(document.blocks()[1].id));
        assert!(said[0].message.contains("and 6 more"), "{}", said[0].message);
    }
}
