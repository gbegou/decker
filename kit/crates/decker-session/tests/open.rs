//! An open document, from the outside: what an app does with one, without the thread.

use std::path::Path;

use decker_doc::edit::{Command, Decision, Scope};
use decker_doc::{BlockId, FileMetadata, Part, Position};
use decker_session::{check_pdf, OpenDocument, Outside, PdfChoices, TheirCopy, Told, DOCUMENT_FILE};
use decker_text::Text;
use decker_typeset::Engine;

/// A folder with a document in it, removed when the value is dropped.
fn folder(text: &str) -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("the document is written");
    place
}

/// Opens the document of a folder.
fn open(place: &Path) -> OpenDocument {
    let (open, recovery) = OpenDocument::open(place, "Ana").expect("the document opens");
    assert_eq!(recovery, None);
    open
}

/// The first block of an open document.
fn first(open: &OpenDocument) -> BlockId {
    open.document().blocks()[0].id
}

/// Types words at an offset of the first block, with the caret there.
fn type_in(open: &mut OpenDocument, at: usize, words: &str) -> Option<Position> {
    let at = Position::body(first(open), at);
    let command = Command::Insert { at: at.clone(), text: Text::plain(words) };
    open.run(command, Some(at)).expect("typed").caret
}

/// The words of the first block.
fn words(open: &OpenDocument) -> String {
    open.document().text(first(open), &Part::Body).map(Text::to_plain).unwrap_or_default()
}

/// The file of the document, as it is on the disk.
fn on_disk(place: &Path) -> String {
    std::fs::read_to_string(place.join(DOCUMENT_FILE)).expect("the document is there")
}

/// Writes the file of the document as another program would, a moment later: some
/// systems note the time a file was written to the second only.
fn write_outside(place: &Path, name: &str, text: &str) {
    let path = place.join(name);
    std::fs::write(&path, text).expect("the file is written");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let file = std::fs::File::options().write(true).open(&path).expect("the file opens");
    file.set_modified(later).expect("its time is set");
}

/// What a script does and takes back leaves the document as it was: nothing is to be saved, unless something was
/// before, or the script itself saved meanwhile.
#[test]
fn a_script_that_fails_leaves_a_saved_document_saved() {
    let place = folder("Deep water.\n");
    let mut open = open(place.path());
    let mut failing = |saves: bool| {
        open.begin_step("Broken").expect("a step");
        type_in(&mut open, 0, "Very ");
        assert!(open.is_modified());
        if saves {
            open.save().expect("saved");
        }
        open.end_step(false).expect("taken back");
        assert_eq!(words(&open), "Deep water.");
        open.is_modified()
    };
    assert!(!failing(false));
    // The file has what the script wrote, and the document has not.
    assert!(failing(true));
    // There was work to save before it began: there still is.
    assert!(failing(false));
}

#[test]
fn typing_changes_the_document_and_the_revision_and_saving_writes_the_file() {
    let place = folder("Deep water.\n");
    let mut open = open(place.path());
    assert!(!open.is_modified());

    let caret = type_in(&mut open, 4, " cold");
    assert_eq!(caret, Some(Position::body(first(&open), 9)));
    assert_eq!((words(&open).as_str(), open.revision(), open.is_modified()), ("Deep cold water.", 1, true));
    assert_eq!(on_disk(place.path()), "Deep water.\n", "nothing is written before a save");

    open.save().expect("it is saved");
    assert!(!open.is_modified());
    assert_eq!(on_disk(place.path()), "Deep cold water.\n");
}

#[test]
fn letters_typed_in_a_row_are_one_step_of_undo_and_a_caret_move_starts_another() {
    let place = folder("\n");
    let mut open = open(place.path());
    // An empty file has no block: the first command adds a paragraph.
    let kind = Box::new(decker_doc::BlockKind::Paragraph(decker_doc::Paragraph::default()));
    open.run(Command::InsertBlock { after: None, kind, continues: false, deeper: None }, None).expect("a paragraph");
    for (at, letter) in ["w", "a", "v", "e"].iter().enumerate() {
        type_in(&mut open, at, letter);
    }
    // The caret is moved back to the start: what is typed there is another step.
    type_in(&mut open, 0, "A ");
    assert_eq!(words(&open), "A wave");

    open.undo(None).expect("it applies");
    assert_eq!(words(&open), "wave");
    let undone = open.undo(None).expect("it applies").expect("a step");
    assert_eq!((words(&open).as_str(), undone.caret), ("", Some(Position::body(first(&open), 0))));
    open.redo(None).expect("it applies");
    assert_eq!(words(&open), "wave");
}

#[test]
fn a_refresh_gives_the_pages_once_and_then_only_those_that_changed() {
    let place = folder("# Waves\n\nDeep water.\n\n\\newpage\n\nThe end.\n");
    let mut open = open(place.path());
    let engine = Engine::new();
    let delta = open.refresh(&engine);
    assert_eq!((delta.revision, delta.page_count, delta.pages.len()), (0, 2, 2));
    assert_eq!((delta.counts.words, delta.modified, delta.undo.clone()), (5, false, None));
    assert!(delta.pages[0].svg.starts_with("<svg"));
    let pdf = open.pdf(&engine, &PdfChoices::default()).expect("there are pages").expect("the PDF is written");
    assert!(pdf.starts_with(b"%PDF"));

    // A word added to the heading on page 1: page 2 is not sent again.
    type_in(&mut open, 5, " travel");
    let delta = open.refresh(&engine);
    let changed: Vec<usize> = delta.pages.iter().map(|page| page.index).collect();
    assert_eq!((delta.revision, changed, delta.counts.words), (1, vec![0], 6));
    assert_eq!((delta.modified, delta.undo.as_deref()), (true, Some("Typing")));

    // The caret of the place just typed at is on the first page.
    let caret = open.view().geometry().and_then(|geometry| geometry.caret(&Position::body(first(&open), 12)));
    assert_eq!(caret.map(|caret| caret.page), Some(0));
}

#[test]
fn what_is_wrong_with_the_document_comes_with_the_pages_the_most_serious_first() {
    let place = folder("+++\nbibliography = [\"r.bib\"]\n+++\n\nSee [@lost] and $speed = 1$.\n");
    std::fs::write(place.path().join("r.bib"), "@article{a, title = {T}, year = {March 2020}}").expect("written");
    let mut open = open(place.path());
    let delta = open.refresh(&Engine::new());
    let codes: Vec<&str> = delta.diagnostics.iter().map(|one| one.code).collect();
    assert_eq!(codes, ["typeset.formula", "citation.unknown", "bibliography.mended"]);
    assert_eq!(delta.page_count, 1, "the document is shown all the same");
}

#[test]
fn a_displayed_formula_that_cannot_be_read_is_said_with_its_line() {
    let place = folder("Words.\n\n$$\na =\n#f(1 2)\n$$\n\n$$ $$\n");
    let mut open = open(place.path());
    let delta = open.refresh(&Engine::new());
    let said: Vec<&str> = delta.diagnostics.iter().map(|one| one.message.as_str()).collect();
    assert_eq!(said, ["Could not typeset the formula “a = #f(1 2)”: expected comma after “#f(1”, line 2."]);
}

#[test]
fn work_that_was_not_saved_is_offered_at_the_next_opening() {
    let place = folder("Saved.\n");
    {
        let mut open = open(place.path());
        open.keep_recovery().expect("nothing to keep, nothing written");
        type_in(&mut open, 6, " And more.");
        open.keep_recovery().expect("the copy is written");
        // The program stops here without saving: `open` is dropped.
    }
    let (mut again, recovery) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
    let recovery = recovery.expect("a recovery copy is found");
    assert_eq!(words(&again), "Saved.");
    again.use_recovery(&recovery).expect("the copy is read");
    assert_eq!((words(&again).as_str(), again.is_modified()), ("Saved. And more.", true));
    again.save().expect("it is saved");

    let (_, recovery) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
    assert_eq!(recovery, None, "a save removes the copy");
}

#[test]
fn a_file_changed_by_another_program_is_read_again_unless_work_would_be_lost() {
    let place = folder("First.\n");
    let mut open = open(place.path());
    assert_eq!(open.look_outside(), Outside::Nothing);

    write_outside(place.path(), DOCUMENT_FILE, "Second.\n");
    assert_eq!(open.look_outside(), Outside::Reloaded);
    assert_eq!((words(&open).as_str(), open.is_modified()), ("Second.", false));
    assert_eq!(open.look_outside(), Outside::Nothing);

    // With unsaved work, nothing is read: the person chooses.
    type_in(&mut open, 0, "My ");
    write_outside(place.path(), DOCUMENT_FILE, "Third.\n");
    assert_eq!(open.look_outside(), Outside::Conflict);
    assert_eq!(words(&open), "My Second.");
    assert_eq!(open.look_outside(), Outside::Nothing, "it is said once");
    write_outside(place.path(), DOCUMENT_FILE, "Third, corrected.\n");
    assert_eq!(open.look_outside(), Outside::Conflict, "and again for another version");
    // A save does not write over it, until the person says so.
    let on_disk = || std::fs::read_to_string(place.path().join(DOCUMENT_FILE)).expect("read");
    let refused = open.save().expect_err("someone else wrote it").to_string();
    assert!(refused.contains("changed on disk"), "{refused}");
    assert_eq!((on_disk().as_str(), open.is_modified()), ("Third, corrected.\n", true));
    open.reload().expect("the file is read");
    assert_eq!((words(&open).as_str(), open.look_outside()), ("Third, corrected.", Outside::Nothing));
    type_in(&mut open, 0, "My ");
    write_outside(place.path(), DOCUMENT_FILE, "Fourth.\n");
    open.save_over().expect("the person said so");
    assert_eq!(on_disk(), "My Third, corrected.\n");
    assert_eq!((open.look_outside(), open.is_modified()), (Outside::Nothing, false));
}

#[test]
fn a_folder_moved_away_while_it_is_open_is_made_again_by_a_save() {
    let place = folder("First.\n");
    let inside = place.path().join("paper");
    std::fs::create_dir(&inside).expect("made");
    std::fs::rename(place.path().join(DOCUMENT_FILE), inside.join(DOCUMENT_FILE)).expect("moved");
    let mut open = open(&inside);
    std::fs::rename(&inside, place.path().join("renamed")).expect("renamed");
    assert_eq!(open.look_outside(), Outside::Nothing, "a file that is gone is no other version");
    type_in(&mut open, 0, "My ");
    open.save().expect("it is made again");
    assert_eq!(std::fs::read_to_string(inside.join(DOCUMENT_FILE)).expect("read"), "My First.\n");
}

#[test]
fn work_nobody_answered_for_survives_what_is_typed_and_saved_after_it() {
    let place = folder("Saved.\n");
    let unsaved = |text: &str| {
        let (mut open, offered) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
        type_in(&mut open, 0, text);
        open.keep_recovery().expect("the copy is written");
        offered
    };
    assert_eq!(unsaved("One, "), None);
    // The program stops, twice, with the question of the first time never answered.
    assert_eq!(unsaved("Two, ").as_deref(), Some("One, Saved.\n"));
    let (mut open, offered) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
    assert_eq!(offered.as_deref(), Some("Two, Saved.\n"), "the latest first");
    open.forget_recovery();
    type_in(&mut open, 0, "Three, ");
    open.save().expect("saved");
    let (mut open, offered) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
    assert_eq!(offered.as_deref(), Some("One, Saved.\n"));
    open.use_recovery(&offered.unwrap_or_default()).expect("taken");
    drop(open);
    let (mut open, offered) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
    assert_eq!(offered.as_deref(), Some("One, Saved.\n"), "taking is not saving");
    open.use_recovery(&offered.unwrap_or_default()).expect("taken");
    open.save().expect("saved");
    drop(open);
    assert_eq!(OpenDocument::open(place.path(), "Ana").expect("the document opens").1, None);
    assert_eq!(std::fs::read_dir(place.path()).expect("listed").count(), 1, "no copy is left behind");
}

#[test]
fn work_that_was_saved_elsewhere_is_not_offered_and_what_follows_is() {
    let place = folder("Saved.\n");
    let mut open = open(place.path());
    type_in(&mut open, 0, "New, ");
    open.keep_recovery().expect("written");
    open.kept_elsewhere(open.revision());
    open.keep_recovery().expect("nothing to write");
    assert_eq!(std::fs::read_dir(place.path()).expect("listed").count(), 1, "no recovery copy");
    assert!(open.is_modified(), "this file does not have it");
    type_in(&mut open, 0, "More, ");
    open.keep_recovery().expect("written");
    let offered = OpenDocument::open(place.path(), "Ana").expect("the document opens").1;
    assert_eq!(offered.as_deref(), Some("More, New, Saved.\n"));
}

#[test]
fn a_bibliography_named_or_changed_while_the_document_is_open_is_read() {
    let place = folder("See [@knuth].\n");
    std::fs::write(place.path().join("r.bib"), "@book{other, title = {T}}").expect("written");
    let mut open = open(place.path());
    let engine = Engine::new();
    let unknown = |open: &mut OpenDocument| {
        open.refresh(&engine).diagnostics.iter().filter(|one| one.code == "citation.unknown").count()
    };
    assert_eq!(unknown(&mut open), 1);

    // The title block now names the file: it is read, but the work is not in it.
    let mut meta = open.document().meta.clone();
    meta.bibliography = vec!["r.bib".into()];
    open.run(Command::SetMetadata(Box::new(meta)), None).expect("the title block is changed");
    assert_eq!(open.companions().bibliography.len(), 1);
    assert_eq!(unknown(&mut open), 1);

    // The work is added to the file by another program.
    write_outside(place.path(), "r.bib", "@book{knuth, title = {The TeXbook}}");
    assert_eq!(open.look_outside(), Outside::Companions);
    assert_eq!(unknown(&mut open), 0);
}

#[test]
fn the_source_is_read_and_an_edited_source_changes_the_document_in_one_step() {
    let place = folder("# Title\n\nOne.\n\nTwo.\n");
    let mut open = open(place.path());
    let ids: Vec<_> = open.document().blocks().iter().map(|block| block.id).collect();
    let source = open.source().expect("the source is written");
    assert_eq!(source, "# Title\n\nOne.\n\nTwo.\n");

    // The same source changes nothing: there is nothing to undo.
    assert_eq!(open.set_source(&source).expect("read"), None);
    assert!(!open.is_modified());

    // The middle paragraph is edited and a section is added at the end.
    let edited = "# Title\n\nOne and a half.\n\nTwo.\n\n## More\n";
    let done = open.set_source(edited).expect("read").expect("changed");
    assert_eq!(done.revision, open.revision());
    assert_eq!(open.source().expect("written"), edited);
    // The blocks that were there are the same blocks: only one more came.
    let now: Vec<_> = open.document().blocks().iter().map(|block| block.id).collect();
    assert_eq!(now[..3], ids[..]);
    assert_eq!(now.len(), 4);

    // One undo takes the whole edit back.
    open.undo(None).expect("undone");
    assert_eq!(open.source().expect("written"), source);
}

#[test]
fn a_source_that_cannot_be_read_leaves_the_document_as_it_is() {
    let place = folder("One.\n");
    let mut open = open(place.path());
    // The header is not valid TOML.
    let refused = open.set_source("+++\ntitle = \n+++\n\nOne.\n");
    assert!(refused.is_err());
    assert_eq!(words(&open), "One.");
    assert!(!open.is_modified());
}

#[test]
fn what_a_co_author_changed_is_received_as_tracked_changes_under_their_name() {
    let base = "The first paragraph of all.\n\nThe second paragraph of all.\n";
    let theirs = "The first paragraph of all.\n\nThe second paragraph of all, theirs.\n\nA new end.\n";
    // Ours edited the first paragraph since the base.
    let place = folder("The first paragraph of all, ours.\n\nThe second paragraph of all.\n");
    let mut open = open(place.path());
    let copy = TheirCopy { base: base.into(), theirs: theirs.into(), author: "Ben".into(), ..TheirCopy::default() };
    let (told, done) = open.receive(&copy).expect("read");
    assert_eq!((told, done.is_some()), (Told { to_review: 2, ..Told::default() }, true));
    let review = decker_doc::review(open.document());
    assert_eq!(review.changes.len(), 2);
    assert!(review.changes.iter().all(|change| change.revision.author == "Ben"));

    // Accepting everything gives both people's work.
    open.run(Command::Decide { scope: Scope::All, decision: Decision::Accept }, None).expect("accepted");
    let both = "The first paragraph of all, ours.\n\nThe second paragraph of all, theirs.\n\nA new end.\n";
    assert_eq!(open.source().expect("written"), both);

    // Receiving what we already have changes nothing.
    assert_eq!(open.receive(&copy).expect("read"), (Told::default(), None));
}

#[test]
fn the_changes_we_proposed_are_not_among_those_that_wait_for_us() {
    let ours =
        "The first paragraph of all.\n\n::: {.insertion author=\"Ana\" date=\"2026-12-01T10:00:00Z\"}\nOurs.\n:::\n";
    let place = folder(ours);
    let mut open = open(place.path());
    open.set_author("Ana");
    let theirs = ours.replace("of all.", "of all, theirs.");
    let copy = TheirCopy { base: ours.into(), theirs, author: "Ben".into(), ..TheirCopy::default() };
    let (told, _) = open.receive(&copy).expect("read");
    assert_eq!((told.to_review, decker_doc::review(open.document()).changes.len()), (1, 2));
}

#[test]
fn a_pdf_is_as_the_document_says_and_as_is_chosen_for_it_alone() {
    let place = folder(
        "+++\ntitle = \"Tides\"\n[[authors]]\nname = \"Ana Kervella\"\n[file]\nsubject = \"Quokka\"\n+++\n\n\
         One.\n\n\\newpage\n\nTwo, $x$.\n",
    );
    let mut open = open(place.path());
    let engine = Engine::new();
    open.refresh(&engine);
    let made = |choices: &PdfChoices| {
        let pdf = open.pdf(&engine, choices).expect("there are pages")?;
        Ok::<String, String>(String::from_utf8_lossy(&pdf).into_owned())
    };
    let usual = PdfChoices::default();
    let whole = made(&usual).expect("a PDF");
    assert!(whole.contains("Kervella") && whole.contains("Quokka") && whole.contains("<xmpTPg:NPages>2<"));
    let one = made(&PdfChoices { pages: "2".into(), ..usual.clone() }).expect("a PDF");
    assert!(one.contains("<xmpTPg:NPages>1<"));
    assert_eq!(
        made(&PdfChoices { pages: "3".into(), ..usual.clone() }),
        Err("There is no page 3: the document has 2 pages.".into())
    );

    // The authors hidden for this file: the pages are made anew, and are smaller.
    let hidden = made(&PdfChoices { hide_authors: Some(true), ..usual.clone() }).expect("a PDF");
    assert!(!hidden.contains("Kervella") && hidden.contains("Quokka"));
    let anonymous = FileMetadata { anonymous: true, ..FileMetadata::default() };
    let anonymous = PdfChoices { metadata: Some(anonymous), ..usual.clone() };
    let blind = made(&anonymous).expect("a PDF");
    assert!(!blind.contains("Kervella") && !blind.contains("Quokka") && !blind.contains("Tides"));
    assert!(!open.is_modified(), "the document is as it was");

    // What the check says beforehand is what the export refuses.
    let accessible = PdfChoices { standard: Some("ua-1".into()), ..anonymous };
    let codes = |choices: &PdfChoices| -> Vec<String> {
        check_pdf(&open.for_file(choices.copied(), None).expect("a file"), choices)
            .into_iter()
            .map(|one| one.code.into())
            .collect()
    };
    assert_eq!(codes(&accessible), ["pdf.anonymous"]);
    let part = PdfChoices { pages: "1".into(), metadata: None, ..accessible.clone() };
    assert_eq!(codes(&part), ["pdf.pages"]);
    assert!(made(&part).expect_err("refused").contains("all the pages"));
    assert!(made(&accessible).expect_err("refused").contains("anonymous"));
    assert!(codes(&PdfChoices { standard: Some("a-2b".into()), ..usual }).is_empty());
}

#[test]
fn a_page_shows_a_change_proposed_for_the_layout() {
    let proposal = |id: u32, path: &str, before: &str, to: &str| {
        format!("[[proposals]]\nid = {id}\nlabel = \"Try\"\n[[proposals.changes]]\npath = {path}\n{before}to = {to}\n")
    };
    let two = proposal(1, "[\"page\", \"columns\"]", "", "2");
    let late = proposal(2, "[\"text\", \"size\"]", "before = \"9pt\"\n", "\"14pt\"");
    let words = "The tide rises twice a day. ".repeat(60);
    let place = folder(&format!("+++\n{two}{late}+++\n\n{words}\n"));
    let mut open = open(place.path());
    let engine = Engine::new();
    let now = open.refresh(&engine).pages[0].clone();
    let page = open.proposed_layout_page(&engine, 1).expect("typeset").expect("it applies");
    assert_eq!((page.width, page.index), (now.width, 0));
    assert_ne!(page.svg, now.svg);
    assert_eq!(open.document().layout.page.columns, 1, "only a picture");
    // One of an option changed since, and one that is not there, have none.
    assert_eq!(open.proposed_layout_page(&engine, 2), Ok(None));
    assert_eq!(open.proposed_layout_page(&engine, 9), Ok(None));
}
