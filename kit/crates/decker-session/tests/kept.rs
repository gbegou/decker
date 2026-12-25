//! Unsaved work stays on the computer it was typed on: the recovery copies of a document or a
//! presentation that is a folder are in the data folder of decker, and not in the folder, which may
//! be copied to other computers (`docs/dev/architecture/files.md`, "What is promised").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use decker_container::{Area, KeptWork};
use decker_session::{OpenDocument, OpenPresentation};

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
    assert_eq!(ana.open(&ana.paper()).1, Some(whole));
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
    again.use_recovery(&offered.expect("offered")).expect("taken");
    again.save().expect("saved");
    assert!(std::fs::read_to_string(renamed.join("presentation.toml")).expect("read").contains("Another title"));
    assert_eq!((files(&renamed).len(), ana.kept_works()), (before.len(), 0));
}
