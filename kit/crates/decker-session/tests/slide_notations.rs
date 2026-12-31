//! The notations of a presentation: changed in its file beside the slides, one step of undo with the
//! formulas that follow, taken from the person's library and sent to it.

use std::path::Path;

use decker_session::{
    create_presentation, EntryEdit, EntryKind, LibraryKind, NotationChange, NotationLibraryChange, OpenPresentation,
    SlideInput, Spelled, UsePlace, Words,
};
use decker_slides::edit::{Command, NewElement, Position, Selection};
use decker_slides::{Container, ElementKind, SymbolList};
use decker_text::{InlineKind, Text};
use decker_typeset::Engine;

/// The library file: a style, two notations, one of which uses the other, and an acronym.
const LIBRARY: &str = "languages = ['en']\n\n[styles.vect]\ntemplate = 'bold(#1)'\n\n\
[notations.depth]\nstyle = 'vect'\nsymbol = 'h'\ndescription = 'Depth of the tank'\nunits = 'm'\n\n\
[notations.froude]\nsymbol = 'F_(@{depth})'\n\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n";

/// A presentation, a library, and a settings folder naming it.
struct Rig {
    place: tempfile::TempDir,
    shelf: tempfile::TempDir,
    _config: tempfile::TempDir,
    open: OpenPresentation,
}

/// Makes the rig, with a formula on the first slide.
fn rig(formula: &str) -> Rig {
    let place = tempfile::tempdir().expect("a folder");
    let config = tempfile::tempdir().expect("a folder");
    let shelf = tempfile::tempdir().expect("a folder");
    create_presentation(place.path(), "Tides", "Ocean").expect("the presentation is made");
    std::fs::write(shelf.path().join("notations.toml"), LIBRARY).expect("written");
    let (mut open, _) = OpenPresentation::open(place.path(), "Ana").expect("it opens");
    open.use_settings_folder(Some(config.path().to_path_buf()));
    let path = shelf.path().join("notations.toml").to_string_lossy().into_owned();
    open.choose_library(LibraryKind::Notations, Some(&path)).expect("chosen");
    open.notation_library_view(false);
    open.refresh(&Engine::new());
    let what = NewElement::Formula { source: formula.to_string() };
    open.run(Command::InsertElement { what, rect: None }).expect("a formula");
    Rig { place, shelf, _config: config, open }
}

/// The notations file of the presentation; empty when there is none.
fn on_disk(place: &Path) -> String {
    std::fs::read_to_string(place.join("notations.toml")).unwrap_or_default()
}

/// The formulas in a box of their own on the first slide.
fn formulas(open: &OpenPresentation) -> Vec<String> {
    let of = |kind: &ElementKind| match kind {
        ElementKind::Formula(formula) => Some(formula.source.clone()),
        _ => None,
    };
    open.presentation().slides()[0].elements.iter().filter_map(|element| of(&element.kind)).collect()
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

/// What typesetting the presentation says.
fn said(open: &mut OpenPresentation) -> Vec<String> {
    let delta = open.refresh(&Engine::new());
    delta.diagnostics.iter().map(|one| format!("{} {}", one.message, one.hint.as_deref().unwrap_or_default())).collect()
}

#[test]
fn a_formula_with_a_name_nobody_knows_says_what_to_do_and_the_library_has_it() {
    let mut rig = rig("froude = 1");
    let before = said(&mut rig.open);
    assert!(before.iter().any(|one| one.contains("No notation is named froude. Open Notations")), "{before:?}");
    // The library has it: it is what the panel offers to add.
    assert_eq!(rig.open.notations().missing, ["froude"]);
    let done = rig.open.change_notations(NotationChange::AddMissing).expect("added");
    assert!(done.copied.contains(&"froude".to_string()) && done.copied.contains(&"depth".to_string()), "{done:?}");
    assert!(on_disk(rig.place.path()).contains("[styles.vect]"), "with what it needs");
    assert_eq!(said(&mut rig.open), Vec::<String>::new());
    // One step: the file goes with it.
    rig.open.undo().expect("undone");
    assert_eq!(on_disk(rig.place.path()), "");
    assert!(!rig.place.path().join("notations.toml").exists(), "as before: no file");
    rig.open.redo().expect("redone");
    assert!(on_disk(rig.place.path()).contains("[notations.froude]"));
    assert_eq!(said(&mut rig.open), Vec::<String>::new());
}

#[test]
fn a_new_name_goes_in_the_formulas_of_the_slides_and_one_undo_takes_it_back() {
    let mut rig = rig("speed^2 + speed_0");
    let put = NotationChange::Put { old: None, entry: Box::new(notation("speed", "U")), was: None };
    rig.open.change_notations(put).expect("added");
    let rows = rig.open.notations().rows;
    assert_eq!(rows[0].uses.len(), 2);
    let UsePlace::Slides(place) = &rows[0].uses[0].at else { panic!("{:?}", rows[0].uses) };
    assert_eq!(place.element_ids().len(), 1, "a click on the use selects the formula");
    let file = on_disk(rig.place.path());
    let put = NotationChange::Put { old: Some("speed".into()), entry: Box::new(notation("swiftness", "U")), was: None };
    rig.open.change_notations(put).expect("renamed");
    assert_eq!(formulas(&rig.open), ["swiftness^2 + swiftness_0"]);
    assert!(on_disk(rig.place.path()).contains("[notations.swiftness]"));
    rig.open.undo().expect("undone");
    assert_eq!((formulas(&rig.open), on_disk(rig.place.path())), (vec!["speed^2 + speed_0".to_string()], file));
}

#[test]
fn insert_puts_a_notation_where_the_person_is() {
    let mut rig = rig("t");
    let take = |name: &str| NotationChange::FromLibrary { names: vec![name.into()], replace: false, insert: true };
    // The formula is selected: at its end.
    rig.open.change_notations(take("depth")).expect("inserted");
    assert_eq!(formulas(&rig.open), ["t depth"]);
    // Nothing is: in a formula of its own.
    let slide = rig.open.presentation().slides()[0].id;
    rig.open.select(&Selection::on(Container::Slide(slide)));
    rig.open.change_notations(take("froude")).expect("inserted");
    assert_eq!(formulas(&rig.open), ["t depth", "froude"]);
    // A text is typed in: at the caret, an acronym too.
    let title = rig.open.presentation().slides()[0].elements[0].id;
    rig.open.select(&Selection::caret(Position::paragraph(title, 0, 5)));
    rig.open.change_notations(take("cfd")).expect("inserted");
    let kind = &rig.open.presentation().element(title).expect("the title").kind;
    let text: Text = kind.text(&kind.parts()[0]).expect("its text").clone();
    assert!(text.inlines().iter().any(|one| matches!(&one.kind, InlineKind::Acronym(it) if it.key == "cfd")));
    rig.open.undo().expect("undone");
    assert!(!on_disk(rig.place.path()).contains("cfd"), "one step for the file and the slide");
}

#[test]
fn an_acronym_with_no_text_to_go_to_is_refused_and_changes_nothing() {
    let mut rig = rig("t");
    let slide = rig.open.presentation().slides()[0].id;
    rig.open.select(&Selection::on(Container::Slide(slide)));
    let take = NotationChange::FromLibrary { names: vec!["cfd".into()], replace: false, insert: true };
    let why = rig.open.change_notations(take).expect_err("nowhere to put it").to_string();
    assert!(why.contains("Place the cursor in a text"), "{why}");
    assert_eq!(on_disk(rig.place.path()), "");
}

#[test]
fn an_entry_goes_to_the_library_with_what_it_needs() {
    let mut rig = rig("speed");
    let put = NotationChange::Put { old: None, entry: Box::new(notation("speed", "U")), was: None };
    rig.open.change_notations(put).expect("added");
    let send = NotationLibraryChange::Send { names: vec!["speed".into()] };
    assert_eq!(rig.open.change_notation_library(send).expect("sent").count, 1);
    let library = std::fs::read_to_string(rig.shelf.path().join("notations.toml")).expect("read");
    assert!(library.starts_with(LIBRARY) && library.contains("[notations.speed]"), "{library}");
}

#[test]
fn undoing_refuses_when_someone_else_wrote_the_file() {
    let mut rig = rig("speed");
    let put = NotationChange::Put { old: None, entry: Box::new(notation("speed", "U")), was: None };
    rig.open.change_notations(put).expect("added");
    let theirs = format!("{}\n# mine\n", on_disk(rig.place.path()));
    std::fs::write(rig.place.path().join("notations.toml"), &theirs).expect("written");
    assert!(rig.open.undo().is_err());
    assert_eq!(on_disk(rig.place.path()), theirs, "what they wrote stays");
}

#[test]
fn the_list_of_symbols_has_the_notations_of_the_formulas_with_their_units() {
    let mut rig = rig("depth = 3");
    rig.open.change_notations(NotationChange::AddMissing).expect("added");
    let symbols = NewElement::Symbols;
    rig.open.run(Command::InsertElement { what: symbols, rect: None }).expect("a list");
    assert_eq!(said(&mut rig.open), Vec::<String>::new());
    let last = rig.open.presentation().slides()[0].elements.last().expect("the list");
    assert_eq!(last.kind, ElementKind::Symbols(SymbolList::default()));
    // It is typed in nowhere: a key does nothing to it.
    assert!(!rig.open.input(SlideInput::Type("x".into())).unwrap_or(false));
}
