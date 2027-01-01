//! The library: entries cited or copied from it into a document, clashes, differences,
//! keywords kept in the library, and the setting that names the file.

use std::path::Path;

use decker_doc::Position;
use decker_session::{
    bib_entries_with, BibChange, Citable, Input, LibraryChange, LibraryKind, Offered, OnClash, OpenDocument, Selection,
    DOCUMENT_FILE, SETTINGS_FILE,
};

/// The library: two entries, one with keywords, written by hand.
const LIBRARY: &str = "% library\n@book{knuth1984,\n\ttitle = {The TeXbook},\n\tauthor = {Knuth, Donald},\n\tkeywords = {typesetting; Flow},\n\tyear = 1984\n}\n\n@article{lamport1986, title = {LaTeX}, author = {Lamport, Leslie}, year = 1986, keywords = {flow}}\n";

/// A document with a bibliography `r.bib`, a library, and a settings folder naming it.
struct Rig {
    /// The document's folder.
    place: tempfile::TempDir,
    /// The settings folder.
    config: tempfile::TempDir,
    /// The library's folder.
    shelf: tempfile::TempDir,
    /// The open document.
    open: OpenDocument,
}

/// Makes the rig: the document text and what `r.bib` holds.
fn rig(text: &str, bib: &str) -> Rig {
    let place = tempfile::tempdir().expect("a folder");
    let config = tempfile::tempdir().expect("a folder");
    let shelf = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("written");
    std::fs::write(place.path().join("r.bib"), bib).expect("written");
    std::fs::write(shelf.path().join("library.bib"), LIBRARY).expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    let path = shelf.path().join("library.bib").to_string_lossy().into_owned();
    open.choose_library(LibraryKind::Bibliography, Some(&path)).expect("chosen");
    open.library_view(false);
    Rig { place, config, shelf, open }
}

/// The text of a file.
fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Puts the caret in the first paragraph.
fn caret(open: &mut OpenDocument) {
    let at = Position::body(open.document().blocks()[0].id, 0);
    open.input(Input::Select(Selection::caret(at))).expect("selected");
}

/// The keys the document cites.
fn cited(open: &OpenDocument) -> Vec<String> {
    open.document().citation_uses().into_iter().map(|used| used.key).collect()
}

const DOC: &str = "+++\nbibliography = [\"r.bib\"]\n+++\n\nHello.\n";

#[test]
fn the_setting_is_kept_in_the_settings_folder_and_the_library_is_listed() {
    let mut rig = rig(DOC, "@book{lamport1986, title = {Other}, year = 1986}\n");
    assert!(text(&rig.config.path().join(SETTINGS_FILE)).contains("library.bib"));
    let view = rig.open.library_view(false);
    assert_eq!(view.entries.len(), 2);
    let knuth = &view.entries[0];
    assert_eq!(
        (knuth.key.as_str(), knuth.authors.clone(), knuth.presence.in_document, knuth.presence.differs),
        ("knuth1984", vec!["Knuth".to_string()], false, false)
    );
    assert_eq!(knuth.keywords, ["typesetting", "Flow"]);
    assert!(view.entries[1].presence.in_document && view.entries[1].presence.differs, "same key, other content");
    assert_eq!(view.similar, [["Flow", "flow"]]);
    let listed = bib_entries_with(rig.open.document(), rig.open.companions(), Some(rig.open.library()));
    assert_eq!((listed.entries[0].in_library, listed.entries[0].differs), (Some(true), true));
}

#[test]
fn citing_from_the_library_copies_the_entry_as_written_and_cites_it_in_one_undo_step() {
    let mut rig = rig(DOC, "% mine\n");
    caret(&mut rig.open);
    let change = BibChange::FromLibrary { keys: vec!["knuth1984".into()], clash: OnClash::Ask, cite: true };
    let done = rig.open.change_bibliography(None, change).expect("cited");
    assert_eq!(done.copied, ["knuth1984"]);
    let entry = "@book{knuth1984,\n\ttitle = {The TeXbook},\n\tauthor = {Knuth, Donald},\n\tkeywords = {typesetting; Flow},\n\tyear = 1984\n}\n";
    assert!(text(&rig.place.path().join("r.bib")).contains(entry), "{}", text(&rig.place.path().join("r.bib")));
    assert_eq!(cited(&rig.open), ["knuth1984"]);
    rig.open.undo(None).expect("undone");
    assert_eq!(text(&rig.place.path().join("r.bib")), "% mine\n");
    assert!(cited(&rig.open).is_empty(), "the citation went with the entry");
    rig.open.redo(None).expect("redone");
    assert_eq!(cited(&rig.open), ["knuth1984"]);
}

#[test]
fn an_entry_of_the_library_is_offered_after_an_at_and_cited_in_one_undo_step() {
    let mut rig = rig(DOC, "% mine\n");
    caret(&mut rig.open);
    rig.open.input(Input::Type("@knu".into())).expect("typed");
    assert_eq!(rig.open.names().citable(), Citable::InLibrary, "the list says to go on typing");
    let offer = rig.open.names().after_at("knu", 5).remove(0);
    assert_eq!((offer.kind, offer.candidate.insert.as_str()), (Offered::LibraryEntry, "knuth1984"));
    rig.open.input(Input::Complete { back: 4, offer }).expect("cited");
    assert_eq!(cited(&rig.open), ["knuth1984"]);
    assert_eq!(rig.open.names().citable(), Citable::Entries);
    assert!(text(&rig.place.path().join("r.bib")).contains("The TeXbook"));
    rig.open.undo(None).expect("undone");
    assert_eq!(text(&rig.place.path().join("r.bib")), "% mine\n");
    assert!(rig.open.document().blocks()[0].kind.text(&decker_doc::Part::Body).unwrap().to_plain().contains("@knu"));
}

#[test]
fn a_notation_and_an_acronym_of_the_library_are_offered_after_an_at_and_copied_in_one_undo_step() {
    let mut rig = rig(DOC, "");
    let file = rig.config.path().join("mine.toml");
    std::fs::write(
        &file,
        "[acronyms.wec]\nshort = 'WEC'\nlong = 'wave energy converter'\n\n[notations.weight]\nsymbol = 'W'\n",
    )
    .expect("written");
    rig.open.choose_library(decker_session::LibraryKind::Notations, Some(&file.to_string_lossy())).expect("chosen");
    let notations = rig.place.path().join("notations.toml");
    for (typed, kind) in [("wec", Offered::LibraryAcronym), ("weig", Offered::LibraryNotation)] {
        caret(&mut rig.open);
        rig.open.input(Input::Type(format!("@{typed}"))).expect("typed");
        let offer = rig.open.names().after_at(typed, 5).remove(0);
        assert_eq!(offer.kind, kind);
        let name = offer.candidate.insert.clone();
        rig.open.input(Input::Complete { back: typed.len() + 1, offer }).expect("put in the text");
        let inlines = rig.open.document().blocks()[0].kind.text(&decker_doc::Part::Body).unwrap().inlines().to_vec();
        let put = inlines.iter().any(|one| match &one.kind {
            decker_text::InlineKind::Acronym(acronym) => acronym.key == name,
            decker_text::InlineKind::Math(math) => math.source == name,
            _ => false,
        });
        assert!(put, "{inlines:?}");
        assert!(text(&notations).contains(&name), "copied into the document");
        // The document has it from now on.
        assert!(!rig.open.names().after_at(typed, 5).iter().any(|one| one.kind == kind));
        rig.open.undo(None).expect("undone");
        assert!(!notations.exists() || !text(&notations).contains(&name));
        rig.open.undo(None).expect("undone");
    }
}

#[test]
fn a_clash_is_reported_and_left_unless_the_librarys_entry_is_taken() {
    let mine = "@book{knuth1984, title = {Mine}}\n";
    let mut rig = rig(DOC, mine);
    let ask = |clash| BibChange::FromLibrary { keys: vec!["knuth1984".into()], clash, cite: false };
    let done = rig.open.change_bibliography(None, ask(OnClash::Ask)).expect("asked");
    assert_eq!((done.clashes, done.copied), (vec!["knuth1984".to_string()], Vec::<String>::new()));
    assert_eq!(text(&rig.place.path().join("r.bib")), mine);
    let done = rig.open.change_bibliography(None, ask(OnClash::Replace)).expect("asked");
    assert_eq!(done.copied, ["knuth1984"]);
    assert!(text(&rig.place.path().join("r.bib")).contains("The TeXbook"));
    // Now the two are the same: nothing to copy.
    let done = rig.open.change_bibliography(None, ask(OnClash::Replace)).expect("asked");
    assert!(done.copied.is_empty() && done.clashes.is_empty());
}

#[test]
fn both_entries_of_one_key_are_kept_and_the_one_that_comes_is_cited_by_its_new_key() {
    let mut rig = rig(DOC, "@book{knuth1984, title = {Mine}}\n");
    caret(&mut rig.open);
    let ask = |clash| BibChange::FromLibrary { keys: vec!["knuth1984".into()], clash, cite: true };
    let done = rig.open.change_bibliography(None, ask(OnClash::KeepBoth)).expect("cited");
    assert_eq!(done.told_apart, [("knuth1984".to_string(), "knuth1984texbook".to_string())]);
    let bib = text(&rig.place.path().join("r.bib"));
    assert!(bib.contains("{Mine}") && bib.contains("@book{knuth1984texbook,\n\ttitle = {The TeXbook}"), "{bib}");
    assert_eq!(cited(&rig.open), ["knuth1984texbook"]);
    // Asked again, it is known: no question, and no second copy.
    let done = rig.open.change_bibliography(None, ask(OnClash::Ask)).expect("cited");
    assert!(done.clashes.is_empty() && done.copied.is_empty(), "{done:?}");
    assert_eq!(cited(&rig.open), ["knuth1984texbook", "knuth1984texbook"]);
}

#[test]
fn a_document_takes_the_keys_the_library_changed_in_one_step() {
    let text_of = "+++\nbibliography = [\"r.bib\", \"s.bib\"]\n+++\n\nSee [@a; @b], @a and [@gone].\n";
    let mut rig = rig(text_of, "@misc{a, title = {A}}\n@misc{taken, title = {T}}\n@misc{c, title = {C}}\n");
    std::fs::write(rig.place.path().join("s.bib"), "@misc{b, title = {B}, crossref = {b2}}\n").expect("written");
    rig.open.look_outside();
    let pairs = [("a", "alpha"), ("b", "beta"), ("c", "taken"), ("gone", "there"), ("never", "x")];
    let keys = pairs.map(|(from, to)| (from.to_string(), to.to_string())).to_vec();
    let done = rig.open.change_bibliography(None, BibChange::RenameMany { keys }).expect("renamed");
    assert_eq!((done.count, done.clashes), (3, vec!["c".to_string()]));
    assert_eq!(cited(&rig.open), ["alpha", "beta", "alpha", "there"]);
    let files = |rig: &Rig| ["r.bib", "s.bib"].map(|name| text(&rig.place.path().join(name)));
    let [first, second] = files(&rig);
    assert!(first.contains("@misc{alpha,") && first.contains("@misc{c,") && second.contains("@misc{beta,"));
    rig.open.undo(None).expect("undone");
    assert_eq!(cited(&rig.open), ["a", "b", "a", "gone"]);
    let [first, second] = files(&rig);
    assert!(first.contains("@misc{a,") && second.contains("@misc{b,"), "one step for all of it");
}

#[test]
fn entries_the_document_never_cites_are_removed_in_one_step() {
    let bib = "@book{a, title = {A}}\n@book{b, title = {B}}\n@book{c, title = {C}}\n";
    let mut rig = rig("+++\nbibliography = [\"r.bib\"]\n+++\n\nSee [@b].\n", bib);
    let done = rig.open.change_bibliography(None, BibChange::RemoveUncited).expect("removed");
    assert_eq!(done.count, 2);
    assert_eq!(text(&rig.place.path().join("r.bib")), "@book{b, title = {B}}\n");
    rig.open.undo(None).expect("undone");
    assert_eq!(text(&rig.place.path().join("r.bib")), bib);
}

#[test]
fn keywords_renamed_in_the_library_and_in_the_document_each_in_their_own_file() {
    let mut rig = rig(DOC, "@book{a, keywords = {Flow, x}}\n@book{b, title = {B}}\n");
    let done = rig
        .open
        .change_library(LibraryChange::RenameKeyword { from: "Flow".into(), to: "flow".into() })
        .expect("renamed");
    assert_eq!(done.count, 1);
    let library = text(&rig.shelf.path().join("library.bib"));
    assert!(library.contains("keywords = {typesetting; flow}") && library.starts_with("% library\n"), "{library}");
    let done = rig
        .open
        .change_bibliography(None, BibChange::RenameKeyword { from: "Flow".into(), to: "flow".into() })
        .expect("renamed");
    assert_eq!(done.count, 1);
    assert_eq!(text(&rig.place.path().join("r.bib")), "@book{a, keywords = {flow, x}}\n@book{b, title = {B}}\n");
    rig.open.undo(None).expect("undone");
    assert!(text(&rig.place.path().join("r.bib")).contains("{Flow, x}"));
    assert!(
        text(&rig.shelf.path().join("library.bib")).contains("typesetting; flow"),
        "the library is outside the undo history"
    );
}

#[test]
fn an_entry_of_the_document_is_sent_to_the_library_and_the_rest_of_the_library_is_not_rewritten() {
    let mine = "@book{knuth1984,\n  title = {Changed},\n  year = 1984\n}\n@misc{new1, title = {N}}\n";
    let mut rig = rig(DOC, mine);
    let done =
        rig.open.change_library(LibraryChange::Send { keys: vec!["knuth1984".into(), "new1".into()] }).expect("sent");
    assert_eq!(done.count, 2);
    let library = text(&rig.shelf.path().join("library.bib"));
    assert!(library.starts_with("% library\n@book{knuth1984,\n  title = {Changed},"), "{library}");
    assert!(library.contains(
        "@article{lamport1986, title = {LaTeX}, author = {Lamport, Leslie}, year = 1986, keywords = {flow}}"
    ));
    assert!(library.contains("@misc{new1, title = {N}}"));
    assert_eq!(rig.open.change_library(LibraryChange::Send { keys: vec!["new1".into()] }).expect("sent").count, 0);
}

#[test]
fn a_library_that_is_not_there_is_said_not_listed() {
    let mut rig = rig(DOC, "");
    std::fs::remove_file(rig.shelf.path().join("library.bib")).expect("removed");
    let view = rig.open.library_view(true);
    assert!(view.error.is_some() && view.entries.is_empty());
    rig.open.choose_library(LibraryKind::Bibliography, None).expect("cleared");
    assert_eq!(rig.open.library_view(false).path, None);
}
