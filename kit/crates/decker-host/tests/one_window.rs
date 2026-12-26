//! A document or a presentation that is a folder has one window on a computer, as a file has.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::place::{call, close, open, Place};

/// What each test opens: a document, a chapter of it alone, a presentation and a Typst project.
/// The paths have the separators of the system throughout, as the sentences that name them do.
fn folders(place: &Place) -> [PathBuf; 4] {
    let (host, _) = place.host();
    let talk = place.path("Exposé");
    let made =
        call(&host, json!({"type": "CreatePresentation", "value": {"path": talk, "title": "Waves", "theme": "Plain"}}));
    assert_eq!(made, json!({"type": "Done"}));
    let write = |file: PathBuf, text: &str| {
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(&file, text).expect("written");
        file
    };
    let thesis = place.path("Thèse");
    write(thesis.join("document.md"), "::: {.chapter file=\"chapters/tank.md\"}\n:::\n");
    let tank =
        write(thesis.join("chapters").join("tank.md"), "+++\nmain = \"../document.md\"\n+++\n\n# Tank\n\nDeep.\n");
    let project = write(place.path("projet").join("main.typ"), "Deep water.\n");
    [thesis, tank, talk, project]
}

/// Why a path is not opened.
fn refused(host: &decker_host::Host, path: &Path) -> String {
    let reply = call(host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(reply["type"], "Failed", "{}: {reply}", path.display());
    reply["value"].as_str().expect("a sentence").to_string()
}

/// Saves a session under another name, and goes on with it.
fn go_on(host: &decker_host::Host, session: u64, path: &Path) -> Value {
    call(host, json!({"type": "SaveAs", "value": {"session": session, "path": path, "go_on": true}}))
}

#[test]
fn a_folder_that_is_open_is_refused_to_other_windows_and_programs_until_it_is_closed() {
    let place = Place::new();
    let paths = folders(&place);
    let ((host, _), (other, _)) = (place.host(), place.host());
    // The chapter beside the whole document: each has its window.
    let sessions: Vec<u64> = paths.iter().map(|path| open(&host, path)).collect();
    for path in &paths {
        for from in [&host, &other] {
            let why = refused(from, path);
            assert!(why.starts_with(&path.display().to_string()) && why.contains("already open"), "{why}");
        }
    }
    // By its text, it is the same document.
    assert!(refused(&other, &paths[0].join("document.md")).contains("already open"));
    // decker Talk looks at what is being written, and stops nobody.
    let talk = place.host().0.for_viewing();
    open(&talk, &paths[2]);
    for (path, session) in paths.iter().zip(sessions) {
        close(&host, session);
        let there = open(&other, path);
        assert!(refused(&host, path).contains("already open"));
        close(&other, there);
    }
}

#[test]
fn an_app_that_ends_lets_everything_go_and_keeps_what_was_not_saved() {
    let place = Place::new();
    let [thesis, _, talk, _] = folders(&place);
    let ((host, _), (other, _)) = (place.host(), place.host());
    let session = open(&host, &thesis);
    open(&host, &talk);
    let text = json!({"type": "SetSource", "value": {"session": session, "text": "Typed a moment ago.\n"}});
    assert_ne!(call(&host, text)["type"], "Failed");
    host.close_everything();
    let opened = call(&other, json!({"type": "Open", "value": {"path": thesis, "author": "Ana"}}));
    assert_eq!(opened["value"]["recovery"], true, "{opened}");
    close(&other, open(&other, &talk));
}

#[test]
fn save_as_lets_the_original_go_and_holds_the_copy() {
    let place = Place::new();
    let [thesis, _, talk, _] = folders(&place);
    let ((host, _), (other, _)) = (place.host(), place.host());
    for (from, ending) in [(thesis, "dkw"), (talk, "dks")] {
        let session = open(&host, &from);
        let copy = from.with_file_name(format!("copie {ending}"));
        assert_eq!(go_on(&host, session, &copy)["type"], "Path");
        assert!(refused(&other, &copy).contains("already open"));
        let original = open(&other, &from);
        // To a file and back to a folder.
        let file = copy.with_extension(ending);
        assert_eq!(go_on(&host, session, &file)["type"], "Path");
        let first = open(&other, &copy);
        let last = from.with_file_name(format!("encore {ending}"));
        assert_eq!(go_on(&host, session, &last)["type"], "Path");
        assert!(refused(&other, &last).contains("already open"));
        // A copy that cannot be made leaves the window with what it had.
        assert_eq!(go_on(&host, session, &from)["type"], "Failed");
        assert!(refused(&other, &last).contains("already open"));
        for (host, session) in [(&other, original), (&other, first), (&host, session)] {
            close(host, session);
        }
        close(&other, open(&other, &last));
    }
}

#[test]
fn a_folder_that_could_not_be_read_is_not_kept_from_who_corrects_it() {
    let place = Place::new();
    let [thesis, _, talk, _] = folders(&place);
    let ((host, _), (other, _)) = (place.host(), place.host());
    for file in [thesis.join("document.md"), talk.join("presentation.toml")] {
        let good = std::fs::read(&file).expect("read");
        std::fs::write(&file, [0xff, 0xfe, 0x00]).expect("damaged");
        let folder = file.parent().expect("a folder");
        assert!(!refused(&host, folder).contains("already open"));
        std::fs::write(&file, good).expect("corrected");
        close(&other, open(&other, folder));
    }
}
