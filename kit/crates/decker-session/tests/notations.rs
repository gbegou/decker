//! The notation manager's changes, on an open document: the file on the disk, the formulas
//! and acronyms of the text, and one step of undo for each.

use std::path::Path;

use decker_science::NotationSet;
use decker_session::{
    notations, review_acronym, review_macro, EntryEdit, EntryKind, ImportItem, MacroRead, NotationChange, OpenDocument,
    ReviewStatus, Spelled, Words, DOCUMENT_FILE,
};

/// A folder with a document in it, removed when the value is dropped.
fn folder(text: &str, file: Option<&str>) -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("the document is written");
    if let Some(file) = file {
        std::fs::write(place.path().join("notations.toml"), file).expect("the notations are written");
    }
    place
}

/// Opens the document of a folder.
fn open(place: &Path) -> OpenDocument {
    OpenDocument::open(place, "Ana").expect("the document opens").0
}

/// The text of the notation file.
fn on_disk(place: &Path) -> String {
    std::fs::read_to_string(place.join("notations.toml")).unwrap_or_default()
}

/// A notation as a window sends it.
fn notation(name: &str, symbol: &str) -> EntryEdit {
    EntryEdit {
        kind: EntryKind::Notation,
        name: name.into(),
        group: String::new(),
        style: String::new(),
        sort: String::new(),
        keywords: vec![],
        arguments: 0,
        symbol: vec![Spelled { language: "en".into(), latex: symbol.into(), typst: symbol.into() }],
        description: vec![Words::new("en", "Something")],
        units: vec![],
        short: vec![],
        long: vec![],
    }
}

/// The document as the text a person would save.
fn saved(open: &mut OpenDocument, place: &Path) -> String {
    open.save().expect("saved");
    std::fs::read_to_string(place.join(DOCUMENT_FILE)).expect("the document is read")
}

/// A hand-kept file and a document that uses two of its names.
const FILE: &str = "# my notations\nversion = 1\nlanguages = [\"en\"]\n\n# the speed\n[notations.velocity]\nsymbol = 'u'\n\n[notations.unused]\nsymbol = 'z'\n\n[acronyms.dns]\nshort = 'DNS'\nlong = 'direct numerical simulation'\n";
/// The document.
const TEXT: &str = "Here $velocity^2$ and @dns again.\n\n$$ velocity * t $$\n";

#[test]
fn a_notation_is_added_at_the_end_and_one_undo_takes_it_back() {
    let place = folder(TEXT, Some(FILE));
    let mut open = open(place.path());
    let add = NotationChange::Put { old: None, entry: Box::new(notation("pressure", "p")), was: None };
    open.change_notations(add).expect("added");
    assert!(on_disk(place.path()).starts_with(FILE), "what was there is kept");
    assert!(on_disk(place.path()).contains("[notations.pressure]"));
    open.undo(None).expect("undone").expect("a step");
    assert_eq!(on_disk(place.path()), FILE);
    open.redo(None).expect("redone").expect("a step");
    assert!(on_disk(place.path()).contains("[notations.pressure]"));
}

#[test]
fn the_uses_are_listed_and_the_unused_are_known() {
    let place = folder(TEXT, Some(FILE));
    let open = open(place.path());
    let found = notations(open.document(), open.companions().notations.as_ref(), None);
    let velocity = found.rows.iter().find(|row| row.entry.name == "velocity").expect("listed");
    assert_eq!(velocity.uses.len(), 2);
    assert_eq!(found.unused, ["unused"]);
    assert!(found.undefined.is_empty());
    let dns = found.rows.iter().find(|row| row.entry.name == "dns").expect("listed");
    assert_eq!(dns.uses.len(), 1);
}

#[test]
fn the_language_of_the_document_is_told_and_symbols_are_compared_in_it() {
    let file = "languages = ['en', 'fr']\n\n[notations.speed]\nsymbol = { en = 'u', fr = 'v' }\n\n[notations.volume]\nsymbol = 'v'\n";
    let found = |header: &str| {
        let place = folder(&format!("{header}Here $speed$.\n"), Some(file));
        let open = open(place.path());
        notations(open.document(), open.companions().notations.as_ref(), None)
    };
    let english = found("");
    assert_eq!((english.language.as_str(), english.conflicts.len()), ("en", 0));
    let french = found("+++\nlanguage = \"fr\"\n+++\n\n");
    assert_eq!(
        (french.language.as_str(), french.conflicts),
        ("fr", vec![vec!["speed".to_string(), "volume".to_string()]])
    );
}

#[test]
fn renaming_changes_the_file_the_formulas_and_the_acronyms_in_one_step() {
    let place = folder(TEXT, Some(FILE));
    let mut open = open(place.path());
    let rename =
        NotationChange::Put { old: Some("velocity".into()), entry: Box::new(notation("speed", "u")), was: None };
    open.change_notations(rename).expect("renamed");
    let text = saved(&mut open, place.path());
    assert!(text.contains("$speed^2$") && text.contains("$$ speed * t $$"), "{text}");
    assert!(on_disk(place.path()).contains("# the speed\n[notations.speed]"), "the comment stays");
    let acronym = NotationChange::Put {
        old: Some("dns".into()),
        entry: Box::new(EntryEdit {
            kind: EntryKind::Acronym,
            name: "les".into(),
            short: vec![Words::new("en", "LES")],
            long: vec![Words::new("en", "large eddy")],
            symbol: vec![],
            ..notation("les", "")
        }),
        was: None,
    };
    open.change_notations(acronym).expect("renamed");
    assert!(saved(&mut open, place.path()).contains("@les"));

    open.undo(None).expect("undone");
    open.undo(None).expect("undone");
    let text = saved(&mut open, place.path());
    assert!(text.contains("$velocity^2$") && text.contains("@dns"), "{text}");
    assert_eq!(on_disk(place.path()), FILE);
}

#[test]
fn a_notation_is_duplicated_moved_grouped_and_deleted() {
    let place = folder(TEXT, Some(FILE));
    let mut open = open(place.path());
    open.change_notations(NotationChange::Duplicate { name: "unused".into() }).expect("duplicated");
    assert!(on_disk(place.path()).contains("[notations.unusedb]"));
    let group = NotationChange::PutGroup { old: None, key: "flow".into(), title: vec![Words::new("en", "Flow")] };
    open.change_notations(group).expect("group added");
    open.change_notations(NotationChange::SetGroup { name: "velocity".into(), group: "flow".into() }).expect("grouped");
    let move_last = NotationChange::Move { name: "velocity".into(), before: None };
    open.change_notations(move_last).expect("moved");
    let order: Vec<String> = open
        .companions()
        .notations
        .as_ref()
        .map(|set| set.notations.iter().map(|n| n.name.clone()).collect())
        .unwrap_or_default();
    assert_eq!(order, ["unused", "unusedb", "velocity"]);
    open.change_notations(NotationChange::Remove { name: "unusedb".into() }).expect("deleted");
    assert!(!on_disk(place.path()).contains("unusedb"));
    assert!(on_disk(place.path()).contains("# my notations"));
}

#[test]
fn an_import_adds_new_entries_and_replaces_chosen_ones() {
    let place = folder(TEXT, Some(FILE));
    let mut open = open(place.path());
    let items = vec![
        ImportItem { entry: notation("pressure", "p"), replace: false },
        ImportItem { entry: notation("velocity", "v"), replace: true },
    ];
    let changed = open.change_notations(NotationChange::Import { items }).expect("imported");
    assert_eq!(changed.imported, ["pressure", "velocity"]);
    let text = on_disk(place.path());
    assert!(text.contains("[notations.pressure]") && text.contains("symbol = \"v\""), "{text}");
    open.undo(None).expect("undone");
    assert_eq!(on_disk(place.path()), FILE, "one undo takes the whole import back");
}

#[test]
fn a_notation_other_entries_use_cannot_be_deleted() {
    let file = "[notations.depth]\nsymbol = 'h'\n[notations.ratio]\nsymbol = 'a / @{depth}'\n";
    let place = folder("Text.\n", Some(file));
    let mut open = open(place.path());
    assert!(open.change_notations(NotationChange::Remove { name: "depth".into() }).is_err());
    assert_eq!(on_disk(place.path()), file);
}

/// A macro as the importer reads it.
fn read(name: &str, latex: &str, typst: &str, problem: Option<&str>) -> MacroRead {
    MacroRead {
        name: name.into(),
        parameters: 0,
        latex: latex.into(),
        typst: typst.into(),
        problem: problem.map(String::from),
    }
}

#[test]
fn a_preamble_is_reviewed_as_new_same_conflicting_or_not_convertible() {
    let set =
        NotationSet::from_toml("[notations.velocity]\nsymbol = 'u'\n[acronyms.dns]\nshort = 'DNS'\nlong = 'direct'\n")
            .expect("reads");
    let status = |found: MacroRead| review_macro(&found, Some(&set)).status;
    assert_eq!(status(read("pressure", "p", "p", None)), ReviewStatus::New);
    assert_eq!(status(read("velocity", "u", "u", None)), ReviewStatus::Same);
    assert_eq!(status(read("velocity", "v", "v", None)), ReviewStatus::Conflict);
    assert_eq!(status(read("dns", "v", "v", None)), ReviewStatus::Conflict, "an acronym has the name");
    assert_eq!(status(read("R", "\\mathbb{R}", "RR", None)), ReviewStatus::CannotConvert, "one letter");
    let odd = review_macro(&read("odd", "\\foo", "", Some("It has no twin.")), Some(&set));
    assert_eq!(
        (odd.status, odd.reason.as_str(), odd.entry.is_none()),
        (ReviewStatus::CannotConvert, "It has no twin.", true)
    );
    assert_eq!(review_acronym("dns", "DNS", "direct", Some(&set)).status, ReviewStatus::Same);
    assert_eq!(review_acronym("les", "LES", "large", Some(&set)).status, ReviewStatus::New);
    assert_eq!(review_acronym("velocity", "V", "v", Some(&set)).status, ReviewStatus::Conflict);
    assert_eq!(review_macro(&read("pressure", "p", "p", None), None).status, ReviewStatus::New, "no file yet");
}

#[test]
fn what_someone_else_adds_to_an_entry_while_its_form_is_open_stays() {
    let place = folder(TEXT, Some(FILE));
    let mut open = open(place.path());
    let shown = notations(open.document(), open.companions().notations.as_ref(), None);
    let was = shown.rows.into_iter().find(|row| row.entry.name == "dns").expect("listed").entry;
    // The other program adds a language and its words, and changes the group of nothing else.
    let theirs = FILE.replace("languages = [\"en\"]", "languages = [\"en\", \"fr\"]").replace(
        "long = 'direct numerical simulation'",
        "long = { en = 'direct numerical simulation', fr = 'simulation directe' }",
    );
    std::fs::write(place.path().join("notations.toml"), theirs).expect("written");
    let entry = EntryEdit { long: vec![Words::new("en", "Direct simulation")], ..was.clone() };
    let put = |was| NotationChange::Put { old: Some("dns".into()), entry: Box::new(entry.clone()), was };
    open.change_notations(put(Some(Box::new(was.clone())))).expect("changed");
    let now = on_disk(place.path());
    assert!(now.contains("Direct simulation") && now.contains("simulation directe"), "{now}");
    // What the person takes away goes, though the file has it.
    let shown = notations(open.document(), open.companions().notations.as_ref(), None);
    let was = shown.rows.into_iter().find(|row| row.entry.name == "dns").expect("listed").entry;
    assert_eq!(was.long.len(), 2);
    let entry = EntryEdit { long: vec![Words::new("en", "Direct simulation")], ..was.clone() };
    let put = NotationChange::Put { old: Some("dns".into()), entry: Box::new(entry), was: Some(Box::new(was)) };
    open.change_notations(put).expect("changed");
    assert!(!on_disk(place.path()).contains("simulation directe"));
}
