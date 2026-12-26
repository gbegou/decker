//! The bibliography manager's changes, on an open document: the file on the disk, the
//! citations of the text, and one step of undo for each.

use std::path::Path;

use decker_session::{
    bib_entries, BibChange, BibEntryEdit, BibEntryField, BibliographyError, OpenDocument, DOCUMENT_FILE,
};
use decker_typeset::Engine;

/// A folder with a document in it, removed when the value is dropped.
fn folder(text: &str) -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("the document is written");
    place
}

/// Opens the document of a folder.
fn open(place: &Path) -> OpenDocument {
    OpenDocument::open(place, "Ana").expect("the document opens").0
}

/// The text of a file of the folder, or nothing when it is not there.
fn on_disk(place: &Path, name: &str) -> String {
    std::fs::read_to_string(place.join(name)).unwrap_or_default()
}

/// A book, as a window sends it.
fn book(key: &str, title: &str) -> BibEntryEdit {
    let field = |name: &str, value: &str| BibEntryField { name: name.into(), value: value.into(), raw: false };
    BibEntryEdit {
        kind: "book".into(),
        key: key.into(),
        fields: vec![field("author", "Knuth, Donald"), field("title", title), field("year", "1984")],
    }
}

/// The citations of a document, as the keys they cite.
fn cited(open: &OpenDocument) -> Vec<String> {
    open.document().citation_uses().into_iter().map(|used| used.key).collect()
}

#[test]
fn the_first_entry_makes_the_file_and_names_it_and_one_undo_takes_both_back() {
    let place = folder("Deep water.\n");
    let mut open = open(place.path());
    let changed = open.change_bibliography(None, BibChange::Put { old: None, entry: book("knuth1984", "The book") });
    assert_eq!(changed.expect("the work is added").file, "references.bib");
    assert!(on_disk(place.path(), "references.bib").contains("@book{knuth1984,"));
    assert_eq!(open.document().meta.bibliography, ["references.bib"]);
    assert_eq!(bib_entries(open.document(), open.companions()).entries.len(), 1);

    open.undo(None).expect("undone").expect("a step");
    assert!(!place.path().join("references.bib").exists(), "the file made for the work is gone");
    assert!(open.document().meta.bibliography.is_empty());
    open.redo(None).expect("redone").expect("a step");
    assert!(on_disk(place.path(), "references.bib").contains("@book{knuth1984,"));
    assert_eq!(open.document().meta.bibliography, ["references.bib"]);
}

#[test]
fn undo_does_not_write_over_what_someone_else_added_to_the_file() {
    let place = folder("Deep water.\n");
    let mut open = open(place.path());
    open.change_bibliography(None, BibChange::Put { old: None, entry: book("knuth1984", "The book") }).expect("added");
    let ours = on_disk(place.path(), "references.bib");
    let theirs = format!("{ours}\n@book{{roe, title = {{Waves}}}}\n");
    std::fs::write(place.path().join("references.bib"), &theirs).expect("written");
    let refused = open.undo(None).expect_err("their entry would be lost").to_string();
    assert_eq!(refused, "Could not undo: another program has changed references.bib since.");
    assert_eq!(on_disk(place.path(), "references.bib"), theirs);
    assert_eq!(open.document().meta.bibliography, ["references.bib"], "nothing is half undone");
    // Without theirs, the step is there still, and so is the one that does it again.
    std::fs::write(place.path().join("references.bib"), &ours).expect("written");
    open.undo(None).expect("undone").expect("a step");
    std::fs::write(place.path().join("references.bib"), &theirs).expect("written");
    open.redo(None).expect_err("their file would be lost");
    assert_eq!(on_disk(place.path(), "references.bib"), theirs);
}

#[test]
fn renaming_a_key_changes_the_file_and_every_citation_in_one_step() {
    let place = folder("+++\nbibliography = [\"r.bib\"]\n+++\n\nSee [@old] and [@old, p. 3] and [@other].\n");
    let original = "% mine\n@book{old, title = {T}, year = 1984}\n\n@book{other, title = {U}}\n";
    std::fs::write(place.path().join("r.bib"), original).expect("written");
    let mut open = open(place.path());
    assert_eq!(cited(&open), ["old", "old", "other"]);

    let rename = BibChange::Rename { key: "old".into(), new_key: "new".into() };
    open.change_bibliography(None, rename).expect("renamed");
    assert_eq!(cited(&open), ["new", "new", "other"]);
    assert_eq!(on_disk(place.path(), "r.bib"), original.replace("{old,", "{new,"));
    open.save().expect("saved");
    assert!(on_disk(place.path(), DOCUMENT_FILE).contains("@new"));

    open.undo(None).expect("undone");
    assert_eq!(cited(&open), ["old", "old", "other"]);
    assert_eq!(on_disk(place.path(), "r.bib"), original);
    assert_eq!(bib_entries(open.document(), open.companions()).uncited, Vec::<String>::new());
}

#[test]
fn changing_an_entry_deleting_and_duplicating_leave_the_rest_of_the_file_alone() {
    let place = folder("+++\nbibliography = [\"r.bib\"]\n+++\n\nSee [@a].\n");
    let original = "% top\n@string{x = \"y\"}\n@book{a, title = {A}}\n\n@book{b, title = {B}}\n";
    std::fs::write(place.path().join("r.bib"), original).expect("written");
    let mut open = open(place.path());

    let edit = BibChange::Put { old: Some("b".into()), entry: book("b", "Bee") };
    open.change_bibliography(None, edit).expect("changed");
    let text = on_disk(place.path(), "r.bib");
    assert!(text.starts_with("% top\n@string{x = \"y\"}\n@book{a, title = {A}}\n\n@book{b,"), "{text}");

    open.change_bibliography(None, BibChange::Duplicate { key: "a".into() }).expect("duplicated");
    assert!(on_disk(place.path(), "r.bib").contains("@book{aa,"));
    open.change_bibliography(None, BibChange::Remove { key: "aa".into() }).expect("removed");
    open.change_bibliography(None, BibChange::Remove { key: "b".into() }).expect("removed");
    assert_eq!(on_disk(place.path(), "r.bib"), "% top\n@string{x = \"y\"}\n@book{a, title = {A}}\n\n");
    for _ in 0..4 {
        open.undo(None).expect("undone");
    }
    assert_eq!(on_disk(place.path(), "r.bib"), original);
}

#[test]
fn the_list_says_what_is_missing_what_is_never_cited_and_what_is_cited_but_unknown() {
    let place = folder("+++\nbibliography = [\"r.bib\"]\n+++\n\nSee [@a] and [@lost].\n");
    std::fs::write(place.path().join("r.bib"), "@book{a, title = {A}}\n@article{b, title = {B}, author = {X}}\n")
        .expect("written");
    let open = open(place.path());
    let listed = bib_entries(open.document(), open.companions());
    assert_eq!(
        (listed.uncited.as_slice(), listed.unknown.as_slice()),
        (["b".to_string()].as_slice(), ["lost".to_string()].as_slice())
    );
    assert_eq!(listed.entries[0].missing, ["author", "publisher", "year"]);
    assert_eq!(listed.entries[0].uses.len(), 1);
    assert_eq!(listed.entries[0].uses[0].context, "See @a and ·.");
}

#[test]
fn importing_reports_duplicates_and_a_bad_key_changes_nothing() {
    let place = folder("Deep.\n");
    let mut open = open(place.path());
    let text = "@book{a, title = {A}, doi = {10.1/x}}\n@book{a2, title = {Another}, doi = {10.1/X}}";
    let changed = open.change_bibliography(None, BibChange::Import { text: text.into() }).expect("imports");
    let report = changed.import.expect("a report");
    assert_eq!((report.added.len(), report.duplicates.len()), (1, 1));

    let bad = BibChange::Put { old: None, entry: book("a b", "T") };
    assert!(matches!(open.change_bibliography(None, bad), Err(BibliographyError::Bib(_))));
    let again = open.change_bibliography(None, BibChange::Import { text: text.into() }).expect("imports");
    assert_eq!(again.import.expect("a report").added.len(), 0);
    assert_eq!(bib_entries(open.document(), open.companions()).entries.len(), 1);
    open.refresh(&Engine::new());
}

#[test]
fn a_hayagriva_file_is_left_alone() {
    let place = folder("+++\nbibliography = [\"r.yml\"]\n+++\n\nSee [@a].\n");
    std::fs::write(place.path().join("r.yml"), "a:\n  type: book\n").expect("written");
    let mut open = open(place.path());
    let add = BibChange::Put { old: None, entry: book("b", "B") };
    let changed = open.change_bibliography(Some("r.yml"), add);
    assert!(matches!(changed, Err(BibliographyError::NotBibtex(_))));
    assert_eq!(on_disk(place.path(), "r.yml"), "a:\n  type: book\n");
}
