//! What is promised to a person who opens one chapter alone (`docs/dev/architecture/files.md` and
//! `chapters.md`): it is that file which is written and no other, its numbers are those it has in
//! the whole document, and what others do meanwhile is taken in or asked about.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use decker_doc::edit::Command;
use decker_doc::{BlockId, BlockKind, Equation, Part, Position};
use decker_session::{FolderError, Offered, OpenDocument, Outside, PdfChoices, Session};
use decker_text::{Reference, ReferenceForm, Text};
use decker_typeset::Engine;

/// A document of two chapters in files, whose chapters start a new page.
const MAIN: &str = "+++\ntitle = \"Tides\"\n[layout.headings]\nchapters = true\n+++\n\n\
                    ::: {.chapter file=\"chapters/theory.md\"}\n:::\n\n::: {.chapter file=\"chapters/tank.md\"}\n:::\n";

/// The first chapter.
const THEORY: &str =
    "+++\nmain = \"../document.md\"\n+++\n\n# Theory {#sec:theory}\n\nLong.\n\n$$ a = b $$ {#eq:first}\n\nSee @sec:tank.\n";

/// The second.
const TANK: &str = "+++\nmain = \"../document.md\"\n+++\n\n# Tank {#sec:tank}\n\nDeep, by @eq:first.\n\n$$ c = d $$\n";

/// Makes a PDF as `decker typeset` does, and keeps on which pages its chapters are.
fn built(open: &OpenDocument, engine: &Engine, choices: &PdfChoices) {
    let made = open.pdf_and_pages(engine, choices).expect("there are pages").expect("a PDF");
    open.keep_build(&made, choices);
}

/// The document, in a folder that is removed when the value is dropped.
fn thesis() -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::create_dir(place.path().join("chapters")).expect("made");
    for (name, text) in [("document.md", MAIN), ("chapters/theory.md", THEORY), ("chapters/tank.md", TANK)] {
        std::fs::write(place.path().join(name), text).expect("written");
    }
    place
}

/// Opens the second chapter alone, which has no unsaved work.
fn tank(place: &Path) -> OpenDocument {
    let (open, recovery) = OpenDocument::open(&place.join("chapters/tank.md"), "Ana").expect("the chapter opens");
    assert_eq!(recovery, None);
    open
}

/// The text of a file of a folder.
fn text_of(place: &Path, name: &str) -> String {
    std::fs::read_to_string(place.join(name)).expect("a text")
}

/// The files of a document, with their texts.
fn files(place: &Path) -> BTreeMap<String, String> {
    let names = |folder: &str| {
        let entries = std::fs::read_dir(place.join(folder)).expect("a folder").flatten();
        let files = entries.filter(|entry| entry.path().is_file());
        files.map(|entry| format!("{folder}{}", entry.file_name().to_string_lossy())).collect::<Vec<_>>()
    };
    names("").into_iter().chain(names("chapters/")).map(|name| (name.clone(), text_of(place, &name))).collect()
}

/// Writes a file as someone else would, a moment later.
fn write_outside(place: &Path, name: &str, text: &str) {
    let path = place.join(name);
    std::fs::write(&path, text).expect("written");
    let at = std::fs::metadata(&path).and_then(|data| data.modified()).expect("its date");
    let file = std::fs::File::options().write(true).open(&path).expect("opened");
    file.set_modified(at + std::time::Duration::from_secs(5)).expect("dated");
}

/// The words of all blocks, one after the other.
fn words(open: &OpenDocument) -> String {
    let texts = open.document().blocks().iter().filter_map(|block| block.kind.text(&Part::Body));
    texts.map(Text::to_plain).collect::<Vec<_>>().join("|")
}

/// The block whose words start so.
fn block(open: &OpenDocument, start: &str) -> BlockId {
    let has =
        |block: &&decker_doc::Block| block.kind.text(&Part::Body).is_some_and(|t| t.to_plain().starts_with(start));
    open.document().blocks().iter().find(has).unwrap_or_else(|| panic!("no block starts with {start}")).id
}

/// Types at the start of the block whose words start so.
fn type_in(open: &mut OpenDocument, at: &str, words: &str) {
    let at = Position::body(block(open, at), 0);
    open.run(Command::Insert { at: at.clone(), text: Text::plain(words) }, Some(at)).expect("typed");
}

/// The messages of the checks.
fn said(open: &mut OpenDocument) -> Vec<String> {
    open.refresh(&Engine::new()).diagnostics.into_iter().map(|one| one.message).collect()
}

#[test]
fn a_chapter_alone_shows_its_text_and_only_its_file_is_written() {
    let place = thesis();
    let before = files(place.path());
    let mut open = tank(place.path());
    assert_eq!(open.chapter_alone(), Some("chapters/tank.md"));
    assert_eq!(open.document().blocks().len(), 3);
    assert_eq!(said(&mut open), [""; 0], "a reference to another chapter is known");
    assert_eq!(open.source().expect("a source"), TANK);

    type_in(&mut open, "Deep", "Very ");
    assert_eq!(open.save().expect("saved"), [""; 0]);
    let mut after = files(place.path());
    let tank = after.insert("chapters/tank.md".into(), TANK.into()).expect("still there");
    assert_eq!(tank, TANK.replace("Deep", "Very Deep"));
    assert_eq!(after, before, "nothing else is written, removed or added");
    assert!(!open.is_modified());
}

#[test]
fn the_whole_document_open_beside_takes_the_chapter_in() {
    let place = thesis();
    let (mut whole, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    let mut open = tank(place.path());
    type_in(&mut open, "Deep", "Very ");
    open.save().expect("saved");
    write_outside(place.path(), "chapters/tank.md", &text_of(place.path(), "chapters/tank.md"));
    assert_eq!(whole.look_outside(), Outside::Chapters);
    assert!(words(&whole).contains("Very Deep") && !whole.is_modified());
}

#[test]
fn a_chapter_written_by_hand_is_found_by_the_document_that_names_it() {
    let place = thesis();
    std::fs::write(place.path().join("chapters/tank.md"), "# Tank\n\nDeep.\n").expect("written");
    std::fs::write(place.path().join("chapters/notes.md"), "# Notes\n\nMine.\n").expect("written");
    assert_eq!(tank(place.path()).chapter_alone(), Some("chapters/tank.md"));
    // One that no document names is a document by itself, as it always was.
    let (notes, _) = OpenDocument::open(&place.path().join("chapters/notes.md"), "Ana").expect("opens");
    assert_eq!((notes.chapter_alone(), notes.document().blocks().len()), (None, 2));
}

#[test]
fn a_chapter_its_document_does_not_name_is_not_opened_and_the_error_says_why() {
    let place = thesis();
    std::fs::write(place.path().join("chapters/old.md"), TANK).expect("written");
    let error = OpenDocument::open(&place.path().join("chapters/old.md"), "Ana").expect_err("refused").to_string();
    assert!(error.contains("old.md is not a chapter of") && error.contains("document.md"), "{error}");
    std::fs::write(place.path().join("chapters/tank.md"), TANK.replace("main =", "main = 3 #")).expect("written");
    let open = OpenDocument::open(&place.path().join("chapters/tank.md"), "Ana");
    assert!(matches!(open, Err(FolderError::ChapterUnread { .. })), "{open:?}");
}

#[test]
fn what_others_write_in_other_chapters_is_taken_in_beside_unsaved_work() {
    let place = thesis();
    let mut open = tank(place.path());
    type_in(&mut open, "Deep", "Very ");
    write_outside(place.path(), "chapters/theory.md", &THEORY.replace("Long.", "Long.\n\n$$ x = y $$ {#eq:new}"));
    assert_eq!(open.look_outside(), Outside::Companions, "no news of the chapter itself");
    assert!(open.is_modified() && words(&open).contains("Very Deep"));
    let offered = open.names().after_at("eq:new", 5);
    assert_eq!((offered[0].kind, offered[0].candidate.detail.as_str()), (Offered::Label, "Equation 1: x = y"));

    // What was typed is still undone.
    open.undo(None).expect("undone").expect("there was something");
    assert_eq!(open.source().expect("a source"), TANK);

    // A label another chapter lost is said to be missing.
    write_outside(place.path(), "chapters/theory.md", &THEORY.replace(" {#eq:first}", ""));
    // The same second: another length tells nothing, another date does.
    std::thread::sleep(std::time::Duration::from_millis(20));
    write_outside(place.path(), "chapters/theory.md", &THEORY.replace(" {#eq:first}", ""));
    assert_eq!(open.look_outside(), Outside::Companions);
    assert!(said(&mut open).iter().any(|message| message.contains("eq:first")));
}

#[test]
fn the_chapter_changed_by_someone_else_is_read_again_or_asked_about() {
    let place = thesis();
    let mut open = tank(place.path());
    write_outside(place.path(), "chapters/tank.md", &TANK.replace("Deep", "Shallow"));
    assert_eq!(open.look_outside(), Outside::Reloaded);
    assert!(words(&open).contains("Shallow") && !open.is_modified());

    type_in(&mut open, "Shallow", "Very ");
    std::thread::sleep(std::time::Duration::from_millis(20));
    write_outside(place.path(), "chapters/tank.md", &TANK.replace("Deep", "Theirs"));
    assert_eq!(open.look_outside(), Outside::Conflict);
    assert_eq!(open.chapters_changed(), ["chapters/tank.md"]);
    assert!(matches!(open.save(), Err(FolderError::Changed { .. })));
    open.reload_chapters().expect("theirs is read");
    assert!(words(&open).contains("Theirs") && !open.is_modified());
}

#[test]
fn a_chapter_taken_out_of_the_document_meanwhile_is_not_saved_without_asking() {
    let place = thesis();
    let mut open = tank(place.path());
    type_in(&mut open, "Deep", "Very ");
    let without = MAIN.replace("::: {.chapter file=\"chapters/tank.md\"}\n:::\n", "");
    write_outside(place.path(), "document.md", &without);
    assert!(matches!(open.save(), Err(FolderError::Changed { .. })));
    assert_eq!(text_of(place.path(), "chapters/tank.md"), TANK);
    open.save_over().expect("the person said so");
    assert!(text_of(place.path(), "chapters/tank.md").contains("Very Deep"));
    assert_eq!(text_of(place.path(), "document.md"), without, "the text of the document is not written from here");
}

#[test]
fn unsaved_work_in_a_chapter_is_offered_when_it_is_opened_again() {
    let place = thesis();
    let mut open = tank(place.path());
    type_in(&mut open, "Deep", "Very ");
    open.keep_recovery().expect("kept");
    drop(open);
    // The whole document has no such work, but says that there is some.
    let (mut whole, recovery) = OpenDocument::open(place.path(), "Ana").expect("opens");
    assert_eq!(recovery, None);
    let told = "The chapter in chapters/tank.md has unsaved work that is not shown here.".to_string();
    assert!(said(&mut whole).contains(&told));
    let (mut open, recovery) =
        OpenDocument::open(&place.path().join("chapters/tank.md"), "Ana").expect("the chapter opens");
    open.use_recovery(&recovery.expect("the work is there")).expect("taken");
    assert!(words(&open).contains("Very Deep") && open.is_modified());
    open.save().expect("saved");
    drop(open);
    tank(place.path());
    whole.reload().expect("read again");
    assert_eq!(said(&mut whole), Vec::<String>::new());
}

#[test]
fn the_whole_seen_from_a_chapter_has_its_text_as_it_is_there_and_is_not_saved() {
    let place = thesis();
    let before = files(place.path());
    let mut open = tank(place.path());
    type_in(&mut open, "Deep", "Very ");
    write_outside(place.path(), "chapters/theory.md", &THEORY.replace("Long", "Short"));
    let whole = open.whole().expect("read");
    let text = words(&whole);
    assert!(text.contains("Very Deep") && text.contains("Short."), "{text}");
    assert_eq!(whole.chapter_alone(), None);
    drop(whole);
    let after = files(place.path());
    assert_eq!(after["chapters/tank.md"], before["chapters/tank.md"]);
    assert_eq!(after.len(), before.len(), "no copy is left: {:?}", after.keys());
}

#[test]
fn what_is_of_the_whole_document_is_not_changed_from_a_chapter() {
    let place = thesis();
    let mut open = tank(place.path());
    let meta = open.document().meta.clone();
    let layout = open.document().layout.clone();
    let heading = block(&open, "Tank");
    let label = |label: &str| Command::SetLabel { block: heading, picture: None, label: Some(label.to_string()) };
    for (command, words) in [
        (Command::SetMetadata(Box::new(meta)), "the title block"),
        (Command::SetPictureInfo(Box::default()), "the credits of the pictures"),
        (Command::SetLayout(Box::new(layout)), "the layout"),
        (Command::KeepInMain { chapters: Vec::new() }, "the files of the chapters"),
        (label("sec:theory"), "something in another chapter is labeled \"sec:theory\""),
        (label("sec:basin"), "another chapter refers to \"sec:tank\""),
    ] {
        let error = open.run(command, None).expect_err("refused").to_string();
        assert!(error.contains(words), "{error}");
    }
    // Its own labels are its own.
    let formula = open.document().blocks()[2].id;
    let own = Command::SetLabel { block: formula, picture: None, label: Some("eq:c".into()) };
    open.run(own, None).expect("nobody else has it");
}

#[test]
fn the_source_of_a_chapter_is_its_file() {
    let place = thesis();
    let mut open = tank(place.path());
    open.set_source(&TANK.replace("Deep, by @eq:first.", "By @sec:theory.")).expect("read").expect("something changed");
    assert_eq!(said(&mut open), [""; 0], "the names of the other chapters are references here");
    assert!(open.set_source("+++\nmain = 3\n+++\n").is_err());
    assert!(words(&open).contains("By "));
    open.undo(None).expect("undone").expect("one step");
    assert_eq!(open.source().expect("a source"), TANK);
}

#[test]
fn a_second_chapter_in_the_file_is_shown_and_written_with_it() {
    let place = thesis();
    let two = format!("{TANK}\n# Runs\n\nForty of them.\n");
    std::fs::write(place.path().join("chapters/tank.md"), &two).expect("written");
    let mut open = tank(place.path());
    assert!(words(&open).contains("Forty of them."));
    type_in(&mut open, "Deep", "Very ");
    open.save().expect("saved");
    assert_eq!(text_of(place.path(), "chapters/tank.md"), two.replace("Deep", "Very Deep"));
}

#[test]
fn the_pages_of_a_chapter_alone_are_those_of_the_last_build() {
    let place = thesis();
    let engine = Arc::new(Engine::new());
    let first_page = |open: &mut OpenDocument| {
        open.refresh(&engine);
        open.view().compiled().and_then(|compiled| compiled.page_number(0))
    };
    let mut open = tank(place.path());
    assert_eq!(first_page(&mut open), Some(1), "nobody knows better");

    let whole = |place: &Path| {
        let (session, _) = Session::open(place, "Ana", Arc::clone(&engine), |_| ()).expect("opens");
        session.settle();
        session.close();
    };
    whole(place.path());
    let places = text_of(place.path(), "chapters/.places");
    assert!(places.contains("\"chapters/tank.md\" = 3"), "{places}");
    // The window that is open sees them.
    assert_eq!(open.look_outside(), Outside::Companions);
    assert_eq!(first_page(&mut open), Some(3));
    assert_eq!(first_page(&mut tank(place.path())), Some(3));

    // A damaged file is no matter, and is written again.
    std::fs::write(place.path().join("chapters/.places"), "pages = \"many\"").expect("written");
    assert_eq!(first_page(&mut tank(place.path())), Some(1));
    whole(place.path());
    assert_eq!(text_of(place.path(), "chapters/.places"), places);
}

/// The title that a reference prints is not where the chapter starts, for the letters of both are the same.
#[test]
fn a_chapter_starts_where_it_is_and_not_where_another_names_it() {
    let place = thesis();
    let engine = Engine::new();
    std::fs::write(place.path().join("chapters/theory.md"), THEORY.replace("@sec:tank", "[@sec:tank]{.title}"))
        .expect("written");
    let choices = PdfChoices { chapter: Some(String::from("chapters/tank.md")), ..PdfChoices::default() };
    let mut whole = OpenDocument::open(place.path(), "Ana").expect("opens").0;
    whole.refresh(&engine);
    let made = whole.pdf_and_pages(&engine, &choices).expect("pages").expect("a PDF");
    assert_eq!(made.pages, 1, "not those of the chapter before");
    whole.keep_build(&made, &choices);
    let places = text_of(place.path(), "chapters/.places");
    assert!(places.contains("\"chapters/tank.md\" = 3"), "{places}");
    // The second time it is laid out alone, with the same pages.
    let mut alone =
        OpenDocument::open(place.path(), "Ana").expect("opens").0.chapter_as_built("chapters/tank.md", &choices);
    let alone = alone.as_mut().expect("nothing changed");
    alone.refresh(&engine);
    let first = alone.view().compiled().and_then(|compiled| compiled.page_number(0));
    assert_eq!(first, Some(3));
}

/// Pages that another decker counted, with a fault mended since, are not believed: the document is typeset whole again.
#[test]
fn the_pages_an_older_decker_left_are_not_trusted() {
    let place = thesis();
    let engine = Engine::new();
    let choices = PdfChoices::default();
    let open = || OpenDocument::open(place.path(), "Ana").expect("opens").0;
    let mut whole = open();
    whole.refresh(&engine);
    built(&whole, &engine, &choices);
    assert!(open().chapter_as_built("chapters/tank.md", &choices).is_some(), "nothing changed");
    let file = place.path().join("chapters/.places");
    let kept = text_of(place.path(), "chapters/.places");
    let ours = kept.lines().find(|line| line.starts_with("decker = ")).expect("who made it").to_string();
    // One that wrote its version only, and one of the same version built another day.
    for other in ["", " 1 1"].map(|build| format!("decker = \"{}{build}\"", env!("CARGO_PKG_VERSION"))) {
        std::fs::write(&file, kept.replace(&ours, &other)).expect("written");
        assert!(open().chapter_as_built("chapters/tank.md", &choices).is_none(), "{other}");
    }
}

/// The forms of a reference show the page it leads to, also in a chapter open alone.
#[test]
fn the_forms_of_a_reference_say_the_real_page() {
    let place = thesis();
    let engine = Engine::new();
    let printed = |open: &OpenDocument, label: &str| {
        let reference = Reference { label: label.to_string(), more: Vec::new(), form: ReferenceForm::Auto };
        let forms = open.form_samples(&reference);
        let found = forms.into_iter().find(|one| one.form == ReferenceForm::WithPage).expect("a form");
        found.printed.replace('\u{a0}', " ")
    };
    let mut whole = OpenDocument::open(place.path(), "Ana").expect("opens").0;
    assert_eq!(printed(&whole, "sec:tank"), "Chapter 2 on page …", "no page is there yet");
    whole.refresh(&engine);
    assert_eq!(printed(&whole, "sec:tank"), "Chapter 2 on page 3");
    let other = printed(&whole, "sec:theory");
    built(&whole, &engine, &PdfChoices::default());
    let mut alone = tank(place.path());
    alone.refresh(&engine);
    assert_eq!(printed(&alone, "sec:tank"), "Chapter 2 on page 3");
    assert_eq!(printed(&alone, "sec:theory"), other);
}

#[test]
fn a_chapter_is_built_alone_while_nothing_else_changed() {
    let place = thesis();
    let engine = Engine::new();
    let open = || OpenDocument::open(place.path(), "Ana").expect("opens").0;
    let choices = PdfChoices::default();
    let alone = || open().chapter_as_built("chapters/tank.md", &choices);
    assert!(alone().is_none(), "nothing was built");
    let mut whole = open();
    whole.refresh(&engine);
    built(&whole, &engine, &PdfChoices::default());
    let first = |mut open: OpenDocument| {
        open.refresh(&engine);
        open.view().compiled().and_then(|compiled| compiled.page_number(0))
    };
    assert_eq!(alone().map(first), Some(Some(3)));
    // Its own text can change, not that of another chapter.
    std::fs::write(place.path().join("chapters/tank.md"), TANK.replace("Deep", "Very deep")).expect("written");
    assert_eq!(alone().map(first), Some(Some(3)));
    std::fs::write(place.path().join("chapters/tank.md"), TANK.replace("Deep", "[@sec:theory]{.page}"))
        .expect("written");
    assert!(alone().is_none(), "it names a page, which may have moved");
    std::fs::write(place.path().join("chapters/tank.md"), TANK).expect("written");
    assert!(alone().is_some());
    std::fs::write(place.path().join("chapters/theory.md"), THEORY.replace("Long", "Short")).expect("written");
    assert!(alone().is_none(), "another chapter changed");
}

#[test]
fn a_chapter_built_alone_has_the_pages_it_has_in_the_whole() {
    let place = thesis();
    let engine = Engine::new();
    let write = |name: &str, text: &str| std::fs::write(place.path().join(name), text).expect("written");
    let words = "Water comes in and goes out, and the sand keeps the marks. ".repeat(200);
    write("refs.bib", "@book{airy, title = {Tides}, year = 1845}\n@book{lamb, title = {Waves}, year = 1895}\n");
    write("notations.toml", "[acronyms.dns]\nshort = \"DNS\"\nlong = \"direct numerical simulation\"\n");
    write("document.md", &MAIN.replace("title = ", "bibliography = [\"refs.bib\"]\ntitle = "));
    write("chapters/theory.md", &format!("{THEORY}\nBy [@lamb]^[A note.] and @dns.\n\n{words}\n"));
    write(
        "chapters/tank.md",
        &format!("{TANK}\nBy [@airy; @lamb]^[Another.], with @dns, page [@sec:theory]{{.page}}.\n\n{words}\n"),
    );
    let open = || OpenDocument::open(place.path(), "Ana").expect("opens").0;
    let texts = |open: &OpenDocument| {
        let compiled = open.view().compiled().expect("pages");
        (0..compiled.page_count()).filter_map(|page| compiled.page_text(page)).collect::<Vec<_>>()
    };
    let mut whole = open();
    whole.refresh(&engine);
    built(&whole, &engine, &PdfChoices::default());
    let pages = texts(&whole);
    let start = pages.iter().rposition(|page| page.contains("Tank")).expect("the chapter");
    let mut alone = open().chapter_as_built("chapters/tank.md", &PdfChoices::default()).expect("alone");
    alone.refresh(&engine);
    let got = texts(&alone);
    assert!(got.len() > 1);
    assert_eq!(got, pages[start..start + got.len()]);
}

#[test]
fn a_chapter_built_alone_leaves_out_what_its_edition_does() {
    let place = thesis();
    let engine = Engine::new();
    let write = |name: &str, text: &str| std::fs::write(place.path().join(name), text).expect("written");
    let long = "Said between us.\n\n".repeat(80);
    // Both chapters have more pages for those who have it all.
    write("chapters/theory.md", &format!("{THEORY}\n::: {{only=\"internal\"}}\n{long}\n{long}:::\n"));
    write("chapters/tank.md", &format!("{TANK}\n::: {{only=\"internal\"}}\n{long}:::\n"));
    let open = || OpenDocument::open(place.path(), "Ana").expect("opens").0;
    let mut whole = open();
    whole.refresh(&engine);
    let choices = |edition: &str| PdfChoices {
        chapter: Some(String::from("chapters/tank.md")),
        edition: Some(edition.to_string()),
        ..Default::default()
    };
    let pages = |open: &OpenDocument, choices: &PdfChoices| {
        open.pdf_and_pages(&engine, choices).expect("there are pages").expect("a PDF").pages
    };
    assert_eq!((pages(&whole, &choices("")), pages(&whole, &choices("all"))), (1, 3));
    // The chapter is built alone in each edition that was built, and in no other.
    let alone = |edition: &str| open().chapter_as_built("chapters/tank.md", &choices(edition));
    let made = |edition: &str| {
        let mut alone = alone(edition).expect("the pages of the last build");
        alone.refresh(&engine);
        let choices = PdfChoices { chapter: None, ..choices(edition) };
        (alone.view().compiled().and_then(|pages| pages.page_number(0)), pages(&alone, &choices))
    };
    built(&whole, &engine, &PdfChoices { chapter: None, ..choices("") });
    assert!(alone("all").is_none(), "its first page is another");
    assert_eq!(made(""), (Some(3), 1));
    built(&whole, &engine, &choices("all"));
    assert_eq!(made(""), (Some(3), 1), "the first build is remembered");
    // The pages of the window show all: the chapter is where it is there.
    let compiled = whole.view().compiled().expect("pages");
    let is_tank = |page: &usize| compiled.page_text(*page).is_some_and(|text| text.contains("Deep, by"));
    let first = (0..compiled.page_count()).find(is_tank).and_then(|page| compiled.page_number(page));
    assert!(first > Some(3));
    assert_eq!(made("all"), (first, 3));
}

#[test]
fn a_chapter_that_asks_something_of_the_others_is_built_with_them() {
    let place = thesis();
    let engine = Engine::new();
    let is_alone = |more: &str| {
        std::fs::write(place.path().join("chapters/tank.md"), format!("{TANK}\n{more}")).expect("written");
        let mut open = OpenDocument::open(place.path(), "Ana").expect("opens").0;
        open.refresh(&engine);
        built(&open, &engine, &PdfChoices::default());
        open.chapter_as_built("chapters/tank.md", &PdfChoices::default()).is_some()
    };
    assert!(is_alone("Words.\n"));
    assert!(!is_alone("::: {.contents}\n:::\n"));
    assert!(!is_alone("```{=typst}\nSee @sec:theory.\n```\n"));
}

#[test]
fn the_page_of_a_section_is_not_that_of_a_list_written_by_hand() {
    let place = thesis();
    let engine = Engine::new();
    let list = "```{=typst}\n#outline(title: none)\n#pagebreak()\n```\n";
    std::fs::write(place.path().join("chapters/tank.md"), format!("{TANK}\n{list}\n## Runs {{#sec:runs}}\n\nForty.\n"))
        .expect("written");
    let mut open = OpenDocument::open(place.path(), "Ana").expect("opens").0;
    open.refresh(&engine);
    built(&open, &engine, &PdfChoices::default());
    let places = text_of(place.path(), "chapters/.places");
    // The chapter starts on page 3, with the list; the section is on the next.
    assert!(places.contains("\"sec:tank\" = 3") && places.contains("\"sec:runs\" = 4"), "{places}");
}

#[test]
fn a_formula_added_in_a_chapter_alone_has_the_next_number_of_the_document() {
    let place = thesis();
    let mut open = tank(place.path());
    let after = open.document().blocks()[2].id;
    let added = BlockKind::Equation(Equation { source: "e = f".into(), ..Default::default() });
    open.run(Command::InsertBlock { after: Some(after), kind: Box::new(added), continues: false, deeper: None }, None)
        .expect("put");
    let offered = open.names().after_at("eq", 10);
    let details: Vec<&str> = offered.iter().map(|offer| offer.candidate.detail.as_str()).collect();
    assert_eq!(details, ["Equation 1: a = b", "Equation 2: c = d", "Equation 3: e = f"]);
}

#[test]
fn the_line_of_a_block_is_that_of_its_file() {
    let place = thesis();
    // Written by hand: a paragraph over two lines, and empty lines that decker would not leave.
    let by_hand = TANK.replace("Deep, by @eq:first.", "\n\nDeep and long words, by\n@eq:first.");
    std::fs::write(place.path().join("chapters/tank.md"), by_hand).expect("written");
    let (open, _) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
    let lines = open.lines();
    let said: Vec<_> = open.document().blocks().iter().map(|block| lines.get(&block.id).cloned()).collect();
    let at = |file: &str, line: usize| Some((format!("chapters/{file}.md"), line));
    let theory = [5, 7, 9, 11].map(|line| at("theory", line));
    let tank = [5, 9, 12].map(|line| at("tank", line));
    assert_eq!(said, [&theory[..], &tank[..]].concat());
    // The same lines when the chapter is open alone.
    let alone = tank_lines(place.path());
    assert_eq!(alone, [5, 9, 12]);
}

/// The lines of the blocks of the second chapter, opened alone.
fn tank_lines(place: &Path) -> Vec<usize> {
    let open = tank(place);
    let lines = open.lines();
    open.document().blocks().iter().filter_map(|block| lines.get(&block.id).map(|(_, line)| *line)).collect()
}
