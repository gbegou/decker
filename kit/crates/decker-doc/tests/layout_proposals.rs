//! Changes proposed for the layout of a document: they wait in the file, are made beside what the person
//! changes, and say when they no longer apply.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_doc::edit::{Decision, Draft, EditError, Editor, Scope, Stamp};
use decker_doc::{format, merge, review, BlockKind, Document, Operation, Paragraph};
use decker_layout::Layout;
use decker_text::Text;
use serde_json::json;

/// A document of one paragraph, with a font size of its own.
fn report() -> Document {
    let mut document = Document::new();
    document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep water.") }));
    document.layout.text.size = decker_layout::Length::points_of(9.0);
    document
}

fn editor(document: &mut Document) -> Editor<'_> {
    Editor::new(document, Stamp { author: "Helper".into(), date: "2026-12-25T10:00:00Z".into() })
}

/// Proposes another layout.
fn propose(document: &mut Document, label: &str, change: impl FnOnce(&mut Layout)) {
    let mut draft = Draft::of(document);
    let mut layout = document.layout.clone();
    change(&mut layout);
    draft.apply(Operation::SetLayout { layout: Box::new(layout) }).expect("applies");
    editor(document).propose(label, &draft).expect("proposed");
}

fn columns(layout: &mut Layout) {
    layout.page.columns = 2;
}

#[test]
fn a_proposed_layout_waits_in_the_file_and_goes_with_what_the_person_changes() {
    let mut document = report();
    let before = document.clone();
    propose(&mut document, "Two columns", columns);
    assert_eq!((&document.layout, document.proposals.len()), (&before.layout, 1));
    let written = format::write(&document).expect("written");
    assert_eq!(format::read(&written, &BTreeSet::new()).expect("read").proposals, document.proposals, "{written}");
    let found = review(&document).layouts;
    let change = &found[0].proposal.changes[0];
    assert_eq!(
        (change.path.join("."), &change.before, &change.to),
        ("page.columns".into(), &Some(json!(1)), &Some(json!(2)))
    );

    let mut justified = document.layout.clone();
    justified.text.justify = !justified.text.justify;
    editor(&mut document).set_layout(justified.clone()).expect("changed");
    let undo = editor(&mut document).decide(&Scope::All, Decision::Accept).expect("accepted").undo;
    assert_eq!((document.layout.page.columns, document.layout.text.justify), (2, justified.text.justify));
    assert!(document.proposals.is_empty());
    document.apply_all(undo).expect("undone");
    assert_eq!((document.layout.page.columns, document.proposals.len()), (1, 1));
    editor(&mut document).decide(&Scope::Layout(1), Decision::Reject).expect("rejected");
    assert_eq!((&document.layout, document.proposals.len()), (&justified, 0));
    let gone = editor(&mut document).decide(&Scope::Layout(1), Decision::Accept);
    assert_eq!(gone.map(drop), Err(EditError::NoProposal(1)));
}

#[test]
fn a_proposed_template_says_its_name_and_not_all_that_comes_with_it() {
    let mut document = report();
    let other = decker_layout::newest_base("JFM").expect("a template").clone();
    propose(&mut document, "For the journal", |layout| layout.clone_from(&other));
    let found = review(&document).layouts;
    let said: Vec<_> = found[0].proposal.changes.iter().map(|one| one.path.join(".")).collect();
    assert_eq!(said, ["base", "text.size"], "the size of its own goes with the old template");
    editor(&mut document).decide(&Scope::All, Decision::Accept).expect("accepted");
    assert_eq!(document.layout, other);
}

#[test]
fn the_last_proposal_of_an_option_counts_and_one_changed_since_is_stale() {
    let mut document = report();
    propose(&mut document, "Two columns", |layout| {
        columns(layout);
        layout.text.justify = !layout.text.justify;
    });
    propose(&mut document, "Two columns again", columns);
    let paths = |rank: usize, of: &Document| -> Vec<String> {
        of.proposals[rank].changes.iter().map(|one| one.path.join(".")).collect()
    };
    assert_eq!((paths(0, &document), paths(1, &document)), (vec!["text.justify".into()], vec!["page.columns".into()]));

    let own =
        Layout { page: decker_layout::Page { columns: 3, ..document.layout.page.clone() }, ..document.layout.clone() };
    editor(&mut document).set_layout(own.clone()).expect("changed");
    assert_eq!(review(&document).layouts.iter().map(|one| one.stale).collect::<Vec<_>>(), [false, true]);
    let refused = editor(&mut document).decide(&Scope::Layout(2), Decision::Accept);
    assert_eq!((refused.map(drop), &document.layout), (Err(EditError::Stale), &own));
}

#[test]
fn a_merge_keeps_the_proposals_of_both_and_drops_one_a_co_author_accepted() {
    let base = report();
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    propose(&mut ours, "Two columns", columns);
    propose(&mut theirs, "Justify", |layout| layout.text.justify = !layout.text.justify);
    let merged = merge(&base, &ours, &theirs, &Stamp::default()).document;
    let said: Vec<_> = merged.proposals.iter().map(|one| (one.id, one.label.as_str())).collect();
    assert_eq!(said, [(1, "Two columns"), (2, "Justify")]);
    let mut accepted = ours.clone();
    editor(&mut accepted).decide(&Scope::All, Decision::Accept).expect("accepted");
    let merged = merge(&ours, &ours, &accepted, &Stamp::default()).document;
    assert_eq!((merged.layout.page.columns, merged.proposals.len()), (2, 0));
}
