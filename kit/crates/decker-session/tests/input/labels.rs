//! Labels: given when something is referred to, changed with what refers to it, refused when
//! the name is taken.

use decker_doc::edit::Command;
use decker_session::{Input, OpenDocument, DOCUMENT_FILE};

use super::{block, caret_at, open, type_in};

#[test]
fn what_has_no_label_gets_one_when_it_is_referred_to() {
    let (_place, mut open) = open("See .\n\n$$ x $$\n");
    caret_at(&mut open, 0, 4);
    type_in(&mut open, "@eq");
    let offers = open.names().after_at("eq", 5);
    assert_eq!(offers[0].candidate.insert, "eq:main");
    assert!(open.input(Input::Complete { back: 3, offer: offers[0].clone() }).expect("completed"));
    type_in(&mut open, " first");
    assert_eq!(open.source().expect("source"), "See @eq:main first.\n\n$$ x $$ {#eq:main}\n");
    // The reference and the label are one step.
    open.input(Input::Undo).expect("undone");
    open.input(Input::Undo).expect("undone");
    assert_eq!(open.source().expect("source"), "See \\@eq.\n\n$$ x $$\n");
}

#[test]
fn a_label_is_not_the_key_of_an_entry_and_what_refers_to_it_follows() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let text = "+++\nbibliography = [\"r.bib\"]\n+++\n\nSee @eq:one.\n\n$$ x $$ {#eq:one}\n";
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("written");
    std::fs::write(place.path().join("r.bib"), "@book{knuth1984, title = {T}}").expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opened");
    let equation = block(&open, 1);
    let label = |label: &str| Command::SetLabel { block: equation, picture: None, label: Some(label.into()) };
    let refused = open.run(label("knuth1984"), None).expect_err("a key").to_string();
    assert_eq!(refused, "Could not change the label: \"knuth1984\" is a citation key. Choose another label.");
    open.run(label("eq:first"), None).expect("renamed");
    assert!(open.source().expect("source").ends_with("See @eq:first.\n\n$$ x $$ {#eq:first}\n"));
    assert_eq!(open.undo_name(), Some("Rename label"));
}

#[test]
fn the_label_decker_would_give_is_known_for_a_block_and_for_its_panels() {
    let (_place, open) =
        open("# Wave tank\n\n$$ x $$\n\n::: {.subfigures}\n![](a.png)\n![](b.png)\n\nThe tank.\n:::\n\nWords.\n");
    let hints = |rank: usize| open.label_hints(block(&open, rank));
    assert_eq!(hints(1).block, "eq:wave-tank");
    assert_eq!(
        (hints(2).block.as_str(), hints(2).panels),
        ("fig:the-tank", vec!["fig:the-tank-a".to_string(), "fig:the-tank-b".to_string()])
    );
    assert_eq!(hints(3), decker_session::LabelHints::default());
}
