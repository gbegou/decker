//! Unsaved work stays on the computer it was typed on: the recovery copies of a document or a
//! presentation that is a folder are in the data folder of decker, and not in the folder, which may
//! be copied to other computers (`docs/dev/architecture/files.md`, "What is promised").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use decker_container::{Area, KeptWork};
use decker_session::{has_unsaved_work, FolderError, OpenDocument, OpenPresentation, Outside};

/// A computer: its data folder and the folder of a document, all in a temporary folder.
struct Computer {
    /// The temporary folder.
    home: tempfile::TempDir,
}

impl Computer {
    /// A computer with a document in the folder `paper`.
    fn new() -> Computer {
        let computer = Computer { home: tempfile::tempdir().expect("a folder to write in") };
        std::fs::create_dir(computer.paper()).expect("made");
        std::fs::write(computer.paper().join("document.md"), "Saved.\n").expect("written");
        computer
    }

    /// The folder of the document.
    fn paper(&self) -> PathBuf {
        self.home.path().join("paper")
    }

    /// The place of the unsaved work.
    fn kept(&self) -> Option<KeptWork> {
        Some(KeptWork::beside(&Area::at(&self.home.path().join("data/open"))))
    }

    /// Opens a document of this computer, and gives the work it offers.
    fn open(&self, path: &Path) -> (OpenDocument, Option<String>) {
        OpenDocument::open_keeping(path, "Ana", self.kept()).expect("it opens")
    }

    /// Types something in a document, keeps it aside, and stops.
    fn stopped_with(&self, path: &Path, text: &str) {
        let (mut open, _) = self.open(path);
        open.set_source(text).expect("read");
        open.keep_recovery().expect("kept");
    }

    /// How many texts have unsaved work kept.
    fn kept_works(&self) -> usize {
        std::fs::read_dir(self.home.path().join("data/kept")).map_or(0, Iterator::count)
    }
}

/// The files of a folder and of those in it, by their paths in it.
fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(folder).expect("listed").flatten() {
        let name = PathBuf::from(entry.file_name());
        if entry.path().is_dir() {
            found.extend(files(&entry.path()).into_iter().map(|(inside, bytes)| (name.join(inside), bytes)));
        } else {
            found.insert(name, std::fs::read(entry.path()).expect("read"));
        }
    }
    found
}

/// Does what a synchronizer does: `to` then holds what `from` holds.
fn synchronized(from: &Path, to: &Path) {
    let _ = std::fs::remove_dir_all(to);
    for (name, bytes) in files(from) {
        let file = to.join(name);
        std::fs::create_dir_all(file.parent().expect("in a folder")).expect("made");
        std::fs::write(file, bytes).expect("written");
    }
}

#[test]
fn unsaved_work_is_not_offered_on_another_computer_and_nobody_there_can_drop_it() {
    let (ana, ben) = (Computer::new(), Computer::new());
    ana.stopped_with(&ana.paper(), "Saved.\n\nUnsaved work of Ana.\n");
    assert_eq!(files(&ana.paper()).len(), 1, "nothing of it is in the folder");

    synchronized(&ana.paper(), &ben.paper());
    let (mut of_ben, offered) = ben.open(&ben.paper());
    assert_eq!(offered, None);
    of_ben.forget_recovery();
    of_ben.set_source("Saved.\n\nBy Ben.\n").expect("read");
    of_ben.save().expect("saved");
    drop(of_ben);
    synchronized(&ben.paper(), &ana.paper());

    // The text is another one now, and the folder was made again: Ana is asked all the same.
    let (open, offered) = ana.open(&ana.paper());
    assert_eq!(offered.as_deref(), Some("Saved.\n\nUnsaved work of Ana.\n"));
    assert_eq!(open.text().expect("written"), "Saved.\n\nBy Ben.\n");
    assert_eq!(files(&ana.paper()).len(), 1);
}

#[test]
fn a_folder_that_is_renamed_or_moved_offers_its_work_and_a_copy_of_it_does_not() {
    let ana = Computer::new();
    ana.stopped_with(&ana.paper(), "Unsaved.\n");
    let [copy, renamed, moved] = ["copy", "renamed", "moved"].map(|name| ana.home.path().join(name));
    synchronized(&ana.paper(), &copy);
    assert_eq!(ana.open(&copy).1, None);

    std::fs::rename(ana.paper(), &renamed).expect("renamed");
    assert_eq!(ana.open(&renamed).1.as_deref(), Some("Unsaved.\n"));
    // To another disk: the folder there is another one with the same text.
    synchronized(&renamed, &moved);
    std::fs::remove_dir_all(&renamed).expect("removed");
    let (mut open, offered) = ana.open(&moved);
    open.use_recovery(&offered.expect("offered")).expect("taken");
    open.save().expect("saved");
    assert_eq!(ana.kept_works(), 0);
    assert_eq!(std::fs::read_to_string(moved.join("document.md")).expect("read"), "Unsaved.\n");
}

#[test]
fn a_copy_that_is_in_the_folder_is_offered_and_goes_once_answered() {
    let ana = Computer::new();
    let inside = ana.paper().join(".document.md.recovery");
    std::fs::write(&inside, "Of before.\n").expect("written");
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    assert!(!inside.exists());
    drop(open);
    let (mut open, offered) = ana.open(&ana.paper());
    assert_eq!(offered.as_deref(), Some("Of before.\n"), "it is on this computer now");
    open.forget_recovery();
    drop(open);
    assert_eq!(ana.open(&ana.paper()).1, None);
    assert_eq!(ana.kept_works(), 0);
}

#[test]
fn a_save_of_chapters_that_stops_half_way_leaves_the_whole_on_this_computer() {
    let ana = Computer::new();
    let chapter =
        |name: &str, words: &str| format!("::: {{.chapter file=\"chapters/{name}.md\"}}\n# {name}\n\n{words}\n:::\n");
    let text = |words: &str| format!("Before.\n\n{}\n{}", chapter("tank", words), chapter("tides", words));
    let (mut open, _) = ana.open(&ana.paper());
    open.set_source(&text("One.")).expect("read");
    open.save().expect("saved");
    assert_eq!((files(&ana.paper()).len(), ana.kept_works()), (3, 0));

    open.set_source(&text("Two.")).expect("read");
    // The disk refuses the second chapter, and the program stops there.
    let wall = ana.paper().join("chapters/.tides.md.saving");
    std::fs::create_dir_all(wall.join("inside")).expect("made");
    open.save().expect_err("refused");
    let whole = open.text().expect("written");
    drop(open);
    std::fs::remove_dir_all(&wall).expect("removed");
    assert_eq!(files(&ana.paper()).len(), 3, "the copy is not in the folder");
    let (mut open, offered) = ana.open(&ana.paper());
    assert_eq!(offered.as_ref(), Some(&whole));
    // The first chapter, which that save wrote, is nobody else's: nothing is asked, also when she
    // goes on typing in it and the program stops once more.
    open.use_recovery(&whole).expect("taken");
    assert_eq!(open.look_outside(), Outside::Nothing);
    open.set_source(&text("Three.")).expect("read");
    open.keep_recovery().expect("kept");
    drop(open);
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    assert_eq!(open.look_outside(), Outside::Nothing);
    open.save().expect("saved");
    assert_eq!((files(&ana.paper()).len(), ana.kept_works()), (3, 0));
}

#[test]
fn the_work_of_a_presentation_stays_on_its_computer_too() {
    let ana = Computer::new();
    let talk = ana.home.path().join("talk");
    decker_session::create_presentation(&talk, "Title", "").expect("made");
    let open = |path: &Path| OpenPresentation::open_keeping(path, "Ana", ana.kept()).expect("it opens");
    let (mut first, _) = open(&talk);
    let before = files(&talk);
    let text = first.text().expect("written").replace("Title", "Another title");
    first.use_recovery(&text).expect("changed");
    drop(first);
    assert_eq!(files(&talk), before);
    let renamed = ana.home.path().join("renamed");
    std::fs::rename(&talk, &renamed).expect("renamed");
    let (mut again, offered) = open(&renamed);
    let offered = offered.expect("offered");
    again.use_recovery(&offered).expect("taken");
    assert_eq!(again.look_outside(), Outside::Nothing);
    drop(again);
    // Someone else changes the file before the program is started again.
    let file = renamed.join("presentation.toml");
    let theirs = std::fs::read_to_string(&file).expect("read").replace("Title", "Their title");
    std::fs::write(&file, &theirs).expect("written");
    let (mut again, offered) = open(&renamed);
    again.use_recovery(&offered.expect("offered")).expect("taken");
    assert_eq!(again.look_outside(), Outside::Conflict);
    assert!(again.save().is_err());
    assert_eq!(std::fs::read_to_string(&file).expect("read"), theirs);
    again.save_over().expect("saved");
    assert!(std::fs::read_to_string(renamed.join("presentation.toml")).expect("read").contains("Another title"));
    assert_eq!((files(&renamed).len(), ana.kept_works()), (before.len(), 0));
}

#[test]
fn what_someone_else_writes_in_the_same_instant_is_noticed() {
    let ana = Computer::new();
    let talk = ana.home.path().join("talk");
    decker_session::create_presentation(&talk, "Title", "").expect("made");
    let (mut document, _) = ana.open(&ana.paper());
    let (mut slides, _) = OpenPresentation::open_keeping(&talk, "Ana", ana.kept()).expect("it opens");
    for (file, theirs) in [
        (ana.paper().join("document.md"), "By Ben, in the step of the clock of a USB stick.\n".to_string()),
        (
            talk.join("presentation.toml"),
            std::fs::read_to_string(talk.join("presentation.toml")).expect("read").replace("Title", "Their title"),
        ),
    ] {
        let date = std::fs::metadata(&file).and_then(|data| data.modified()).expect("dated");
        std::fs::write(&file, theirs).expect("written");
        std::fs::File::options().write(true).open(&file).and_then(|file| file.set_modified(date)).expect("dated");
    }
    document.set_source("By Ana.\n").expect("read");
    assert_eq!(document.look_outside(), Outside::Conflict);
    assert!(document.save().is_err());
    assert_eq!(slides.look_outside(), Outside::Reloaded);
}

/// Has someone else write a file in the same tick of the clock as what was there before: the date and
/// the length are the same. On Windows a tick is 16 milliseconds, on a USB stick two seconds.
fn written_in_the_same_tick(file: &Path, from: &str, to: &str) {
    assert_eq!(from.len(), to.len());
    let date = std::fs::metadata(file).and_then(|there| there.modified()).expect("a date");
    let text = std::fs::read_to_string(file).expect("read");
    assert!(text.contains(from), "{text}");
    std::fs::write(file, text.replace(from, to)).expect("written");
    std::fs::File::options().write(true).open(file).and_then(|file| file.set_modified(date)).expect("dated");
}

#[test]
fn a_change_with_the_same_date_and_the_same_length_is_seen_and_not_written_over() {
    let ana = Computer::new();
    let file = ana.paper().join("document.md");
    let (mut open, _) = ana.open(&ana.paper());
    written_in_the_same_tick(&file, "Saved", "Bento");
    assert_eq!(open.look_outside(), Outside::Reloaded);
    assert!(open.source().expect("written").contains("Bento"));
    open.set_source("By Ana.\n").expect("read");
    open.save().expect("saved");
    written_in_the_same_tick(&file, "Ana", "Ben");
    // The save itself, without a look before.
    open.set_source("By Ana again.\n").expect("read");
    assert!(open.save().is_err());
    assert_eq!(open.look_outside(), Outside::Conflict);
    assert!(std::fs::read_to_string(&file).expect("read").contains("By Ben."));

    let talk = ana.home.path().join("talk");
    decker_session::create_presentation(&talk, "Title", "").expect("made");
    let file = talk.join("presentation.toml");
    let (mut open, _) = OpenPresentation::open_keeping(&talk, "Ana", ana.kept()).expect("it opens");
    written_in_the_same_tick(&file, "Title", "Ben's");
    assert_eq!(open.look_outside(), Outside::Reloaded);
    let text = open.text().expect("written").replace("Ben's", "Ana's");
    open.use_recovery(&text).expect("changed");
    open.save().expect("saved");
    written_in_the_same_tick(&file, "Ana's", "Ben's");
    open.use_recovery(&text.replace("Ana's", "Both")).expect("changed");
    assert!(open.save().is_err());
    assert_eq!(open.look_outside(), Outside::Conflict);
}

#[test]
fn nor_is_a_chapter_or_the_text_that_names_it() {
    let ana = Computer::new();
    let paper = ana.paper();
    std::fs::create_dir(paper.join("chapters")).expect("made");
    let main = "Intro one.\n\n::: {.chapter file=\"chapters/one.md\"}\n:::\n";
    std::fs::write(paper.join("document.md"), main).expect("written");
    std::fs::write(paper.join("chapters/one.md"), "# One\n\nWords one.\n").expect("written");
    let (mut document, _) = ana.open(&paper);
    // A version that was there when the file was read, then one that comes after our own save.
    for (name, ours, next) in [
        ("chapters/one.md", "Words one", "Words two"),
        ("chapters/one.md", "Words two", "Words three"),
        ("document.md", "Intro one", "Intro two"),
        ("document.md", "Intro two", "Intro three"),
    ] {
        let (file, theirs) = (paper.join(name), ours.to_uppercase());
        document.set_source(&document.text().expect("written").replace(ours, next)).expect("read");
        written_in_the_same_tick(&file, ours, &theirs);
        assert!(matches!(document.save(), Err(FolderError::Changed { .. })), "{name} is not written over");
        assert!(std::fs::read_to_string(&file).expect("read").contains(&theirs));
        assert_eq!(document.changed_outside().map(PathBuf::from), Some(file.clone()));
        document.save_over().expect("the person said so");
        assert!(std::fs::read_to_string(&file).expect("read").contains(next));
        assert!(document.changed_outside().is_none());
    }
}

#[test]
fn a_presentation_someone_else_left_unreadable_is_not_written_over() {
    let ana = Computer::new();
    let talk = ana.home.path().join("talk");
    decker_session::create_presentation(&talk, "Title", "").expect("made");
    let file = talk.join("presentation.toml");
    let (mut open, _) = OpenPresentation::open_keeping(&talk, "Ana", ana.kept()).expect("it opens");
    let theirs = std::fs::read_to_string(&file).expect("read") + "\n[[slides\n";
    std::fs::write(&file, &theirs).expect("written");
    open.look_outside();
    let text = open.text().expect("written").replace("Title", "Another title");
    open.use_recovery(&text).expect("changed");
    assert!(open.save().is_err());
    assert_eq!(std::fs::read_to_string(&file).expect("read"), theirs);
    open.save_over().expect("saved");
}

#[test]
fn files_are_not_read_again_while_a_field_holds_what_was_typed() {
    let ana = Computer::new();
    let file = ana.paper().join("document.md");
    let (mut open, _) = ana.open(&ana.paper());
    open.held_in_window(true);
    std::fs::write(&file, "By Ben.\n").expect("written");
    assert_eq!(open.look_outside(), Outside::Nothing);
    // The field sends what it held: there is unsaved work now, and the person is asked.
    open.set_source("Saved, and by Ana.\n").expect("read");
    open.held_in_window(false);
    assert_eq!(open.look_outside(), Outside::Conflict);
    assert!(open.save().is_err());
    // A field that had nothing new to send leaves nothing to ask.
    let talk = ana.home.path().join("talk");
    decker_session::create_presentation(&talk, "Title", "").expect("made");
    let (mut open, _) = OpenPresentation::open_keeping(&talk, "Ana", ana.kept()).expect("it opens");
    open.held_in_window(true);
    let file = talk.join("presentation.toml");
    let theirs = std::fs::read_to_string(&file).expect("read").replace("Title", "Their title");
    std::fs::write(&file, theirs).expect("written");
    assert_eq!(open.look_outside(), Outside::Nothing);
    open.held_in_window(false);
    assert_eq!(open.look_outside(), Outside::Reloaded);
}

#[test]
fn a_program_can_ask_whether_there_is_unsaved_work_without_touching_it() {
    let ana = Computer::new();
    let area = Area::at(&ana.home.path().join("data/open"));
    assert!(!has_unsaved_work(&ana.paper(), &area));
    ana.stopped_with(&ana.paper(), "Saved.\n\nBy Ana.\n");
    let kept = files(&ana.home.path().join("data/kept"));
    assert!(has_unsaved_work(&ana.paper(), &area) && has_unsaved_work(&ana.paper().join("document.md"), &area));
    // The work follows a folder that has another name now.
    let renamed = ana.home.path().join("renamed");
    std::fs::rename(ana.paper(), &renamed).expect("renamed");
    assert!(has_unsaved_work(&renamed, &area));
    assert_eq!(files(&ana.home.path().join("data/kept")), kept);
    let (mut open, offered) = ana.open(&renamed);
    assert!(offered.is_some());
    open.forget_recovery();
    assert!(!has_unsaved_work(&renamed, &area));
}

#[test]
fn work_taken_back_over_a_file_someone_else_changed_since_is_asked_about_before_it_is_saved() {
    let ana = Computer::new();
    let file = ana.paper().join("document.md");
    ana.stopped_with(&ana.paper(), "Saved.\n\nBy Ana.\n");
    std::fs::write(&file, "Saved.\n\nBy Ben.\n").expect("written");
    // Also when the program stops again before she answered.
    for _ in 0..2 {
        let (mut open, offered) = ana.open(&ana.paper());
        open.use_recovery(&offered.expect("offered")).expect("taken");
        assert_eq!(open.look_outside(), Outside::Conflict);
        assert_eq!(open.look_outside(), Outside::Nothing, "it is asked once");
        assert!(open.save().is_err());
    }
    assert_eq!(std::fs::read_to_string(&file).expect("read"), "Saved.\n\nBy Ben.\n");
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    open.save_over().expect("saved");
    assert_eq!(std::fs::read_to_string(&file).expect("read"), "Saved.\n\nBy Ana.\n");
    assert_eq!((open.look_outside(), ana.kept_works()), (Outside::Nothing, 0));

    // The same for a copy beside the text, where it is when the data folder cannot be written.
    let data = ana.home.path().join("data");
    let _ = std::fs::remove_dir_all(&data);
    std::fs::write(&data, "a file where the folder should be").expect("written");
    ana.stopped_with(&ana.paper(), "Saved.\n\nMore by Ana.\n");
    std::fs::write(&file, "Saved.\n\nMore by Ben.\n").expect("written");
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    assert_eq!(open.look_outside(), Outside::Conflict);
    open.reload().expect("read again");
    assert_eq!(files(&ana.paper()).len(), 1, "nothing is left beside the text");
    std::fs::remove_file(&data).expect("removed");

    // Nobody changed anything: nothing is asked.
    ana.stopped_with(&ana.paper(), "Saved.\n\nMore.\n");
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    assert_eq!(open.look_outside(), Outside::Nothing);
    open.save().expect("saved");
}

#[test]
fn of_a_document_in_several_files_the_question_is_about_the_chapter_that_changed() {
    let ana = Computer::new();
    let main = "# One\n\nFirst.\n\n::: {.chapter file=\"two.md\"}\n:::\n";
    std::fs::write(ana.paper().join("document.md"), main).expect("written");
    std::fs::write(ana.paper().join("two.md"), "# Two\n\nSecond.\n").expect("written");
    let (open, _) = ana.open(&ana.paper());
    let whole = open.text().expect("written");
    assert!(whole.contains("Second."), "{whole}");
    drop(open);
    ana.stopped_with(&ana.paper(), &whole.replace("First.", "First, by Ana.").replace("Second.", "Second, by Ana."));
    std::fs::write(ana.paper().join("two.md"), "# Two\n\nSecond, by Ben.\n").expect("written");
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    assert_eq!(open.look_outside(), Outside::Conflict);
    assert_eq!(open.chapters_changed(), ["two.md"]);
}

#[test]
fn work_that_cannot_be_kept_again_when_it_is_taken_stays_where_it_was() {
    let ana = Computer::new();
    ana.stopped_with(&ana.paper(), "Saved.\n\nBy Ana.\n");
    let mut kept = std::fs::read_dir(ana.home.path().join("data/kept")).expect("listed").flatten();
    let kept = kept.next().expect("the work").path();
    // Neither of the two places can be written, as on a full disk.
    let walls = [kept.join(".document.md.2.recovery.saving"), ana.paper().join(".document.md.recovery.saving")];
    for wall in &walls {
        std::fs::create_dir_all(wall.join("inside")).expect("made");
    }
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect_err("refused");
    drop(open);
    for wall in &walls {
        std::fs::remove_dir_all(wall).expect("removed");
    }
    assert_eq!(ana.open(&ana.paper()).1.as_deref(), Some("Saved.\n\nBy Ana.\n"));
}

#[test]
fn a_file_that_is_gone_is_no_version_of_someone_else_and_the_work_makes_it_again() {
    let ana = Computer::new();
    let main = "# One\n\nFirst.\n\n::: {.chapter file=\"two.md\"}\n:::\n";
    std::fs::write(ana.paper().join("document.md"), main).expect("written");
    std::fs::write(ana.paper().join("two.md"), "# Two\n\nSecond.\n").expect("written");
    let whole = ana.open(&ana.paper()).0.text().expect("written");
    ana.stopped_with(&ana.paper(), &whole.replace("Second.", "Second, by Ana."));
    std::fs::remove_file(ana.paper().join("two.md")).expect("removed");
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    assert_eq!(open.look_outside(), Outside::Nothing);
    // Were it to come back before the save, it would be a file nobody read.
    std::fs::write(ana.paper().join("two.md"), "# Two\n\nSecond, by Ben.\n").expect("written");
    open.save().expect_err("refused");
    std::fs::remove_file(ana.paper().join("two.md")).expect("removed");
    open.save().expect("saved");
    assert!(std::fs::read_to_string(ana.paper().join("two.md")).expect("read").contains("Second, by Ana."));
    // From then on it is a file as the others.
    let text = open.text().expect("written");
    open.set_source(&text.replace("Second,", "Third,")).expect("read");
    open.save().expect("saved");
    assert!(std::fs::read_to_string(ana.paper().join("two.md")).expect("read").contains("Third, by Ana."));
    assert_eq!(ana.kept_works(), 0);
}

#[test]
fn of_two_works_nobody_answered_for_each_knows_what_it_started_from() {
    let ana = Computer::new();
    ana.stopped_with(&ana.paper(), "First work.\n");
    std::fs::write(ana.paper().join("document.md"), "By Ben.\n").expect("written");
    ana.stopped_with(&ana.paper(), "By Ben.\n\nSecond work.\n");
    let (mut open, offered) = ana.open(&ana.paper());
    open.use_recovery(&offered.expect("offered")).expect("taken");
    assert_eq!(open.look_outside(), Outside::Nothing);
    open.reload().expect("dropped");
    drop(open);
    let (mut open, offered) = ana.open(&ana.paper());
    assert_eq!(offered.as_deref(), Some("First work.\n"));
    open.use_recovery("First work.\n").expect("taken");
    assert_eq!(open.look_outside(), Outside::Conflict);
}

#[test]
fn work_that_was_dropped_is_not_offered_again() {
    let ana = Computer::new();
    for taken in [false, true] {
        ana.stopped_with(&ana.paper(), "Unsaved.\n");
        let (mut open, offered) = ana.open(&ana.paper());
        if taken {
            open.use_recovery(&offered.expect("offered")).expect("taken");
        } else {
            open.forget_recovery();
            open.set_source("Typed again.\n").expect("read");
        }
        open.keep_recovery().expect("kept");
        open.reload().expect("read again");
        drop(open);
        assert_eq!((ana.open(&ana.paper()).1, ana.kept_works()), (None, 0));
    }
}

#[test]
fn a_drawing_with_unsaved_work_is_told_of_in_its_document() {
    let ana = Computer::new();
    let drawing = decker_session::create_drawing(&decker_session::Folder::at(&ana.paper())).expect("made");
    std::fs::write(ana.paper().join("document.md"), format!("One.\n\n![A pump.]({drawing})\n")).expect("written");
    let edit = || OpenPresentation::open_keeping(&ana.paper().join(&drawing), "Ana", ana.kept()).expect("it opens");
    let told = |open: &OpenDocument| open.chapter_problems().len();
    assert_eq!(told(&ana.open(&ana.paper()).0), 0);
    let (mut first, _) = edit();
    let text =
        first.text().expect("written") + "\n[[slides.elements]]\ntype = \"shape\"\nrect = [1.0, 1.0, 9.0, 9.0]\n";
    first.use_recovery(&text).expect("changed");
    drop(first);
    let (mut open, offered) = ana.open(&ana.paper());
    assert_eq!((offered, told(&open)), (None, 1));
    // Taken back and saved: nothing is said any more.
    let (mut again, offered) = edit();
    again.use_recovery(&offered.expect("offered")).expect("taken");
    again.save().expect("saved");
    open.reload().expect("read again");
    assert_eq!(told(&open), 0);
}
