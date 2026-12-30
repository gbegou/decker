//! What is promised to a person about a document whose chapters are in files of their own
//! (`docs/dev/architecture/files.md` and `chapters.md`): saved, stopped half way, changed by
//! someone else, missing.

use std::collections::BTreeMap;
use std::path::Path;

use decker_doc::edit::Command;
use decker_doc::{BlockId, BlockKind, Part, Position};
use decker_session::{FolderError, OpenDocument, Outside};
use decker_text::Text;

/// The text of a document of two chapters in files, then the list of works.
const MAIN: &str = "+++\ntitle = \"Tides\"\n+++\n\nBefore.\n\n::: {.chapter file=\"chapters/tank.md\"}\n:::\n\n::: {.chapter file=\"chapters/theory.md\"}\n:::\n\n::: {#refs}\n:::\n";

/// The file of a chapter with this title and these words, as decker writes it.
fn chapter(title: &str, words: &str) -> String {
    format!("+++\nmain = \"../document.md\"\n+++\n\n# {title}\n\n{words}\n")
}

/// A folder with files in it, removed when the value is dropped.
fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::create_dir(place.path().join("chapters")).expect("made");
    for (name, text) in files {
        std::fs::write(place.path().join(name), text).expect("written");
    }
    place
}

/// The document of two chapters.
fn thesis() -> tempfile::TempDir {
    let (tank, theory) = (chapter("Tank", "Deep."), chapter("Theory", "Long."));
    folder(&[("document.md", MAIN), ("chapters/tank.md", &tank), ("chapters/theory.md", &theory)])
}

/// Opens the document of a folder, which has no unsaved work.
fn open(place: &Path) -> OpenDocument {
    let (open, recovery) = OpenDocument::open(place, "Ana").expect("the document opens");
    assert_eq!(recovery, None);
    open
}

/// Every file of a folder but those of the versions, with its text.
fn files(place: &Path) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut folders = vec![place.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
                continue;
            }
            let name = entry.path().strip_prefix(place).expect("inside").to_string_lossy().replace('\\', "/");
            found.insert(name, std::fs::read_to_string(entry.path()).expect("a text"));
        }
    }
    found
}

/// Writes a file as someone else would, a moment later.
fn write_outside(place: &Path, name: &str, text: &str) {
    let path = place.join(name);
    std::fs::write(&path, text).expect("written");
    let at = std::fs::metadata(&path).and_then(|data| data.modified()).expect("its date");
    let later = at + std::time::Duration::from_secs(5);
    let file = std::fs::File::options().write(true).open(&path).expect("opened");
    file.set_modified(later).expect("dated");
}

/// The block that has these words.
fn block(open: &OpenDocument, words: &str) -> BlockId {
    let has = |block: &&decker_doc::Block| block.kind.text(&Part::Body).is_some_and(|text| text.to_plain() == words);
    open.document().blocks().iter().find(has).unwrap_or_else(|| panic!("no block says {words}")).id
}

/// Types at the start of the block that has these words.
fn type_in(open: &mut OpenDocument, at: &str, words: &str) {
    let at = Position::body(block(open, at), 0);
    open.run(Command::Insert { at: at.clone(), text: Text::plain(words) }, Some(at)).expect("typed");
}

/// The words of all blocks, one after the other.
fn words(open: &OpenDocument) -> String {
    let texts = open.document().blocks().iter().filter_map(|block| block.kind.text(&Part::Body));
    texts.map(Text::to_plain).collect::<Vec<_>>().join("|")
}

/// What is said of the chapters that were not read.
fn problems(open: &OpenDocument) -> Vec<String> {
    let said = open.chapter_problems().into_iter();
    said.map(|problem| problem.message).collect()
}

#[test]
fn a_save_writes_the_chapters_that_changed_and_leaves_the_others_as_they_were_written() {
    // Written by hand, in other letters than decker's.
    let theory = "Theory\n======\n\nLong *and* wide.\n";
    let tank = chapter("Tank", "Deep.");
    let place = folder(&[("document.md", MAIN), ("chapters/tank.md", &tank), ("chapters/theory.md", theory)]);
    let mut open = open(place.path());
    type_in(&mut open, "Deep.", "Very ");
    assert_eq!(open.save().expect("saved"), Vec::<String>::new());
    assert!(!open.is_modified());
    let there = files(place.path());
    assert_eq!(there.len(), 3, "{there:?}");
    assert_eq!(there["document.md"], MAIN);
    assert_eq!(there["chapters/theory.md"], theory);
    assert_eq!(there["chapters/tank.md"], chapter("Tank", "Very Deep."));
    // Nothing of it is taken for someone else's work.
    assert_eq!(open.look_outside(), Outside::Nothing);
}

#[test]
fn chapters_go_in_files_and_back_and_undo_follows() {
    let whole = "# Tank\n\nDeep.\n\n# Theory\n\nLong.\n";
    let place = folder(&[("document.md", whole)]);
    std::fs::remove_dir(place.path().join("chapters")).expect("removed");
    let mut open = open(place.path());
    open.run(Command::KeepInFiles { chapters: vec![] }, None).expect("kept in files");
    open.save().expect("saved");
    let there = files(place.path());
    assert_eq!(there.keys().collect::<Vec<_>>(), ["chapters/tank.md", "chapters/theory.md", "document.md"]);
    assert_eq!(there["chapters/theory.md"], chapter("Theory", "Long."));
    assert!(!there["document.md"].contains("Deep"));

    open.undo(None).expect("undone").expect("a step");
    open.save().expect("saved");
    assert_eq!(files(place.path()), BTreeMap::from([("document.md".to_string(), whole.to_string())]));
    assert!(!place.path().join("chapters").exists(), "a folder left empty goes too");
    open.redo(None).expect("done again").expect("a step");
    open.save().expect("saved");
    assert_eq!(files(place.path()), there);

    let tank = block(&open, "Tank");
    open.run(Command::RenameChapterFile { chapter: tank, file: "pool.md".into() }, None).expect("renamed");
    open.save().expect("saved");
    let names: Vec<String> = files(place.path()).into_keys().collect();
    assert_eq!(names, ["chapters/theory.md", "document.md", "pool.md"]);
}

/// A save that the disk refuses at one file, after which the program stops. The next opening
/// offers the whole work, whatever was written before.
#[test]
fn a_save_that_stops_between_two_files_loses_nothing() {
    for stopped_at in ["chapters/tank.md", "chapters/theory.md", "chapters/late.md", "document.md"] {
        let place = thesis();
        let mut before = open(place.path());
        type_in(&mut before, "Deep.", "Very ");
        type_in(&mut before, "Long.", "Too ");
        type_in(&mut before, "Before.", "Long ");
        // A new chapter, in a file that is not there yet.
        let after = Some(block(&before, "Too Long."));
        let heading = decker_doc::Heading { text: Text::plain("Late"), ..decker_doc::Heading::default() };
        let late =
            Command::InsertBlock { after, kind: Box::new(BlockKind::Heading(heading)), continues: false, deeper: None };
        before.run(late, None).expect("put in");
        let after = Some(block(&before, "Late"));
        let kind = Box::new(BlockKind::Paragraph(decker_doc::Paragraph { text: Text::plain("Last.") }));
        before.run(Command::InsertBlock { after, kind, continues: false, deeper: None }, None).expect("put in");
        before.run(Command::KeepInFiles { chapters: vec![] }, None).expect("kept in files");
        let whole = before.text().expect("written");

        // What stands where the file is written first refuses it.
        let (folder, name) = stopped_at.rsplit_once('/').unwrap_or(("", stopped_at));
        let wall = place.path().join(folder).join(format!(".{name}.saving"));
        std::fs::create_dir_all(wall.join("inside")).expect("made");
        assert!(matches!(before.save(), Err(FolderError::Io { .. })), "{stopped_at}");
        assert!(before.is_modified());
        // The program stops here.
        drop(before);
        std::fs::remove_dir_all(&wall).expect("removed");

        let (mut after, offered) = OpenDocument::open(place.path(), "Ana").expect("it opens");
        assert_eq!(offered.as_deref(), Some(whole.as_str()), "{stopped_at}");
        after.use_recovery(&whole).expect("taken back");
        type_in(&mut after, "Very Deep.", "Still ");
        after.save().unwrap_or_else(|error| panic!("{stopped_at}: {error}"));
        let there = files(place.path());
        let names: Vec<_> = there.keys().map(String::as_str).collect();
        assert_eq!(names, ["chapters/late.md", "chapters/tank.md", "chapters/theory.md", "document.md"]);
        assert_eq!(there["chapters/tank.md"], chapter("Tank", "Still Very Deep."));
        assert_eq!(words(&open(place.path())), words(&after));
    }
}

#[test]
fn a_save_the_disk_refused_can_be_tried_again_and_is_no_work_of_someone_else() {
    let place = thesis();
    let mut open = open(place.path());
    type_in(&mut open, "Deep.", "Very ");
    type_in(&mut open, "Before.", "Long ");
    let wall = place.path().join(".document.md.saving/inside");
    std::fs::create_dir_all(&wall).expect("made");
    open.save().expect_err("refused");
    assert_eq!(files(place.path())["chapters/tank.md"], chapter("Tank", "Very Deep."), "written before");
    assert_eq!((open.look_outside(), open.changed_outside()), (Outside::Nothing, None));
    std::fs::remove_dir_all(place.path().join(".document.md.saving")).expect("removed");
    open.save().expect("saved");
    assert_eq!(files(place.path()).len(), 3, "and the recovery copy is gone");
}

#[test]
fn a_recovery_copy_that_says_what_the_files_do_is_no_work_to_offer() {
    let theory = "Theory\n======\n\nLong *and* wide.\n";
    let tank = chapter("Tank", "Deep.");
    let place = folder(&[("document.md", MAIN), ("chapters/tank.md", &tank), ("chapters/theory.md", theory)]);
    let whole = open(place.path()).text().expect("written");
    // The program stopped after the last file, before the copy was removed.
    let copy = place.path().join(".document.md.recovery");
    std::fs::write(&copy, whole).expect("written");
    open(place.path());
    assert!(!copy.exists());
}

#[test]
fn a_chapter_someone_else_changed_is_read_again_beside_unsaved_work_in_another() {
    let place = thesis();
    let mut open = open(place.path());
    type_in(&mut open, "Long.", "Too ");
    type_in(&mut open, "Deep.", "Very ");
    open.save().expect("saved");
    // A paragraph at the end of the second chapter: undoing puts nothing at a wrong rank.
    type_in(&mut open, "Too Long.", "Far ");
    let gone = block(&open, "Far Too Long.");
    open.run(Command::RemoveBlock { block: gone }, None).expect("removed");

    write_outside(place.path(), "chapters/tank.md", &chapter("Tank", "Theirs.\n\nAnd more.\n\nAnd more still."));
    assert_eq!(open.look_outside(), Outside::Chapters);
    assert_eq!(words(&open), "Before.|Tank|Theirs.|And more.|And more still.|Theory");
    assert!(open.is_modified());
    assert_eq!(open.look_outside(), Outside::Nothing);

    // What was done in the other can be undone, up to the step that was in the chapter read.
    open.undo(None).expect("undone").expect("a step");
    assert_eq!(words(&open), "Before.|Tank|Theirs.|And more.|And more still.|Theory|Far Too Long.");
    open.undo(None).expect("undone").expect("a step");
    assert_eq!(words(&open), "Before.|Tank|Theirs.|And more.|And more still.|Theory|Too Long.");
    assert_eq!(open.undo(None).expect("nothing to undo"), None);
    open.redo(None).expect("done again").expect("a step");
    open.save().expect("saved");
    let there = files(place.path());
    assert_eq!(there["chapters/tank.md"], chapter("Tank", "Theirs.\n\nAnd more.\n\nAnd more still."));
    assert_eq!(there["chapters/theory.md"], chapter("Theory", "Far Too Long."));
}

#[test]
fn a_chapter_read_again_with_nothing_unsaved_leaves_nothing_unsaved() {
    let place = thesis();
    let mut open = open(place.path());
    write_outside(place.path(), "chapters/tank.md", &chapter("Tank", "Theirs."));
    assert_eq!(open.look_outside(), Outside::Chapters);
    assert!(!open.is_modified());
    // One that is on its way is not lost: it is a chapter not read until it is whole.
    write_outside(place.path(), "chapters/tank.md", "+++\nmain = \"../document.md\"\nother = 1\n+++\n\n# Tank\n");
    write_outside(place.path(), "chapters/theory.md", &chapter("Theory", "Theirs too."));
    assert_eq!(open.look_outside(), Outside::Chapters);
    assert_eq!(problems(&open).len(), 1);
    std::fs::remove_file(place.path().join("chapters/tank.md")).expect("removed");
    write_outside(place.path(), "chapters/tank.md", &chapter("Tank", "Whole."));
    write_outside(place.path(), "chapters/tank.md", &chapter("Tank", "Whole, and later."));
    let _ = open.look_outside();
    assert_eq!(words(&open), "Before.|Tank|Whole, and later.|Theory|Theirs too.");
    assert_eq!((problems(&open).len(), open.is_modified()), (0, false));
}

#[test]
fn a_chapter_changed_on_both_sides_is_asked_about_by_name() {
    let theirs = chapter("Tank", "Theirs.");
    let conflict = || {
        let place = thesis();
        let mut open = open(place.path());
        type_in(&mut open, "Deep.", "Very ");
        type_in(&mut open, "Long.", "Too ");
        write_outside(place.path(), "chapters/tank.md", &theirs);
        assert_eq!(open.look_outside(), Outside::Conflict);
        assert_eq!(open.look_outside(), Outside::Nothing, "it is asked once");
        assert_eq!(open.chapters_changed(), ["chapters/tank.md"]);
        assert!(matches!(open.save(), Err(FolderError::Changed { path }) if path.ends_with("tank.md")));
        assert_eq!(files(place.path())["chapters/theory.md"], chapter("Theory", "Long."), "nothing was written");
        (place, open)
    };
    // Theirs is taken: what is unsaved in the other chapter stays.
    let (place, mut open) = conflict();
    open.reload_chapters().expect("read again");
    assert_eq!(words(&open), "Before.|Tank|Theirs.|Theory|Too Long.");
    assert!(open.is_modified());
    open.save().expect("saved");
    assert_eq!(files(place.path())["chapters/tank.md"], theirs);
    // Theirs is replaced.
    let (place, mut open) = conflict();
    open.save_over().expect("saved");
    assert_eq!(files(place.path())["chapters/tank.md"], chapter("Tank", "Very Deep."));
    assert_eq!((open.look_outside(), open.is_modified()), (Outside::Nothing, false));
    // The work is undone: there is nothing to ask any more, and theirs is read.
    let (_place, mut open) = conflict();
    open.undo(None).expect("undone");
    open.undo(None).expect("undone");
    assert_eq!(open.look_outside(), Outside::Chapters);
    assert_eq!(words(&open), "Before.|Tank|Theirs.|Theory|Long.");
}

#[test]
fn the_main_text_someone_else_changed_is_read_beside_unsaved_work_in_a_chapter() {
    let place = thesis();
    let mut open = open(place.path());
    type_in(&mut open, "Deep.", "Very ");
    write_outside(place.path(), "document.md", &MAIN.replace("Before.", "Dedicated to nobody."));
    // The save that comes before the look does the same.
    open.save().expect("saved");
    assert_eq!(words(&open), "Dedicated to nobody.|Tank|Very Deep.|Theory|Long.");
    assert!(files(place.path())["document.md"].contains("nobody"));

    // Theirs has no such chapter any more: the work in it would be nowhere.
    type_in(&mut open, "Very Deep.", "Very, ");
    let without = MAIN.replace("::: {.chapter file=\"chapters/tank.md\"}\n:::\n\n", "");
    write_outside(place.path(), "document.md", &without);
    assert_eq!(open.look_outside(), Outside::Conflict);
    assert_eq!(open.chapters_changed(), Vec::<String>::new(), "it is about the whole");
    assert!(matches!(open.save(), Err(FolderError::Changed { path }) if path.ends_with("document.md")));
    open.save_over().expect("saved");
    assert_eq!(open.look_outside(), Outside::Nothing);
    let again = self::open(place.path());
    assert_eq!(words(&again), "Before.|Tank|Very, Very Deep.|Theory|Long.".replace("Before.", "Dedicated to nobody."));
}

#[test]
fn the_file_of_a_chapter_someone_else_took_out_of_the_document_stays_in_the_folder() {
    let place = thesis();
    let mut open = open(place.path());
    type_in(&mut open, "Deep.", "Very ");
    let theory = files(place.path())["chapters/theory.md"].clone();
    let without = MAIN.replace("::: {.chapter file=\"chapters/theory.md\"}\n:::\n", "");
    assert_ne!(without, MAIN);
    write_outside(place.path(), "document.md", &without);
    open.save().expect("saved");
    assert_eq!(words(&open), "Before.|Tank|Very Deep.");
    // Whoever took it out left the file: it is not for this program to remove it.
    assert_eq!(files(place.path()).get("chapters/theory.md"), Some(&theory));
}

#[test]
fn a_chapter_that_is_missing_is_told_and_its_file_is_never_written() {
    let place = thesis();
    let path = place.path().join("chapters/tank.md");
    let text = std::fs::read_to_string(&path).expect("read");
    std::fs::remove_file(&path).expect("removed");
    let mut open = open(place.path());
    assert_eq!(problems(&open), ["chapters/tank.md is not found."]);
    type_in(&mut open, "Long.", "Too ");
    open.save().expect("saved");
    assert!(!path.exists());
    assert_eq!(files(place.path())["document.md"], MAIN);

    // It comes back: it is read, whatever is unsaved elsewhere.
    type_in(&mut open, "Too Long.", "Far ");
    write_outside(place.path(), "chapters/tank.md", &text);
    assert_eq!(open.look_outside(), Outside::Chapters);
    assert_eq!(words(&open), "Before.|Tank|Deep.|Theory|Far Too Long.");
    assert_eq!(problems(&open), Vec::<String>::new());
}

#[test]
fn what_is_typed_in_the_place_of_a_chapter_not_read_is_not_saved_over_it() {
    let place = thesis();
    let odd = "+++\nsomething = 3\n+++\n\n# Tank\n";
    std::fs::write(place.path().join("chapters/tank.md"), odd).expect("written");
    let mut open = open(place.path());
    assert!(problems(&open)[0].starts_with("chapters/tank.md has a header that cannot be read"));
    type_in(&mut open, "Chapter not read: chapters/tank.md", "Hm. ");
    let refused = open.save_over().expect_err("refused").to_string();
    assert!(refused.starts_with("Could not save: chapters/tank.md has a header"), "{refused}");
    // Its text goes elsewhere, or the chapter goes: the file stays as it is.
    let heading = block(&open, "Hm. Chapter not read: chapters/tank.md");
    open.run(Command::RemoveBlock { block: heading }, None).expect("removed");
    open.save().expect("saved");
    assert_eq!(problems(&open), Vec::<String>::new());
    let there = files(place.path());
    assert_eq!(there["chapters/tank.md"], odd);
    assert!(!there["document.md"].contains("tank.md"));
}

#[test]
fn a_file_decker_did_not_read_is_never_written_over() {
    let notes = "My notes on the tank.\n";
    let place = folder(&[("document.md", "# Tank\n\nDeep.\n"), ("chapters/tank.md", notes), ("notes.md", notes)]);
    let mut open = open(place.path());
    open.run(Command::KeepInFiles { chapters: vec![] }, None).expect("kept in files");
    open.save().expect("saved");
    assert_eq!(files(place.path())["chapters/tank-2.md"], chapter("Tank", "Deep."));
    let tank = block(&open, "Tank");
    let to = |file: &str| Command::RenameChapterFile { chapter: tank, file: file.into() };
    let refused = open.run(to("notes.md"), None).expect_err("refused").to_string();
    assert!(refused.contains("already in the folder"), "{refused}");
    // One that came after the name was chosen.
    open.run(to("chapters/late.md"), None).expect("renamed");
    std::fs::write(place.path().join("chapters/late.md"), notes).expect("written");
    for refused in [open.save(), open.save_over()] {
        assert!(matches!(refused, Err(FolderError::NotOurs { path }) if path == "chapters/late.md"));
    }
    let there = files(place.path());
    assert_eq!([&there["chapters/tank.md"], &there["notes.md"], &there["chapters/late.md"]], [notes; 3]);
}

#[test]
fn a_file_no_chapter_has_any_more_stays_when_someone_else_wrote_in_it() {
    let place = thesis();
    let mut open = open(place.path());
    open.run(Command::KeepInMain { chapters: vec![] }, None).expect("kept in the main file");
    write_outside(place.path(), "chapters/tank.md", &chapter("Tank", "Theirs."));
    assert_eq!(open.look_outside(), Outside::Conflict);
    assert!(matches!(open.save(), Err(FolderError::Changed { .. })));
    assert_eq!(open.save_over().expect("saved"), ["chapters/tank.md"]);
    let there = files(place.path());
    assert_eq!(there["chapters/tank.md"], chapter("Tank", "Theirs."));
    assert_eq!(there.len(), 2, "the other is gone: {there:?}");
    assert!(there["document.md"].contains("Deep."));
}

#[test]
fn reading_their_version_of_a_chapter_that_was_put_in_the_text_here_reads_everything_again() {
    let place = thesis();
    let mut open = open(place.path());
    open.run(Command::KeepInMain { chapters: vec![] }, None).expect("kept in the main file");
    write_outside(place.path(), "chapters/tank.md", &chapter("Tank", "Theirs."));
    assert_eq!(open.look_outside(), Outside::Conflict);
    open.reload_chapters().expect("read");
    assert_eq!(words(&open), "Before.|Tank|Theirs.|Theory|Long.");
}

#[test]
fn a_chapter_whose_file_an_older_version_left_out_is_named_again_in_the_source() {
    let place = thesis();
    // What an older version saves: it knows no chapters in files.
    let older = MAIN.replace(" file=\"chapters/tank.md\"", "").replace(" file=\"chapters/theory.md\"", "");
    std::fs::write(place.path().join("document.md"), older).expect("written");
    let mut open = open(place.path());
    assert!(open.document().chapter_files().is_empty());
    open.set_source(MAIN).expect("read");
    open.save().expect("saved");
    let there = files(place.path());
    assert_eq!(there["document.md"], MAIN);
    assert_eq!(there["chapters/tank.md"], chapter("Tank", "Deep."), "the file is as it was");
    let (again, _) = OpenDocument::open(place.path(), "Ana").expect("opened");
    assert_eq!(files(place.path()), there);
    let words: Vec<String> =
        again.document().blocks().iter().filter_map(|block| block.kind.text(&Part::Body).map(Text::to_plain)).collect();
    assert!(words.contains(&"Deep.".to_string()), "{words:?}");
}

#[test]
fn the_document_goes_on_in_a_copy_with_its_chapters() {
    let (place, copy) = (thesis(), thesis());
    let mut open = open(place.path());
    type_in(&mut open, "Deep.", "Very ");
    write_outside(copy.path(), "chapters/tank.md", &chapter("Tank", "Very Deep."));
    let revision = open.revision();
    type_in(&mut open, "Long.", "Too ");
    open.goes_on(copy.path(), revision);
    assert!(open.is_modified());
    open.save().expect("saved");
    assert_eq!(files(copy.path())["chapters/theory.md"], chapter("Theory", "Too Long."));
    assert_eq!(files(place.path()), files(thesis().path()), "the original stays as it was");
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_folder_is_neither_read_nor_written() {
    let (place, elsewhere) = (thesis(), tempfile::tempdir().expect("a folder"));
    let secret = elsewhere.path().join("secret.md");
    std::fs::write(&secret, "# Secret\n").expect("written");
    std::fs::remove_file(place.path().join("chapters/tank.md")).expect("removed");
    std::os::unix::fs::symlink(&secret, place.path().join("chapters/tank.md")).expect("linked");
    std::os::unix::fs::symlink(elsewhere.path(), place.path().join("out")).expect("linked");
    let mut open = open(place.path());
    assert_eq!(problems(&open), ["chapters/tank.md is a link out of the folder of the document."]);
    let theory = block(&open, "Theory");
    open.run(Command::RenameChapterFile { chapter: theory, file: "out/theory.md".into() }, None).expect("renamed");
    let refused = open.save().expect_err("refused").to_string();
    assert!(refused.starts_with("Could not save: out/theory.md is a link out of the folder"), "{refused}");
    assert_eq!(std::fs::read_dir(elsewhere.path()).expect("the folder").count(), 1);
    assert_eq!(std::fs::read_to_string(&secret).expect("read"), "# Secret\n");
}

#[test]
fn text_of_the_main_file_after_a_chapter_is_not_lost_when_the_main_file_is_saved() {
    let main = "Before.\n\n::: {.chapter file=\"chapters/tank.md\"}\n:::\n\nTyped after it by hand.\n";
    let place = folder(&[("document.md", main), ("chapters/tank.md", &chapter("Tank", "Deep."))]);
    let mut document = open(place.path());
    type_in(&mut document, "Before.", "Long ");
    document.save().expect("saved");
    // It is in the chapter: the document has no other place for it.
    assert!(files(place.path())["chapters/tank.md"].ends_with("Deep.\n\nTyped after it by hand.\n"));
    assert_eq!(words(&open(place.path())), "Long Before.|Tank|Deep.|Typed after it by hand.");
}

#[test]
fn an_empty_file_is_a_chapter_to_write() {
    let place = thesis();
    write_outside(place.path(), "chapters/tank.md", "");
    let mut document = open(place.path());
    assert_eq!((words(&document).as_str(), problems(&document).len()), ("Before.||Theory|Long.", 0));
    type_in(&mut document, "", "Tank");
    document.save().expect("saved");
    assert_eq!(files(place.path())["chapters/tank.md"], "+++\nmain = \"../document.md\"\n+++\n\n# Tank\n");
}

#[test]
fn a_second_chapter_written_in_the_file_of_one_is_not_lost_when_the_first_is_saved() {
    let place = thesis();
    let two = format!("{}\n# Runs\n\nForty of them.\n", chapter("The tank", "Long."));
    write_outside(place.path(), "chapters/tank.md", &two);
    let mut document = open(place.path());
    type_in(&mut document, "Long.", "Very ");
    document.save().expect("saved");
    drop(document);
    let again = open(place.path());
    assert!(words(&again).contains("Forty of them."), "{}", words(&again));
    assert_eq!(words(&again).matches("Runs").count(), 1);
}

#[test]
fn two_versions_git_left_in_a_chapter_are_tracked_changes_and_the_next_save_takes_the_marks_out() {
    let two = "Yes.\n\n<<<<<<< HEAD\nDeep.\n=======\nLong.\n>>>>>>> ben\n";
    let place = folder(&[
        ("document.md", "::: {.chapter file=\"chapters/a.md\"}\n:::\n"),
        ("chapters/a.md", &chapter("A", two)),
    ]);
    let mut open = open(place.path());
    assert!(!words(&open).contains("<<<<<<<"), "{}", words(&open));
    assert!(open.document().put_right.iter().any(|one| one.code == "git.two_versions"));
    open.save().expect("saved");
    let saved = files(place.path())["chapters/a.md"].clone();
    assert!(!saved.contains("=======") && saved.contains("author=\"ben\""), "{saved}");
}
