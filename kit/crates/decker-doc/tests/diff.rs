//! Tests of the comparison of two documents: what changed is shown as tracked changes
//! that, accepted, give the new document and, rejected, the old one.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::edit::{Decision, Editor, Scope, Stamp};
use decker_doc::{diff, Block, BlockAttrs, BlockKind, Document, Equation, Heading, Paragraph, Part, Table};
use decker_text::{Change, Text};
use proptest::prelude::*;

fn paragraph(text: &str) -> BlockKind {
    BlockKind::Paragraph(Paragraph { text: Text::plain(text) })
}

fn heading(text: &str) -> BlockKind {
    BlockKind::Heading(Heading { text: Text::plain(text), ..Heading::default() })
}

fn equation(source: &str) -> BlockKind {
    BlockKind::Equation(Equation { source: source.into(), numbered: true, ..Equation::default() })
}

fn document(kinds: Vec<BlockKind>) -> Document {
    let mut document = Document::new();
    kinds.into_iter().for_each(|kind| {
        document.push(kind);
    });
    document
}

fn ana() -> Stamp {
    Stamp { author: "Ana".into(), date: "2026-12-07T14:30:00Z".into() }
}

/// A text with its tracked changes shown: `{+inserted+}`, `{-deleted-}`.
fn shown(text: &Text) -> String {
    let mut shown = String::new();
    let mut place = 0;
    let plain: Vec<char> = text.to_plain().chars().collect();
    for inline in text.inlines() {
        let piece: String = plain[place..place + inline.len()].iter().collect();
        place += inline.len();
        match inline.revision.as_ref().map(|revision| revision.change) {
            Some(Change::Inserted) => shown.push_str(&format!("{{+{piece}+}}")),
            Some(Change::Deleted) => shown.push_str(&format!("{{-{piece}-}}")),
            None => shown.push_str(&piece),
        }
    }
    shown
}

/// Each block as a line: `+` or `-` when the whole block is inserted or deleted, then its
/// body with its changes shown.
fn outline(document: &Document) -> Vec<String> {
    let line = |block: &Block| {
        let sign = match block.attrs.revision.as_ref().map(|revision| revision.change) {
            Some(Change::Inserted) => "+ ",
            Some(Change::Deleted) => "- ",
            None => "",
        };
        let body = match &block.kind {
            BlockKind::Equation(equation) => format!("$$ {} $$", equation.source),
            kind => kind.text(&Part::Body).map(shown).unwrap_or_else(|| "(other)".to_string()),
        };
        format!("{sign}{body}")
    };
    document.blocks().iter().map(line).collect()
}

/// What a document holds, without the ids of its blocks.
fn content(document: &Document) -> Vec<(&BlockAttrs, &BlockKind)> {
    document.blocks().iter().map(|block| (&block.attrs, &block.kind)).collect()
}

#[test]
fn the_same_document_has_no_change() {
    let before = document(vec![heading("Tides"), paragraph("The moon pulls."), equation("F = m a")]);
    let compared = diff(&before, &before, &ana());
    assert_eq!(content(&compared), content(&before));
}

#[test]
fn words_changed_in_a_paragraph_are_shown_in_it() {
    let before = document(vec![heading("Tides"), paragraph("The moon pulls the deep water."), paragraph("End.")]);
    let after = document(vec![heading("Tides"), paragraph("The moon pulls the cold water gently."), paragraph("End.")]);
    let compared = diff(&before, &after, &ana());
    assert_eq!(outline(&compared), ["Tides", "The moon pulls the {-deep-}{+cold+} water{+ gently+}.", "End."]);
    let BlockKind::Paragraph(changed) = &compared.blocks()[1].kind else { panic!("a paragraph") };
    assert_eq!(changed.text.revisions()[0].1.author, "Ana");
}

#[test]
fn blocks_added_and_removed_are_marked_as_a_whole() {
    let before = document(vec![paragraph("One."), paragraph("An old paragraph that goes."), equation("a = b")]);
    let after = document(vec![paragraph("One."), equation("a = c"), paragraph("Something new and unrelated.")]);
    let compared = diff(&before, &after, &ana());
    assert_eq!(
        outline(&compared),
        ["One.", "- An old paragraph that goes.", "- $$ a = b $$", "+ $$ a = c $$", "+ Something new and unrelated."]
    );
}

#[test]
fn a_paragraph_added_before_an_edited_one_does_not_hide_the_edit() {
    let before = document(vec![paragraph("The moon pulls the deep water.")]);
    let after = document(vec![paragraph("A word first."), paragraph("The moon pulls the cold water.")]);
    let compared = diff(&before, &after, &ana());
    assert_eq!(outline(&compared), ["+ A word first.", "The moon pulls the {-deep-}{+cold+} water."]);
}

#[test]
fn the_cells_of_a_table_of_the_same_shape_are_compared_one_by_one() {
    let table = |cell: &str| {
        let mut table = Table::new(2, 2);
        table.rows[1][0] = Text::plain(cell);
        BlockKind::Table(table)
    };
    let compared = diff(&document(vec![table("12 m")]), &document(vec![table("15 m")]), &ana());
    let cell = compared.text(compared.blocks()[0].id, &Part::Cell { row: 1, column: 0 }).unwrap();
    assert_eq!(shown(cell), "{-12-}{+15+} m");
    // A table that changed shape is replaced.
    let wider = BlockKind::Table(Table::new(2, 3));
    let compared = diff(&document(vec![table("12 m")]), &document(vec![wider]), &ana());
    assert_eq!(outline(&compared), ["- (other)", "+ (other)"]);
}

#[test]
fn a_heading_that_changes_level_and_words_is_still_one_heading() {
    let deeper = BlockKind::Heading(Heading { level: 2, text: Text::plain("The spring tides"), ..Heading::default() });
    let compared = diff(&document(vec![heading("The tides")]), &document(vec![deeper]), &ana());
    assert_eq!(outline(&compared), ["The {+spring +}tides"]);
    let BlockKind::Heading(heading) = &compared.blocks()[0].kind else { panic!("a heading") };
    assert_eq!(heading.level, 2);
}

/// A few words, from a small set so that texts often share some.
fn words() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        proptest::sample::select(vec!["the", "deep", "cold", "water", "moon", "pulls", "."]),
        0..8,
    )
    .prop_map(|words| words.join(" "))
}

/// A document of headings, paragraphs and formulas.
fn random_document() -> impl Strategy<Value = Document> {
    let kind = prop_oneof![
        4 => words().prop_map(|text| paragraph(&text)),
        1 => words().prop_map(|text| heading(&text)),
        1 => proptest::sample::select(vec!["a = b", "x^2"]).prop_map(equation),
    ];
    proptest::collection::vec(kind, 0..8).prop_map(document)
}

/// The bodies of the blocks, as plain text.
fn bodies(document: &Document) -> Vec<String> {
    document.blocks().iter().map(|block| block.kind.text(&Part::Body).map(Text::to_plain).unwrap_or_default()).collect()
}

proptest! {
    #[test]
    fn accepting_gives_the_new_document_and_rejecting_the_old(before in random_document(), after in random_document()) {
        let compared = diff(&before, &after, &ana());
        let mut accepted = compared.clone();
        Editor::new(&mut accepted, ana()).decide(&Scope::All, Decision::Accept).unwrap();
        prop_assert_eq!(content(&accepted), content(&after));
        let mut rejected = compared;
        Editor::new(&mut rejected, ana()).decide(&Scope::All, Decision::Reject).unwrap();
        prop_assert_eq!(bodies(&rejected), bodies(&before));
    }
}
