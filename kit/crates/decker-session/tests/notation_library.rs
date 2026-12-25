//! The notation library: entries taken into a document with what they need, clashes,
//! differences, entries sent back, and what is added or removed by what the text uses.

use std::path::Path;

use decker_session::{
    notations, EntryEdit, EntryKind, LibraryKind, NotationChange, NotationLibraryChange, OpenDocument, Spelled, Words,
    DOCUMENT_FILE,
};

/// The library file: a style, a group, three notations (one uses another) and an acronym.
const LIBRARY: &str = "languages = ['en', 'fr']\n\n[styles.vect]\ntemplate = 'bold(#1)'\n\n\
[groups.flow]\ntitle = { en = 'Flow', fr = 'Écoulement' }\n\n\
# the thickness, as the library has it\n[notations.thickness]\ngroup = 'flow'\nstyle = 'vect'\nsymbol = 'delta'\n\n\
[notations.reynolds]\nsymbol = 'R_(@{thickness})'\ndescription = { en = 'Reynolds number', fr = 'Nombre de Reynolds' }\n\n\
[notations.mach]\nsymbol = { en = 'Ma', fr = 'M' }\n\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n";

/// A document that uses `mach` and `depth`; its own file lacks `mach`.
const TEXT: &str = "Here $mach$ and $depth$ and @cfd.\n";

/// The document's own file: one notation.
const OWN: &str = "# mine\nversion = 1\nlanguages = [\"en\", \"fr\"]\n\n[notations.depth]\nsymbol = 'h'\n\n[notations.unused]\nsymbol = 'z'\n";

/// A document, a library, and a settings folder naming it.
struct Rig {
    place: tempfile::TempDir,
    shelf: tempfile::TempDir,
    _config: tempfile::TempDir,
    open: OpenDocument,
}

/// Makes the rig with the document's own file `own`.
fn rig(own: &str) -> Rig {
    let place = tempfile::tempdir().expect("a folder");
    let config = tempfile::tempdir().expect("a folder");
    let shelf = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(DOCUMENT_FILE), TEXT).expect("written");
    std::fs::write(place.path().join("notations.toml"), own).expect("written");
    std::fs::write(shelf.path().join("notations.toml"), LIBRARY).expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    let path = shelf.path().join("notations.toml").to_string_lossy().into_owned();
    open.choose_library(LibraryKind::Notations, Some(&path)).expect("chosen");
    open.notation_library_view(false);
    Rig { place, shelf, _config: config, open }
}

/// The text of a file.
fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The document's notation file.
fn own(rig: &Rig) -> String {
    text(&rig.place.path().join("notations.toml"))
}

#[test]
fn the_library_is_listed_with_what_the_document_has() {
    let mut rig = rig(OWN);
    let view = rig.open.notation_library_view(false);
    assert_eq!(view.error, None);
    let names: Vec<&str> = view.entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["thickness", "reynolds", "mach", "cfd"]);
    assert_eq!(view.groups.len(), 1);
    assert!(view.entries.iter().all(|entry| !entry.presence.in_document));
    assert_eq!(view.entries[2].summary, "Ma");
    assert_eq!(view.entries[3].summary, "CFD — computational fluid dynamics");
}

#[test]
fn a_french_document_sees_the_french_forms_of_the_library() {
    let place = tempfile::tempdir().expect("a folder");
    let shelf = tempfile::tempdir().expect("a folder");
    let config = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(DOCUMENT_FILE), format!("+++\nlanguage = \"fr-CA\"\n+++\n\n{TEXT}"))
        .expect("written");
    std::fs::write(shelf.path().join("notations.toml"), LIBRARY).expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    let path = shelf.path().join("notations.toml").to_string_lossy().into_owned();
    open.choose_library(LibraryKind::Notations, Some(&path)).expect("chosen");
    let view = open.notation_library_view(false);
    assert_eq!(view.entries[1].description, "Nombre de Reynolds");
    assert_eq!(view.entries[2].summary, "M");
    // Without a French form, the default one, as on the page.
    assert_eq!(view.entries[3].summary, "CFD — computational fluid dynamics");
}

#[test]
fn an_entry_comes_with_its_dependencies_in_one_step_of_undo() {
    let mut rig = rig(OWN);
    let done = rig
        .open
        .change_notations(NotationChange::FromLibrary { names: vec!["reynolds".into()], replace: false, insert: false })
        .expect("copied");
    assert_eq!(done.copied, ["vect", "thickness", "reynolds"]);
    let now = own(&rig);
    assert!(now.starts_with(OWN), "what was there stays: {now}");
    assert!(now.contains("# the thickness, as the library has it\n[notations.thickness]"), "as written: {now}");
    assert!(now.contains("[groups.flow]") && now.contains("[styles.vect]"), "{now}");
    let view = rig.open.notation_library_view(false);
    assert!(view.entries[1].presence.in_document && !view.entries[1].presence.differs);
    rig.open.undo(None).expect("undone").expect("a step");
    assert_eq!(own(&rig), OWN, "one undo takes all of it back");
}

#[test]
fn several_entries_are_one_step_and_an_insert_puts_the_use_in_the_text_in_the_same_step() {
    let mut rig = rig(OWN);
    let text_before = rig.open.document().blocks().len();
    rig.open
        .change_notations(NotationChange::FromLibrary {
            names: vec!["mach".into(), "cfd".into()],
            replace: false,
            insert: false,
        })
        .expect("copied");
    assert!(own(&rig).contains("[notations.mach]") && own(&rig).contains("[acronyms.cfd]"));
    rig.open.undo(None).expect("undone").expect("a step");
    assert_eq!(own(&rig), OWN);
    rig.open
        .change_notations(NotationChange::FromLibrary { names: vec!["mach".into()], replace: false, insert: true })
        .expect("copied and inserted");
    assert_eq!(rig.open.document().blocks().len(), text_before);
    rig.open.save().expect("saved");
    assert!(text(&rig.place.path().join(DOCUMENT_FILE)).contains("$mach$"), "the use is in the text");
    rig.open.undo(None).expect("undone").expect("a step");
    assert_eq!(own(&rig), OWN);
}

#[test]
fn a_clash_is_told_and_left_until_the_person_takes_the_library_s() {
    let mut rig = rig(&format!("{OWN}\n[notations.mach]\nsymbol = 'M'\n"));
    let view = rig.open.notation_library_view(false);
    assert!(view.entries[2].presence.differs, "the library's mach is not the document's");
    let done = rig
        .open
        .change_notations(NotationChange::FromLibrary { names: vec!["mach".into()], replace: false, insert: false })
        .expect("asked");
    assert_eq!(done.clashes, ["mach"]);
    assert!(own(&rig).contains("symbol = 'M'"));
    rig.open
        .change_notations(NotationChange::FromLibrary { names: vec!["mach".into()], replace: true, insert: false })
        .expect("taken");
    assert!(own(&rig).contains("symbol = { en = 'Ma', fr = 'M' }"), "{}", own(&rig));
    assert!(!rig.open.notation_library_view(false).entries[2].presence.differs);
}

#[test]
fn an_entry_is_updated_from_the_library_and_sent_to_it() {
    let mut rig = rig(&format!("{OWN}\n[notations.mach]\nsymbol = 'M'\n"));
    rig.open.change_notations(NotationChange::UpdateFromLibrary { names: vec!["mach".into()] }).expect("updated");
    assert!(own(&rig).contains("{ en = 'Ma', fr = 'M' }"));
    // The library's file is not touched by an update.
    assert_eq!(text(&rig.shelf.path().join("notations.toml")), LIBRARY);
    // Send the document's depth: the library gets it, and the rest of its file stays as it was.
    let sent =
        rig.open.change_notation_library(NotationLibraryChange::Send { names: vec!["depth".into()] }).expect("sent");
    assert_eq!(sent.count, 1);
    let shelf = text(&rig.shelf.path().join("notations.toml"));
    assert!(shelf.starts_with(LIBRARY), "untouched entries are not rewritten: {shelf}");
    assert!(shelf.contains("[notations.depth]\nsymbol = 'h'"));
    // Sending what the library has the same writes nothing.
    let again =
        rig.open.change_notation_library(NotationLibraryChange::Send { names: vec!["depth".into()] }).expect("sent");
    assert_eq!(again.count, 0);
}

#[test]
fn what_the_text_uses_is_added_and_what_it_does_not_is_removed() {
    let mut rig = rig(OWN);
    let found =
        notations(rig.open.document(), rig.open.companions().notations.as_ref(), Some(rig.open.notation_library()));
    // `@cfd` is plain text until the acronym is defined: only formulas show what is missing.
    assert_eq!(found.missing, ["mach"]);
    assert_eq!(found.unused, ["unused"]);
    let done = rig.open.change_notations(NotationChange::AddMissing).expect("added");
    assert_eq!(done.copied, ["mach"]);
    rig.open.undo(None).expect("undone").expect("a step");
    assert_eq!(own(&rig), OWN);
    rig.open.change_notations(NotationChange::AddMissing).expect("added again");
    let done = rig.open.change_notations(NotationChange::KeepUsed).expect("removed");
    assert_eq!(done.count, 1, "only `unused` goes");
    assert!(!own(&rig).contains("unused") && own(&rig).contains("[notations.depth]"));
    rig.open.undo(None).expect("undone").expect("a step");
    assert!(own(&rig).contains("[notations.unused]"));
}

#[test]
fn a_group_only_the_library_has_comes_along_when_an_entry_is_filed_in_it() {
    let mut rig = rig(OWN);
    let entry = EntryEdit {
        kind: EntryKind::Notation,
        group: "flow".into(),
        symbol: vec![Spelled { language: "en".into(), latex: "w".into(), typst: "w".into() }],
        description: vec![Words::new("en", "Width")],
        ..EntryEdit::empty("width")
    };
    rig.open.change_notations(NotationChange::Put { old: None, entry: Box::new(entry), was: None }).expect("filed");
    let now = own(&rig);
    assert!(now.contains("[groups.flow]") && now.contains("[notations.width]"), "{now}");
    rig.open.undo(None).expect("undone").expect("a step");
    assert_eq!(own(&rig), OWN, "the entry and its group go in one step");
}

#[test]
fn languages_are_changed_in_the_file_and_a_needed_one_cannot_be_removed() {
    let mut rig = rig("languages = ['en', 'fr']\n[notations.depth]\nsymbol = { fr = 'p', en = 'h' }\n");
    rig.open
        .change_notations(NotationChange::SetLanguages { languages: vec!["en".into(), "fr".into(), "de".into()] })
        .expect("added");
    assert!(own(&rig).contains("languages = [\"en\", \"fr\", \"de\"]"), "{}", own(&rig));
    rig.open
        .change_notations(NotationChange::SetLanguages { languages: vec!["fr".into(), "en".into()] })
        .expect("reordered");
    assert!(own(&rig).contains("[\"fr\", \"en\"]"));
    rig.open.change_notations(NotationChange::SetLanguages { languages: vec!["en".into()] }).expect("removed");
    assert!(!own(&rig).contains("fr"), "its text goes with it: {}", own(&rig));
}
