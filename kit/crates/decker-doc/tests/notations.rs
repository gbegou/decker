//! Renaming a notation changes every formula and acronym that uses it, as one step that one
//! undo takes back; the uses are listed with their places.

use decker_doc::edit::{Command, Editor, Stamp};
use decker_doc::{BlockKind, Document, Equation, Paragraph, UseKind};
use decker_text::{Acronym, AcronymForm, CharStyle, Inline, InlineKind, Text};

/// A displayed formula, a paragraph with a formula in it and an acronym, and a formula
/// that only has the name inside a string.
fn document() -> Document {
    let mut document = Document::new();
    document.push(BlockKind::Equation(Equation {
        source: "velocity * t".into(),
        numbered: false,
        ..Equation::default()
    }));
    let acronym = Inline::new(InlineKind::Acronym(Acronym { key: "dns".into(), form: AcronymForm::Auto }));
    let text = Text::from_inlines(vec![
        Inline::run("With ", CharStyle::default()),
        Inline::math("velocity^2 + p.velocity"),
        acronym,
    ]);
    document.push(BlockKind::Paragraph(Paragraph { text }));
    document.push(BlockKind::Equation(Equation {
        source: "\"velocity\" + velocityb".into(),
        numbered: false,
        ..Equation::default()
    }));
    document
}

/// The sources of the formulas, displayed then in a line.
fn sources(document: &Document) -> Vec<String> {
    let mut sources = Vec::new();
    for block in document.blocks() {
        match &block.kind {
            BlockKind::Equation(equation) => sources.push(equation.source.clone()),
            BlockKind::Paragraph(paragraph) => {
                for inline in paragraph.text.inlines() {
                    if let InlineKind::Math(math) = &inline.kind {
                        sources.push(math.source.clone());
                    }
                }
            }
            _ => {}
        }
    }
    sources
}

#[test]
fn the_uses_are_listed_in_reading_order_with_their_kind() {
    let uses = document().notation_uses(&|word| word == "velocity");
    let kinds: Vec<UseKind> = uses.iter().map(|used| used.kind).collect();
    assert_eq!(kinds, [UseKind::Formula, UseKind::Formula, UseKind::Acronym]);
    assert_eq!(uses[0].context, "velocity * t");
    assert_eq!(uses[2].name, "dns");
}

#[test]
fn every_formula_that_uses_the_name_follows_and_one_undo_takes_them_back() {
    let mut document = document();
    let before = document.clone();
    let change = Editor::new(&mut document, Stamp::default())
        .run(Command::RenameNotation { from: "velocity".into(), to: "speed".into() })
        .expect("the rename applies");
    assert_eq!(sources(&document), ["speed * t", "speed^2 + p.velocity", "\"velocity\" + velocityb"]);
    document.apply_all(change.undo).expect("the undo applies");
    assert_eq!(document, before);
}

#[test]
fn an_acronym_is_renamed_where_it_is_used() {
    let mut document = document();
    Editor::new(&mut document, Stamp::default()).rename_notation("dns", "les").expect("applies");
    let used: Vec<String> = document.notation_uses(&|_| false).into_iter().map(|used| used.name).collect();
    assert_eq!(used, ["les"]);
}
