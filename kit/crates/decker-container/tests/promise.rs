//! What is promised to a person about their file when something happens to it outside decker: it
//! is renamed after a crash or while it is open, a synchronizer brings another version, a copy
//! is made elsewhere. The promise is written in `docs/dev/architecture/files.md`.

use std::path::{Path, PathBuf};

use decker_container::{Area, ContainerError, Finished, Kind, Saved, Working};

/// A place for files and an area for working folders, both in a temporary folder.
fn place() -> (tempfile::TempDir, Area) {
    let home = tempfile::tempdir().expect("a folder");
    let area = Area::at(&home.path().join("open"));
    (home, area)
}

/// Makes a document file with a text.
fn made(home: &Path, area: &Area, name: &str, text: &str) -> PathBuf {
    let file = home.join(name);
    Working::create(area, &file, Kind::Document, |folder| {
        std::fs::write(folder.join("document.md"), text).map_err(|source| ContainerError::io(folder, source))
    })
    .expect("made");
    file
}

/// Writes a file of the working folder of an open file.
fn write(open: &Working, name: &str, text: &str) {
    std::fs::write(open.folder().join(name), text).expect("written");
}

/// Reads a file of the working folder of an open file.
fn read(open: &Working, name: &str) -> String {
    std::fs::read_to_string(open.folder().join(name)).expect("read")
}

/// How many working folders there are.
fn folders(area: &Area) -> usize {
    std::fs::read_dir(area.root()).map(Iterator::count).unwrap_or(0)
}

/// Opens a file, leaves unsaved work in its recovery copy, and crashes.
fn crash_with(area: &Area, file: &Path, work: &str) {
    let open = Working::open(area, file).expect("opened");
    write(&open, ".document.md.recovery", work);
    drop(open);
}

#[test]
fn unsaved_work_of_a_chapter_alone_is_found_and_goes_on_when_the_file_is_read_again() {
    let (home, area) = place();
    let file = home.path().join("thesis.dkw");
    Working::create(&area, &file, Kind::Document, |folder| {
        let made = std::fs::create_dir(folder.join("chapters"));
        let made = made.and_then(|()| std::fs::write(folder.join("document.md"), "Main.\n"));
        let made = made.and_then(|()| std::fs::write(folder.join("chapters/tank.md"), "Saved.\n"));
        made.map_err(|source| ContainerError::io(folder, source))
    })
    .expect("made");
    let open = Working::open(&area, &file).expect("opened");
    write(&open, "chapters/.tank.md.recovery", "Not saved.\n");
    drop(open);

    let mut open = Working::open(&area, &file).expect("opened");
    assert!(open.has_earlier_work());
    assert!(!open.has_changed_files(), "no file of the document is another");
    open.reread().expect("read");
    assert_eq!(read(&open, "chapters/.tank.md.recovery"), "Not saved.\n");
    assert_eq!(open.finish(), Finished::Kept);
}

#[test]
fn the_pages_of_the_last_build_go_with_the_file_and_are_no_work() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    std::fs::create_dir(open.folder().join("chapters")).expect("made");
    write(&open, "chapters/tank.md", "Deep.\n");
    write(&open, "chapters/.places", "pages = 3\n");
    assert_eq!(open.save().expect("saved"), Saved::Written);
    write(&open, "chapters/.places", "pages = 4\n");
    assert!(!open.is_unsaved());
    assert_eq!(open.finish(), Finished::Removed);
    let open = Working::open(&area, &file).expect("opened");
    assert_eq!(read(&open, "chapters/.places"), "pages = 3\n");
}

#[test]
fn a_file_renamed_or_moved_after_a_crash_finds_its_unsaved_work() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    crash_with(&area, &file, "Not saved.\n");
    let elsewhere = home.path().join("submitted");
    std::fs::create_dir(&elsewhere).expect("made");
    let renamed = elsewhere.join("paper v2.dkw");
    std::fs::rename(&file, &renamed).expect("renamed");

    let mut open = Working::open(&area, &renamed).expect("opened");
    assert!(open.has_earlier_work());
    assert_eq!(read(&open, ".document.md.recovery"), "Not saved.\n");
    assert_eq!(open.folder().file_name().expect("a name"), "paper v2", "the folder has the new name");
    assert_eq!(folders(&area), 1, "the work is in one place");
    // Taken and saved, it is in the file, and nobody else is said to have changed it.
    std::fs::remove_file(open.folder().join(".document.md.recovery")).expect("removed");
    write(&open, "document.md", "Not saved.\n");
    assert_eq!(open.save().expect("saved"), Saved::Written);
    assert_eq!(open.finish(), Finished::Removed);
    assert!(!file.exists(), "the old name does not come back");
}

#[test]
fn another_file_in_the_old_place_does_not_keep_the_work_from_the_one_that_was_renamed() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    crash_with(&area, &file, "Not saved.\n");
    let renamed = home.path().join("old paper.dkw");
    std::fs::rename(&file, &renamed).expect("renamed");
    made(home.path(), &area, "paper.dkw", "A new paper altogether.\n");
    let open = Working::open(&area, &renamed).expect("opened");
    assert!(open.has_earlier_work());
    assert_eq!(read(&open, ".document.md.recovery"), "Not saved.\n");
}

#[test]
fn a_copy_of_a_file_does_not_take_the_unsaved_work_of_the_file() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    crash_with(&area, &file, "Not saved.\n");
    let copy = home.path().join("copy.dkw");
    std::fs::copy(&file, &copy).expect("copied");
    assert!(!Working::open(&area, &copy).expect("opened").has_earlier_work(), "the file is still there");
    assert!(Working::open(&area, &file).expect("opened").has_earlier_work());
    // Nor does the work of a file that is open go anywhere.
    let open = Working::open(&area, &file).expect("opened");
    std::fs::remove_file(&file).expect("removed");
    assert!(!Working::open(&area, &copy).expect("opened").has_earlier_work(), "it is open");
    drop(open);
}

#[test]
fn a_copy_does_not_take_the_unsaved_work_of_a_file_that_was_changed_since() {
    for (name, kind, text) in
        [("paper.dkw", Kind::Document, "document.md"), ("talk.dks", Kind::Presentation, "presentation.toml")]
    {
        let (home, area) = place();
        let file = home.path().join(name);
        let fill = |words: &'static str| {
            move |folder: &Path| {
                std::fs::write(folder.join(text), words).map_err(|error| ContainerError::io(folder, error))
            }
        };
        Working::create(&area, &file, kind, fill("Saved.\n")).expect("made");
        let copy = home.path().join("copy").with_extension(file.extension().expect("an ending"));
        std::fs::copy(&file, &copy).expect("copied");
        // Work that is in the folder and not in the file, then a co-author's version of the file.
        let open = Working::open(&area, &file).expect("opened");
        write(&open, text, "Not saved.\n");
        drop(open);
        let theirs = home.path().join("theirs").with_extension(file.extension().expect("an ending"));
        Working::create(&area, &theirs, kind, fill("Written by someone else.\n")).expect("made");
        std::fs::rename(&theirs, &file).expect("brought");

        let open = Working::open(&area, &copy).expect("opened");
        assert!(!open.has_earlier_work(), "the work is that of {name}, not of its copy");
        assert_eq!(read(&open, text), "Saved.\n");
        drop(open);
        let mut open = Working::open(&area, &file).expect("opened");
        assert!(open.has_earlier_work(), "{name} still has its work");
        assert_eq!(read(&open, text), "Not saved.\n");
        assert!(open.is_changed_outside(), "and the version of someone else is not forgotten");
    }
}

#[test]
fn a_crash_at_any_step_of_taking_the_work_over_does_not_lose_it() {
    // The steps, in their order, are: the new folder goes, its note is written, the old folder
    // takes its place, what is left of the old one goes. The states between them are made by hand.
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    crash_with(&area, &file, "Not saved.\n");
    let renamed = home.path().join("renamed.dkw");
    std::fs::rename(&file, &renamed).expect("renamed");
    let folder = |open: &Working| open.folder().to_path_buf();
    let mut last = Working::open(&area, &renamed).expect("opened");
    let tree = folder(&last);
    // After the third step: the folder is there, and an empty one where it was.
    drop(last);
    std::fs::create_dir_all(area.root().join("0123456789abcdef")).expect("made");
    last = Working::open(&area, &renamed).expect("opened");
    assert_eq!(read(&last, ".document.md.recovery"), "Not saved.\n");
    drop(last);
    // After the second: the note without the folder, which is still in its old place.
    let old = area.root().join("fedcba9876543210");
    std::fs::create_dir_all(&old).expect("made");
    let root = tree.parent().expect("a place");
    std::fs::rename(&tree, old.join("renamed")).expect("moved");
    let note = std::fs::read_to_string(root.join("work.json")).expect("a note").replace("renamed.dkw", "gone.dkw");
    std::fs::write(old.join("work.json"), note).expect("written");
    last = Working::open(&area, &renamed).expect("opened");
    assert!(last.has_earlier_work());
    assert_eq!(read(&last, ".document.md.recovery"), "Not saved.\n");
}

#[test]
fn a_file_written_just_before_a_crash_holds_the_work_and_nothing_is_asked() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "First.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    let note = open.folder().parent().expect("a place").join("work.json");
    let before = std::fs::read(&note).expect("a note");
    write(&open, "document.md", "Second, and longer.\n");
    open.save().expect("saved");
    drop(open);
    // The program stopped after the file, before the note.
    std::fs::write(&note, before).expect("put back");
    let mut again = Working::open(&area, &file).expect("opened");
    assert!(!again.has_earlier_work());
    assert_eq!(read(&again, "document.md"), "Second, and longer.\n");
    again.save().expect("and nobody else changed it");
}

#[test]
fn the_version_of_someone_else_is_read_in_the_place_of_the_one_here() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "First.\n");
    let theirs = made(home.path(), &area, "theirs.dkw", "Theirs, which is longer.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    assert!(!open.is_changed_outside());
    write(&open, ".document.md.2.recovery", "Of an earlier run.\n");
    write(&open, "figure.svg", "<svg/>");
    // Half of it came: nothing changes here.
    let whole = std::fs::read(&theirs).expect("read");
    std::fs::write(&file, &whole[..whole.len() / 2]).expect("written");
    assert!(open.is_changed_outside());
    open.reread().expect_err("it is not whole");
    assert_eq!(read(&open, "document.md"), "First.\n");
    assert!(open.is_changed_outside(), "it is looked at again");
    std::fs::write(&file, whole).expect("written");
    open.reread().expect("read");
    assert_eq!(read(&open, "document.md"), "Theirs, which is longer.\n");
    assert!(!open.folder().join("figure.svg").exists());
    assert_eq!(read(&open, ".document.md.2.recovery"), "Of an earlier run.\n", "nobody answered for it");
    assert!(!open.is_changed_outside());
    std::fs::remove_file(open.folder().join(".document.md.2.recovery")).expect("removed");
    assert!(!open.is_unsaved());
    // The program stopped while one folder took the place of the other.
    let (tree, root) = (open.folder().to_path_buf(), open.folder().parent().expect("a place").to_path_buf());
    write(&open, "document.md", "Mine again.\n");
    drop(open);
    std::fs::rename(&tree, root.join(".old")).expect("moved");
    assert_eq!(read(&Working::open(&area, &file).expect("opened"), "document.md"), "Mine again.\n");
}

#[test]
fn work_that_has_a_copy_elsewhere_does_not_come_back_and_what_follows_the_copy_does() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    write(&open, "figure.svg", "<svg/>");
    let copied = open.contents();
    open.kept_elsewhere(copied);
    assert!(open.is_unsaved(), "this file does not have it");
    assert_eq!(open.finish(), Finished::Removed);
    let mut open = Working::open(&area, &file).expect("opened");
    assert!(!open.folder().join("figure.svg").exists());
    let copied = open.contents();
    open.kept_elsewhere(copied);
    write(&open, "figure.svg", "<svg/>");
    assert_eq!(open.finish(), Finished::Kept);
}

#[test]
fn a_file_that_went_away_is_made_again_and_the_save_says_so() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "First.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    write(&open, "document.md", "Second.\n");
    std::fs::rename(&file, home.path().join("renamed.dkw")).expect("renamed");
    assert_eq!(open.save().expect("saved"), Saved::MadeAgain);
    assert_eq!(open.save().expect("saved"), Saved::Written);
    assert!(file.exists());
}

#[cfg(unix)]
#[test]
fn a_save_keeps_who_may_read_the_file_and_does_not_go_round_a_read_only_one() {
    use std::os::unix::fs::PermissionsExt;
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "First.\n");
    let rights = |mode| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(mode)).expect("set");
    let mode = || std::fs::metadata(&file).expect("there").permissions().mode() & 0o777;
    let mut open = Working::open(&area, &file).expect("opened");
    for wanted in [0o600, 0o664] {
        rights(wanted);
        write(&open, "document.md", &format!("With {wanted:o}.\n"));
        open.save().expect("saved");
        assert_eq!(mode(), wanted);
    }
    rights(0o444);
    let before = std::fs::read(&file).expect("read");
    write(&open, "document.md", "Refused.\n");
    let refused = open.save().expect_err("it is read-only").to_string();
    assert!(refused.contains("read-only"), "{refused}");
    assert_eq!((std::fs::read(&file).expect("read"), mode()), (before, 0o444));
    assert!(open.is_unsaved());
}

#[test]
fn another_document_does_not_take_the_unsaved_work_of_one_that_is_gone() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    let other = made(home.path(), &area, "other.dkw", "Something else.\n");
    let copy = home.path().join("copy.dkw");
    std::fs::copy(&file, &copy).expect("copied");
    crash_with(&area, &file, "Not saved.\n");
    std::fs::remove_file(&file).expect("removed");
    assert!(!Working::open(&area, &other).expect("opened").has_earlier_work());
    // It is still there for the one that holds what the file held.
    assert!(Working::open(&area, &copy).expect("opened").has_earlier_work());
}

#[test]
fn what_was_typed_after_a_save_that_was_not_noted_is_still_offered() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "First.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    let note = open.folder().parent().expect("a place").join("work.json");
    let before = std::fs::read(&note).expect("a note");
    write(&open, "document.md", "Second, and longer.\n");
    open.save().expect("saved");
    write(&open, ".document.md.recovery", "Third.\n");
    drop(open);
    // The disk kept the file and the copy, and not the note.
    std::fs::write(&note, before).expect("put back");
    let again = Working::open(&area, &file).expect("opened");
    assert!(again.has_earlier_work());
    assert_eq!(read(&again, ".document.md.recovery"), "Third.\n");
}

#[test]
fn the_unsaved_work_of_a_chapter_whose_file_was_never_written_is_found() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw", "Saved.\n");
    let open = Working::open(&area, &file).expect("opened");
    write(&open, ".new.md.recovery", "Not saved.\n");
    drop(open);
    let again = Working::open(&area, &file).expect("opened");
    assert!(again.has_earlier_work());
    assert_eq!(read(&again, ".new.md.recovery"), "Not saved.\n");
}
