//! What may be removed and what must stay: the working folders a crash left, half-made copies,
//! files with awkward names, a place that cannot be written. Written from what changes to the
//! code no test noticed (mutation testing, December 2026).

use std::path::{Path, PathBuf};

use decker_container::{pack, Area, ContainerError, Finished, Kind, Working};

/// A place for files and an area for working folders, both in a temporary folder.
fn place() -> (tempfile::TempDir, Area) {
    let home = tempfile::tempdir().expect("a folder");
    let area = Area::at(&home.path().join("open"));
    (home, area)
}

/// Makes a document file of one line under a name.
fn made(home: &Path, area: &Area, name: &str) -> PathBuf {
    let file = home.join(name);
    Working::create(area, &file, Kind::Document, |folder| {
        std::fs::write(folder.join("document.md"), "First.\n")
            .map_err(|source| ContainerError::Io { path: folder.display().to_string(), source })
    })
    .expect("made");
    file
}

/// Writes the text of the document of an open file.
fn write(open: &Working, text: &str) {
    std::fs::write(open.folder().join("document.md"), text).expect("written");
}

/// The number of folders in the area.
fn left(area: &Area) -> usize {
    std::fs::read_dir(area.root()).map(|entries| entries.count()).unwrap_or(0)
}

#[test]
fn after_a_crash_only_the_folder_whose_work_is_all_in_its_file_is_removed() {
    let (home, area) = place();
    // One was saved before the crash (a drop is a crash: nobody closed it), one was only read,
    // the last holds work.
    let mut saved = Working::open(&area, &made(home.path(), &area, "saved.dkw")).expect("opened");
    write(&saved, "Second.\n");
    saved.save().expect("saved");
    drop(saved);
    drop(Working::open(&area, &made(home.path(), &area, "read.dkw")).expect("opened"));
    let kept = Working::open(&area, &made(home.path(), &area, "kept.dkw")).expect("opened");
    write(&kept, "Not saved.\n");
    let folder = kept.folder().to_path_buf();
    drop(kept);
    assert_eq!(area.sweep(), 2);
    assert_eq!(std::fs::read_to_string(folder.join("document.md")).expect("still there"), "Not saved.\n");
}

#[test]
fn a_folder_with_work_whose_lock_file_was_lost_is_not_removed() {
    let (home, area) = place();
    let open = Working::open(&area, &made(home.path(), &area, "paper.dkw")).expect("opened");
    write(&open, "Not saved.\n");
    let folder = open.folder().to_path_buf();
    drop(open);
    // A cleaning program took the empty file.
    std::fs::remove_file(folder.parent().expect("root").join("lock")).expect("removed");
    assert_eq!(area.sweep(), 0);
    assert!(folder.join("document.md").exists(), "the work is still there");
}

#[test]
fn what_was_never_finished_being_made_is_swept() {
    let (_home, area) = place();
    for name in ["0123-half", "view-1", "scratch-2"] {
        std::fs::create_dir_all(area.root().join(name).join("tree")).expect("made");
    }
    std::fs::write(area.root().join("view-1/lock"), "").expect("a lock nobody holds");
    assert_eq!(area.sweep(), 3);
    assert_eq!(left(&area), 0);
}

#[test]
fn a_file_named_as_the_files_of_the_working_folder_is_opened_and_saved() {
    let (home, area) = place();
    for name in ["lock.dkw", "work.json.dkw"] {
        let file = made(home.path(), &area, name);
        let mut open = Working::open(&area, &file).unwrap_or_else(|error| panic!("{name}: {error}"));
        write(&open, "Second.\n");
        open.save().unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(open.finish(), Finished::Removed, "{name}");
        let again = Working::open(&area, &file).expect("opened again");
        assert_eq!(std::fs::read_to_string(again.folder().join("document.md")).expect("read"), "Second.\n");
    }
}

#[test]
fn the_diagnostics_say_how_the_file_stands() {
    let (home, area) = place();
    let file = made(home.path(), &area, "paper.dkw");
    let open = Working::open(&area, &file).expect("opened");
    let size = std::fs::metadata(&file).expect("file").len();
    assert_eq!(
        open.state(),
        format!("{size} bytes, as it was read or written here; locked by this program; unsaved work: no")
    );
    write(&open, "Not saved.\n");
    std::fs::write(&file, "someone else's").expect("written");
    assert_eq!(open.state(), "14 bytes, changed by someone else; locked by this program; unsaved work: yes");
    std::fs::remove_file(&file).expect("removed");
    assert!(open.state().starts_with("the file is gone; "), "{}", open.state());
}

#[test]
fn a_file_that_cannot_be_put_in_place_is_refused_soon_and_leaves_nothing() {
    let (home, _area) = place();
    let folder = home.path().join("paper");
    std::fs::create_dir(&folder).expect("folder");
    std::fs::write(folder.join("document.md"), "First.\n").expect("text");
    // Where the file should go there is a folder that holds something: no try can succeed.
    let target = home.path().join("paper.dkw");
    std::fs::create_dir_all(target.join("inside")).expect("folder");
    let started = std::time::Instant::now();
    pack(&folder, &target, Kind::Document).expect_err("a folder is in the way");
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    assert!(target.join("inside").is_dir(), "what was there stays");
    let names: Vec<_> =
        std::fs::read_dir(home.path()).expect("home").flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(names.len(), 2, "no half-written file is left: {names:?}");
}
