//! A file that is open: round trip, lock, someone else's change, a crash, and the cleaning.

use std::path::{Path, PathBuf};

use decker_container::{Area, ContainerError, Finished, Home, Kind, Working};

/// A place for files and an area for working folders, both in a temporary folder.
fn place() -> (tempfile::TempDir, Area) {
    let home = tempfile::tempdir().expect("a folder");
    let area = Area::at(&home.path().join("open"));
    (home, area)
}

/// Makes a document file with a text and a picture, under a name with spaces and accents.
fn made(home: &Path, area: &Area, text: &str) -> PathBuf {
    let file = home.join("Thèse de maîtrise.dkw");
    Working::create(area, &file, Kind::Document, |folder| -> Result<(), ContainerError> {
        let wrote = |what: std::io::Result<()>| what.map_err(|source| ContainerError::io(folder, source));
        wrote(std::fs::write(folder.join("document.md"), text))?;
        wrote(std::fs::create_dir(folder.join("figures")))?;
        wrote(std::fs::write(folder.join("figures/réservoir.png"), [1, 2, 3, 4]))
    })
    .expect("made");
    file
}

/// Writes the text of the document of an open file.
fn write(open: &Working, text: &str) {
    std::fs::write(open.folder().join("document.md"), text).expect("written");
}

/// Reads the text of the document of an open file.
fn read(open: &Working) -> String {
    std::fs::read_to_string(open.folder().join("document.md")).expect("read")
}

#[test]
fn a_file_is_opened_changed_saved_and_leaves_no_working_folder() {
    let (home, area) = place();
    let file = made(home.path(), &area, "First.\n");
    assert!(Home::of(&file).is_file());
    assert_eq!(
        std::fs::read_dir(area.root()).map(|entries| entries.count()).unwrap_or(0),
        0,
        "nothing is left by making"
    );

    let mut open = Working::open(&area, &file).expect("opened");
    assert_eq!(open.kind(), Kind::Document);
    assert_eq!(read(&open), "First.\n");
    assert_eq!(open.folder().file_name().expect("name"), "Thèse de maîtrise", "the folder carries the name");
    assert!(!open.is_unsaved());
    write(&open, "Second.\n");
    assert!(open.is_unsaved());
    open.save().expect("saved");
    assert!(!open.is_unsaved());
    assert_eq!(open.finish(), Finished::Removed);
    assert_eq!(std::fs::read_dir(area.root()).expect("area").count(), 0, "the working folder is gone");

    let again = Working::open(&area, &file).expect("opened again");
    assert_eq!(read(&again), "Second.\n");
    assert_eq!(std::fs::read(again.folder().join("figures/réservoir.png")).expect("picture"), [1, 2, 3, 4]);
}

#[test]
fn the_same_file_cannot_be_opened_twice_but_can_be_looked_at() {
    let (home, area) = place();
    let file = made(home.path(), &area, "Words.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    let busy = Working::open(&area, &file).expect_err("already open");
    assert!(matches!(busy, ContainerError::Busy { .. }), "{busy}");
    assert!(busy.to_string().contains("already open"), "{busy}");

    // To look at it (typeset, present) is allowed, with a private copy that leaves no trace.
    let mut view = Working::view(&area, &file).expect("viewed");
    assert_eq!(read(&view), "Words.\n");
    assert!(matches!(view.save(), Err(ContainerError::ReadOnly { .. })));
    let viewed = view.folder().to_path_buf();
    drop(view);
    assert!(!viewed.exists());

    open.finish();
    Working::open(&area, &file).expect("free again").finish();
}

#[test]
fn a_file_changed_by_someone_else_is_not_overwritten_unless_the_person_says_so() {
    let (home, area) = place();
    let file = made(home.path(), &area, "Mine.\n");
    let mut open = Working::open(&area, &file).expect("opened");

    // A co-author's copy arrives through the synchronized folder.
    let theirs = home.path().join("theirs.dkw");
    Working::create(&area, &theirs, Kind::Document, |folder| -> Result<(), ContainerError> {
        std::fs::write(folder.join("document.md"), "Theirs, and longer.\n")
            .map_err(|source| ContainerError::io(folder, source))
    })
    .expect("made");
    std::fs::rename(&theirs, &file).expect("arrived");

    write(&open, "Mine, edited.\n");
    let refused = open.save().expect_err("the file changed");
    assert!(matches!(refused, ContainerError::Changed { .. }), "{refused}");
    assert!(refused.to_string().contains("changed on disk"));
    assert_eq!(read(&open), "Mine, edited.\n", "the working folder is untouched");
    assert!(open.is_unsaved());

    open.save_over().expect("the person said so");
    open.save().expect("and now the file is ours again");
    open.finish();
    assert_eq!(read(&Working::open(&area, &file).expect("opened")), "Mine, edited.\n");
}

#[test]
fn a_version_of_the_same_date_and_the_same_size_is_not_overwritten() {
    let (home, area) = place();
    let file = made(home.path(), &area, "Mine.\n");
    let mut open = Working::open(&area, &file).expect("opened");
    // Once over what was read, once over what was written here.
    for text in ["His.\n\n", "Hers.\n"] {
        let theirs = made(&home.path().join(text.trim()), &area, text);
        let (ours, other) = (std::fs::metadata(&file).expect("there"), std::fs::metadata(&theirs).expect("there"));
        assert_eq!(ours.len(), other.len(), "the test is about files of one size");
        let date = ours.modified().expect("dated");
        std::fs::File::options().write(true).open(&theirs).and_then(|it| it.set_modified(date)).expect("dated");
        std::fs::rename(&theirs, &file).expect("arrived");

        assert!(open.is_changed_outside(), "a look sees it too, while the date is new");
        write(&open, "Us...\n");
        let refused = open.save().expect_err("the file changed");
        assert!(matches!(refused, ContainerError::Changed { .. }), "{refused}");
        open.save_over().expect("the person said so");
        open.save().expect("and now the file is ours again");
    }
    open.finish();
}

#[test]
fn after_a_crash_the_work_that_was_not_saved_is_found_again() {
    let (home, area) = place();
    let file = made(home.path(), &area, "Saved.\n");
    let open = Working::open(&area, &file).expect("opened");
    // The session keeps a recovery copy beside the text, and a crash ends the program
    // without `finish`: the value is dropped, the lock is released by the system.
    std::fs::write(open.folder().join(".document.md.recovery"), "Saved. And more.\n").expect("recovery");
    let folder = open.folder().to_path_buf();
    drop(open);
    assert!(folder.exists());

    // Another run sweeps the area: a working folder with unsaved work is never touched.
    assert_eq!(area.sweep(), 0);
    let mut found = Working::open(&area, &file).expect("opened");
    assert_eq!(found.folder(), folder);
    assert_eq!(
        std::fs::read_to_string(found.folder().join(".document.md.recovery")).expect("kept"),
        "Saved. And more.\n"
    );
    assert!(found.is_unsaved());
    assert_eq!(found.finish(), Finished::Kept, "closed without saving: the work stays");
    assert!(folder.exists());
}

#[test]
fn work_saved_in_the_folder_but_not_packed_is_kept_and_a_clean_folder_is_not() {
    let (home, area) = place();
    let file = made(home.path(), &area, "Saved.\n");
    let open = Working::open(&area, &file).expect("opened");
    write(&open, "Written by the session, not packed yet.\n");
    drop(open);
    assert_eq!(area.sweep(), 0, "unsaved work is never swept");
    let open = Working::open(&area, &file).expect("opened");
    assert_eq!(read(&open), "Written by the session, not packed yet.\n");
    drop(open);

    // A working folder that holds only what the file holds is a leftover: swept.
    let (home, area) = place();
    let file = made(home.path(), &area, "Same.\n");
    drop(Working::open(&area, &file).expect("opened"));
    assert_eq!(area.sweep(), 1);
    assert_eq!(std::fs::read_dir(area.root()).expect("area").count(), 0);

    // The file changed meanwhile: a clean leftover is not reused, the new file is read.
    let first = Working::open(&area, &file).expect("opened");
    drop(first);
    std::fs::remove_file(&file).expect("removed");
    made(home.path(), &area, "Newer.\n");
    assert_eq!(read(&Working::open(&area, &file).expect("opened")), "Newer.\n");
}

#[test]
fn a_swept_area_leaves_what_is_open_alone() {
    let (home, area) = place();
    let file = made(home.path(), &area, "Words.\n");
    let open = Working::open(&area, &file).expect("opened");
    let view = Working::view(&area, &file).expect("viewed");
    assert_eq!(area.sweep(), 0, "locked folders are in use");
    assert_eq!(read(&open), "Words.\n");
    drop(view);
}

#[test]
fn a_new_file_never_replaces_another() {
    let (home, area) = place();
    let file = made(home.path(), &area, "Words.\n");
    let again = Working::create(&area, &file, Kind::Document, |_| Ok::<(), ContainerError>(()));
    assert!(matches!(again, Err(ContainerError::Taken { .. })));
    assert_eq!(read(&Working::open(&area, &file).expect("opened")), "Words.\n");
}
