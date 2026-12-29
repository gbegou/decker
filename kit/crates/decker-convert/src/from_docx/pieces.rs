//! The runs around the citations of decker's export, cut again where the export cut them.
//!
//! [`super::citations`] knows a citation by its pieces, each a run of its own: `[`, `see `, the link, `, p. 3`,
//! `]`. A program that saves the file again joins runs that look the same, as LibreOffice does with `As Knuth [`,
//! the link, `, p. 3, `, the next link, `] says `. What is cut here is only what the export would have written; a
//! sentence of the person stays whole, words before a bracket among them.

use std::collections::HashMap;

use decker_text::{Inline, InlineKind};

use super::citations::is_citation;

/// Cuts the runs beside citations. `names` are the authors of each entry as a sentence names them, by key: they
/// tell `Knuth [` of the export from words of the person.
pub(super) fn cut(inlines: Vec<Inline>, names: &HashMap<String, String>) -> Vec<Inline> {
    let mut out = Vec::with_capacity(inlines.len());
    // Whether the citation being read is in the sentence: its place and its bracket are then one piece.
    let mut in_sentence = false;
    for (at, inline) in inlines.iter().enumerate() {
        let InlineKind::Run(run) = &inline.kind else {
            out.push(inline.clone());
            continue;
        };
        let after = at.checked_sub(1).and_then(|before| inlines.get(before)).is_some_and(is_citation);
        let before = inlines.get(at + 1).and_then(key);
        let mut pieces: Vec<&str> = Vec::new();
        let mut rest = run.text.as_str();
        if after {
            rest = end(rest, before.is_some(), in_sentence, &mut pieces);
        }
        if let Some(key) = before.filter(|_| !rest.is_empty()) {
            in_sentence = start(rest, names.get(key).map(String::as_str), &mut pieces);
        } else {
            pieces.push(rest);
        }
        out.extend(pieces.into_iter().filter(|piece| !piece.is_empty()).map(|piece| with_text(inline, piece)));
    }
    out
}

/// The key of the entry a citation names, when the element is one the fields read.
fn key(inline: &Inline) -> Option<&str> {
    match &inline.kind {
        InlineKind::Citation(citation) => citation.items.first().map(|item| item.key.as_str()),
        _ => None,
    }
}

/// The same run with other characters.
fn with_text(inline: &Inline, text: &str) -> Inline {
    let mut piece = inline.clone();
    if let InlineKind::Run(run) = &mut piece.kind {
        run.text = text.to_string();
    }
    piece
}

/// Cuts what ends a citation off the start of a run: the place cited, the bracket or what sets it apart from the
/// `next` entry. Gives what follows.
fn end<'t>(text: &'t str, next: bool, in_sentence: bool, pieces: &mut Vec<&'t str>) -> &'t str {
    let place = |words: &str| words.is_empty() || words.starts_with(", ");
    if let Some(close) = text.find([']', ')']).filter(|close| place(&text[..*close])) {
        // `], also [` of the export is a link: as text, these are words of the sentence.
        if in_sentence {
            pieces.push(&text[..=close]);
        } else {
            pieces.extend([&text[..close], &text[close..=close]]);
        }
        return &text[close + 1..];
    }
    // `, p. 3, ` and the next entry.
    let apart = text.len().saturating_sub(2);
    if next && apart > 0 && place(text) && (text.ends_with(", ") || text.ends_with("; ")) {
        pieces.extend([&text[..apart], &text[apart..]]);
        return "";
    }
    // `; also ` before the next entry; with a bracket in it, the sentence went on.
    if next && text.starts_with([',', ';']) && !text.contains(['[', '(']) {
        pieces.push(text);
        return "";
    }
    text
}

/// Cuts what starts a citation off the end of a run: the bracket, the words after it, and the `names` of the
/// authors before it. Says whether the citation is in the sentence.
fn start<'t>(text: &'t str, names: Option<&str>, pieces: &mut Vec<&'t str>) -> bool {
    let open = text.rfind(['[', '(']).filter(|open| text.len() == open + 1 || text.ends_with(' '));
    let Some(open) = open.filter(|open| !text[*open..].contains([']', ')'])) else {
        pieces.push(text);
        return false;
    };
    let head = &text[..open];
    let Some(names) = names.filter(|names| !names.is_empty()) else {
        // An entry decker does not know: what is before the bracket may be its authors, or the sentence.
        pieces.extend([head, &text[open..=open], &text[open + 1..]]);
        return false;
    };
    if let Some(sentence) = head.strip_suffix(' ').and_then(|head| head.strip_suffix(names)) {
        pieces.extend([sentence, &text[sentence.len()..]]);
        return true;
    }
    pieces.extend([head, &text[open..=open], &text[open + 1..]]);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::from_docx::citations::gather;
    use decker_text::{CharStyle, Citation, CitationForm, CitationItem, Text};

    /// Reads runs and links as another program joined them (`→doe` is a link), and writes the text that comes of it.
    fn read(pieces: &[&str]) -> String {
        let names = HashMap::from([("doe".to_string(), "Doe".to_string()), ("roe".to_string(), "Roe".to_string())]);
        let inlines = pieces.iter().map(|piece| match piece.strip_prefix('→') {
            Some(key) => {
                let item = CitationItem { key: key.into(), prefix: String::new(), locator: String::new() };
                Inline::new(InlineKind::Citation(Citation { items: vec![item], form: CitationForm::Parenthetical }))
            }
            None => Inline::run(piece, CharStyle::default()),
        });
        decker_text::markdown::write_on_one_line(&Text::from_inlines(gather(cut(inlines.collect(), &names), &[])))
    }

    #[test]
    fn runs_joined_by_another_program_are_cut_where_the_export_cut_them() {
        assert_eq!(read(&["As Doe [", "→doe", "] says."]), "As @doe says.");
        assert_eq!(read(&["As Doe [", "→doe", ", p. 3] or [", "→roe", "]."]), "As @doe [p. 3] or [@roe].");
        assert_eq!(
            read(&["It is [", "→doe", ", p. 3, ", "→roe", "], [", "→doe", "]."]),
            "It is [@doe, p. 3; @roe], [@doe]."
        );
        assert_eq!(read(&["In [", "→doe", "], and in a book [", "→roe", "]."]), "In [@doe], and in a book [@roe].");
        assert_eq!(read(&["It is (see ", "→doe", "; ", "→roe", ") (so)."]), "It is [see @doe; @roe] (so).");
        assert_eq!(read(&["By Doe [", "→doe", "]; Roe [", "→roe", "]."]), "By [@doe; @roe].");
    }

    #[test]
    fn words_of_the_person_before_a_bracket_stay() {
        // At the end of a paragraph these are the runs of a citation in the sentence, but for the name.
        assert_eq!(read(&["As shown by others [", "→doe", "]"]), "As shown by others [@doe]");
        assert_eq!(read(&["See ", "→doe", " and more"]), "See [@doe] and more");
    }
}
