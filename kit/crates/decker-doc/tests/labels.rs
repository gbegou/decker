//! Changing a label: the cross-references follow, in one step that one undo takes back, and
//! a label that would break them is refused with the reason.

use std::collections::BTreeSet;

use decker_doc::edit::{Editor, Stamp};
use decker_doc::{format, Document};

/// A paper that refers to its figure from a text, a note, a caption, a cell and the abstract.
const PAPER: &str = "+++\ntitle = \"T\"\nabstract = \"See @fig:tank.\"\n+++\n\n\
    See @fig:tank.^[And -@fig:tank.]\n\n![The tank.](a.png){#fig:tank}\n\n\
    ::: {#fig:two .subfigures}\n![P](a.png){#fig:two-a}\n![Q, as in @fig:two-a](b.png)\n\nLike @fig:tank.\n:::\n\n\
    | a |\n|---|\n| @fig:tank |\n\n: T. {#tab:t}\n";

/// The document of a text.
fn read(text: &str) -> Document {
    format::read(text, &BTreeSet::new()).expect("a document")
}

/// A document as its file.
fn write(document: &Document) -> String {
    format::write(document).expect("written")
}

/// What setting a label says, in a document whose first block is the one labeled.
fn refused(text: &str, label: Option<&str>) -> String {
    let mut document = read(text);
    let before = document.clone();
    let block = document.blocks()[0].id;
    let said = Editor::new(&mut document, Stamp::default()).set_label(block, None, label).expect_err("refused");
    assert_eq!(document, before, "nothing is changed");
    said.to_string()
}

#[test]
fn every_cross_reference_follows_the_label_and_one_undo_takes_them_back() {
    let mut document = read(PAPER);
    let before = write(&document);
    let (block, _) = document.labeled("fig:tank").expect("the figure");
    let change = Editor::new(&mut document, Stamp::default()).set_label(block, None, Some("fig:basin")).expect("done");
    let after = write(&document);
    assert_eq!(after, before.replace("fig:tank", "fig:basin"));
    assert_eq!(after.matches("fig:basin").count(), 6, "{after}");
    assert_eq!(change.undo.name, "Rename label");
    document.apply_all(change.undo).expect("undone");
    assert_eq!(write(&document), before);
}

#[test]
fn the_label_of_a_panel_is_changed_with_what_refers_to_it() {
    let mut document = read(PAPER);
    let (block, picture) = document.labeled("fig:two-a").expect("the panel");
    assert_eq!(picture, Some(0));
    Editor::new(&mut document, Stamp::default()).set_label(block, picture, Some("fig:left")).expect("done");
    let after = write(&document);
    assert!(
        after.contains("{#fig:left}") && after.contains("as in @fig:left") && after.contains("{#fig:two"),
        "{after}"
    );
}

#[test]
fn renaming_is_not_a_tracked_change() {
    let mut document = read("# One {#sec:a}\n\nSee @sec:a.\n");
    document.meta.track_changes = true;
    let block = document.blocks()[0].id;
    Editor::new(&mut document, Stamp::default()).set_label(block, None, Some("sec:b")).expect("done");
    assert!(decker_doc::review(&document).changes.is_empty());
}

#[test]
fn a_label_that_would_break_a_reference_is_refused_with_the_reason() {
    let text = "# One {#sec:a}\n\nSee @sec:a.\n\n![T.](t.png){#fig:tank}\n";
    assert_eq!(
        refused(text, Some("eq a")),
        "Could not change the label: \"eq a\" has a space. Use letters, digits and : . _ - only."
    );
    assert_eq!(
        refused(text, Some("x/y")),
        "Could not change the label: \"x/y\" has a \"/\". Use letters, digits and : . _ - only."
    );
    assert_eq!(
        refused(text, Some("sec:")),
        "Could not change the label: \"sec:\" has \":\" at its end. A label starts and ends with a letter or a digit."
    );
    assert_eq!(
        refused(text, Some("fig:tank")),
        "Could not change the label: another figure is labeled \"fig:tank\". Choose another label."
    );
    assert_eq!(
        refused(text, None),
        "Could not remove the label: a cross-reference uses it. Change or delete it first."
    );
    let twice = "# One {#sec:a}\n\nSee @sec:a and @sec:a.\n";
    assert_eq!(
        refused(twice, Some("")),
        "Could not remove the label: 2 cross-references use it. Change or delete them first."
    );
}

#[test]
fn a_label_nothing_refers_to_can_be_removed_and_accents_are_taken() {
    let mut document = read("# One {#sec:a}\n");
    let block = document.blocks()[0].id;
    let mut editor = Editor::new(&mut document, Stamp::default());
    editor.set_label(block, None, Some("sec:été")).expect("accents are letters");
    editor.set_label(block, None, None).expect("nothing uses it");
    assert_eq!(document.labels().len(), 0);
}

#[test]
fn of_two_things_with_one_label_the_references_stay_with_the_first() {
    let mut document = read("# One {#sec:a}\n\n# Two {#sec:a}\n\nSee @sec:a.\n");
    let second = document.blocks()[1].id;
    Editor::new(&mut document, Stamp::default()).set_label(second, None, Some("sec:b")).expect("done");
    assert!(write(&document).ends_with("# One {#sec:a}\n\n# Two {#sec:b}\n\nSee @sec:a.\n"));
}
