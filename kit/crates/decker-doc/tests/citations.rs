//! Renaming the key of an entry changes every citation of it, in texts and in notes, as one
//! step that one undo takes back.

use decker_doc::edit::{Command, Editor, Stamp};
use decker_doc::{BlockKind, Document, Paragraph};
use decker_text::{CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind, Text};

/// A citation of the entries `keys`, the first with a locator.
fn cite(keys: &[&str]) -> Inline {
    let items = keys
        .iter()
        .enumerate()
        .map(|(at, key)| CitationItem {
            key: (*key).into(),
            locator: if at == 0 { "p. 3".into() } else { String::new() },
            ..CitationItem::default()
        })
        .collect();
    Inline::new(InlineKind::Citation(Citation { items, form: CitationForm::default() }))
}

/// A document: a paragraph citing `a`, then one citing `a` and `b` in a note.
fn document() -> Document {
    let mut document = Document::new();
    let first = Text::from_inlines(vec![Inline::run("See ", CharStyle::default()), cite(&["a"])]);
    document.push(BlockKind::Paragraph(Paragraph { text: first }));
    let note = Inline::note(Text::from_inlines(vec![cite(&["b", "a"])]));
    let second = Text::from_inlines(vec![Inline::run("Also", CharStyle::default()), note, cite(&["c"])]);
    document.push(BlockKind::Paragraph(Paragraph { text: second }));
    document
}

/// The keys cited, in reading order.
fn keys(document: &Document) -> Vec<String> {
    document.citation_uses().into_iter().map(|used| used.key).collect()
}

#[test]
fn every_citation_of_the_key_follows_and_one_undo_takes_them_back() {
    let mut document = document();
    let before = document.clone();
    assert_eq!(keys(&document), ["a", "b", "a", "c"]);
    let change = Editor::new(&mut document, Stamp::default())
        .run(Command::RenameCitations { from: "a".into(), to: "z".into() })
        .expect("the rename applies");
    assert_eq!(keys(&document), ["z", "b", "z", "c"]);
    let first = document.citation_uses().remove(0);
    assert_eq!(first.context, "See @z", "the words around a use come with it");
    document.apply_all(change.undo).expect("the undo applies");
    assert_eq!(document, before);
}

#[test]
fn a_locator_stays_with_the_renamed_citation() {
    let mut document = document();
    Editor::new(&mut document, Stamp::default()).rename_citations("a", "z").expect("applies");
    let Some(block) = document.blocks().first() else { return };
    let Some(text) = block.kind.text(&decker_doc::Part::Body) else { return };
    let InlineKind::Citation(citation) = &text.inlines()[1].kind else { return };
    assert_eq!((citation.items[0].key.as_str(), citation.items[0].locator.as_str()), ("z", "p. 3"));
}
