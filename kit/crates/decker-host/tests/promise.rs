//! What is promised to a person about their file (`docs/dev/architecture/files.md`), through the
//! host: for a document and for a presentation, kept as one file and as a folder.

use std::path::{Path, PathBuf};

use decker_host::Host;
use serde_json::json;

mod place;

use place::{call, close, next, open, source, write, Place};

/// A document and a presentation, as a file and as a folder: the name, and the call that makes it.
const KINDS: [(&str, &str); 4] =
    [("notes.dkw", "Create"), ("notes", "Create"), ("talk.dks", "CreatePresentation"), ("talk", "CreatePresentation")];

/// Makes one of [`KINDS`] and gives its path.
fn made(place: &Place, host: &Host, name: &str, making: &str) -> PathBuf {
    let path = place.path(name);
    let reply = call(host, json!({"type": making, "value": {"path": path, "title": "Title", "theme": ""}}));
    assert_eq!(reply, json!({"type": "Done"}), "{name}");
    path
}

/// Changes the open text without saving, and gives what it then is.
fn type_in(host: &Host, session: u64, word: &str) -> String {
    let before = source(host, session);
    let after = before.replacen("Title", &format!("Title {word}"), 1);
    assert_ne!(after, before);
    let set = call(host, json!({"type": "SetSource", "value": {"session": session, "text": after}}));
    assert_ne!(set["type"], "Failed", "{set}");
    source(host, session)
}

/// Whether unsaved work is offered when a path is opened, and its session.
fn offered(host: &Host, path: &Path) -> (bool, u64) {
    let opened = call(host, json!({"type": "Open", "value": {"path": path, "author": ""}}));
    assert_eq!(opened["type"], "Opened", "{opened}");
    (opened["value"]["recovery"] == true, opened["value"]["session"].as_u64().expect("a number"))
}

/// The file that holds the text: the file itself, or the one of the folder.
fn text_file(path: &Path) -> PathBuf {
    ["document.md", "presentation.toml"]
        .iter()
        .map(|name| path.join(name))
        .find(|file| file.exists())
        .unwrap_or_else(|| path.to_path_buf())
}

/// Writes in a file what another program wrote, with a date of its own.
fn arrives(from: &Path, at: &Path) {
    std::fs::copy(text_file(from), text_file(at)).expect("it arrives");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let file = std::fs::File::options().write(true).open(text_file(at)).expect("opened");
    file.set_modified(later).expect("dated");
}

#[test]
fn save_as_takes_the_unsaved_work_along_and_leaves_the_original_as_it_was_saved() {
    for (name, making) in KINDS {
        let place = Place::new();
        let (host, _received) = place.host();
        let path = made(&place, &host, name, making);
        let session = open(&host, &path);
        let before = std::fs::read(text_file(&path)).expect("read");
        let work = type_in(&host, session, "new");
        let copy = place.path(&format!("copy {name}"));
        let saved = call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": copy}}));
        assert_eq!(saved, json!({"type": "Done"}), "{name}");
        assert_eq!(std::fs::read(text_file(&path)).expect("read"), before, "{name}: the original did not change");
        close(&host, session);
        assert_eq!(std::fs::read(text_file(&path)).expect("read"), before, "{name}");
        let (asked, original) = offered(&host, &path);
        assert!(!asked, "{name}: the work is in the copy");
        assert!(!source(&host, original).contains("Title new"), "{name}");
        let (asked, copied) = offered(&host, &copy);
        assert_eq!((asked, source(&host, copied)), (false, work), "{name}");

        // What is typed in the original after the copy is work of its own.
        type_in(&host, original, "one");
        let copy = place.path(&format!("second {name}"));
        call(&host, json!({"type": "SaveAs", "value": {"session": original, "path": copy}}));
        let more = type_in(&host, original, "two");
        close(&host, original);
        let (asked, again) = offered(&host, &path);
        assert!(asked, "{name}");
        call(&host, json!({"type": "Recover", "value": {"session": again, "take": true}}));
        assert_eq!(source(&host, again), more, "{name}");
    }
}

#[test]
fn a_session_goes_on_with_its_copy_and_keeps_what_can_be_undone() {
    for (name, making) in KINDS {
        let place = Place::new();
        let (host, _received) = place.host();
        let path = made(&place, &host, name, making);
        let session = open(&host, &path);
        let saved = source(&host, session);
        let work = type_in(&host, session, "new");
        let copy = place.path(&format!("copy {name}"));
        let going = call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": copy, "go_on": true}}));
        assert_eq!(going["type"], "Path", "{name}: {going}");
        let folder = PathBuf::from(going["value"].as_str().expect("a folder"));
        assert!(text_file(&folder).is_file(), "{name}: {}", folder.display());
        let now = |session: u64| call(&host, json!({"type": "Now", "value": {"session": session}}))["value"].clone();
        assert_eq!((source(&host, session), &now(session)["modified"]), (work.clone(), &json!(false)), "{name}");

        // The original is as it was, free for somebody else to open, and offers nothing.
        let (asked, original) = offered(&host, &path);
        assert_eq!((asked, source(&host, original)), (false, saved.clone()), "{name}");
        close(&host, original);

        // What was typed before the copy can be undone in it, and is saved in it.
        let undo = if making == "Create" {
            json!({"type": "Input", "value": {"session": session, "input": {"type": "Undo"}}})
        } else {
            json!({"type": "SlidesUndo", "value": {"session": session}})
        };
        assert_ne!(call(&host, undo)["type"], "Failed", "{name}");
        assert_eq!(source(&host, session), saved, "{name}");
        assert_eq!(now(session)["modified"], true, "{name}: the copy holds the work");
        assert_eq!(call(&host, json!({"type": "Save", "value": {"session": session}})), json!({"type": "Done"}));
        close(&host, session);
        let (asked, copied) = offered(&host, &copy);
        assert_eq!((asked, source(&host, copied)), (false, saved), "{name}");
        close(&host, copied);
        assert_eq!(place.working_folders(), 0, "{name}");
    }
}

#[test]
fn unsaved_work_is_found_after_the_file_is_renamed_and_dropping_it_gives_the_file_back() {
    for (name, making) in KINDS {
        let place = Place::new();
        let (host, _received) = place.host();
        let path = made(&place, &host, name, making);
        let session = open(&host, &path);
        let saved = source(&host, session);
        let work = type_in(&host, session, "new");
        close(&host, session);
        let renamed = place.path(&format!("renamed {name}"));
        std::fs::rename(&path, &renamed).expect("renamed");
        let (asked, session) = offered(&host, &renamed);
        assert!(asked, "{name}");
        call(&host, json!({"type": "Recover", "value": {"session": session, "take": true}}));
        assert_eq!(source(&host, session), work, "{name}");
        close(&host, session);

        let (asked, session) = offered(&host, &renamed);
        assert!(asked, "{name}: taken and not saved, it is offered again");
        let dropped = call(&host, json!({"type": "Recover", "value": {"session": session, "take": false}}));
        assert_eq!(dropped, json!({"type": "Done"}), "{name}");
        assert_eq!(source(&host, session), saved, "{name}");
        close(&host, session);
        assert!(!offered(&host, &renamed).0, "{name}: it was answered");
    }
}

#[test]
fn what_someone_else_wrote_is_read_when_nothing_is_lost_and_asked_about_otherwise() {
    for (name, making) in KINDS {
        let place = Place::new();
        let (host, received) = place.host();
        let path = made(&place, &host, name, making);
        let theirs = made(&place, &host, &format!("theirs {name}"), making);
        let other = open(&host, &theirs);
        let text = type_in(&host, other, "of theirs");
        write(&host, other, &text);
        let session = open(&host, &path);
        arrives(&theirs, &path);
        assert_eq!(next(&received, "Outside"), "Reloaded", "{name}");
        assert_eq!(source(&host, session), text, "{name}");

        // Now with something typed here.
        let mine = type_in(&host, session, "and mine");
        let text = type_in(&host, other, "again");
        write(&host, other, &text);
        arrives(&theirs, &path);
        next(&received, "FileChanged");
        let refused = call(&host, json!({"type": "Save", "value": {"session": session}}));
        assert_eq!(refused["type"], "Failed", "{name}");
        assert!(refused["value"].as_str().unwrap_or_default().contains("changed on disk"), "{refused}");
        assert_eq!(source(&host, session), mine, "{name}: nothing is lost here");
        assert_eq!(
            std::fs::read(text_file(&path)).expect("read"),
            std::fs::read(text_file(&theirs)).expect("read"),
            "{name}: nor there"
        );
        // Their version, or this one.
        let read = call(&host, json!({"type": "Reload", "value": {"session": session}}));
        assert_ne!(read["type"], "Failed", "{name}: {read}");
        assert_eq!(source(&host, session), text, "{name}");
        let mine = type_in(&host, session, "after all");
        arrives(&theirs, &path);
        next(&received, "FileChanged");
        let over = call(&host, json!({"type": "SaveOver", "value": {"session": session}}));
        assert_eq!(over, json!({"type": "Done"}), "{name}");
        close(&host, session);
        let (asked, session) = offered(&host, &path);
        assert_eq!((asked, source(&host, session)), (false, mine), "{name}");
    }
}

#[test]
fn half_a_file_that_is_on_its_way_changes_nothing_until_the_rest_is_there() {
    let place = Place::new();
    let (host, received) = place.host();
    let path = made(&place, &host, "notes.dkw", "Create");
    let theirs = made(&place, &host, "theirs.dkw", "Create");
    let other = open(&host, &theirs);
    let text = type_in(&host, other, "of theirs");
    write(&host, other, &text);
    let session = open(&host, &path);
    let before = source(&host, session);
    let whole = std::fs::read(&theirs).expect("read");
    std::fs::write(&path, &whole[..whole.len() / 2]).expect("written");
    std::thread::sleep(std::time::Duration::from_millis(1200)); // two looks
    assert_eq!(source(&host, session), before);
    std::fs::write(&path, &whole).expect("written");
    assert_eq!(next(&received, "Outside"), "Reloaded");
    assert_eq!(source(&host, session), text);
}

#[test]
fn a_file_renamed_while_it_is_open_is_saved_under_its_old_name_and_the_person_is_told() {
    for (name, making) in KINDS {
        let place = Place::new();
        let (host, received) = place.host();
        let path = made(&place, &host, name, making);
        let session = open(&host, &path);
        let work = type_in(&host, session, "new");
        std::fs::rename(&path, place.path(&format!("renamed {name}"))).expect("renamed");
        let saved = call(&host, json!({"type": "Save", "value": {"session": session}}));
        assert_eq!(saved, json!({"type": "Done"}), "{name}");
        let told = next(&received, "MadeAgain");
        // The folder is named in its full form (a temporary folder is often reached by a link, or by
        // a short name on Windows), and the file is made again under the name it had.
        let folder = decker_session::full_path(path.parent().expect("in a folder"));
        let again = folder.join(path.file_name().expect("named"));
        assert!(told.as_str().is_some_and(|told| Path::new(told).starts_with(&again)), "{name}: {told} / {again:?}");
        close(&host, session);
        let (asked, session) = offered(&host, &path);
        assert_eq!((asked, source(&host, session)), (false, work), "{name}");
    }
}

#[test]
fn a_picture_added_and_never_saved_is_unsaved_work_of_a_file() {
    let place = Place::new();
    let (host, _received) = place.host();
    let path = made(&place, &host, "notes.dkw", "Create");
    let opened = call(&host, json!({"type": "Open", "value": {"path": path, "author": ""}}));
    let folder = PathBuf::from(opened["value"]["folder"].as_str().expect("a folder"));
    std::fs::write(folder.join("figure.svg"), "<svg/>").expect("written");
    close(&host, opened["value"]["session"].as_u64().expect("a number"));

    let (asked, session) = offered(&host, &path);
    assert!(asked);
    call(&host, json!({"type": "Recover", "value": {"session": session, "take": false}}));
    assert!(!folder.join("figure.svg").exists(), "dropped, the folder is as the file is");
    close(&host, session);
    assert_eq!(place.working_folders(), 0);
}

#[test]
fn work_typed_before_answering_about_an_earlier_run_loses_neither() {
    let place = Place::new();
    let (host, _received) = place.host();
    let path = made(&place, &host, "notes.dkw", "Create");
    let session = open(&host, &path);
    let first = type_in(&host, session, "first");
    close(&host, session);
    let (asked, session) = offered(&host, &path);
    assert!(asked);
    let second = type_in(&host, session, "second");
    close(&host, session);
    let (asked, session) = offered(&host, &path);
    assert!(asked);
    call(&host, json!({"type": "Recover", "value": {"session": session, "take": true}}));
    assert_eq!(source(&host, session), second, "the latest first");
    call(&host, json!({"type": "Save", "value": {"session": session}}));
    close(&host, session);
    let (asked, session) = offered(&host, &path);
    assert!(asked, "the earlier one is still there");
    call(&host, json!({"type": "Recover", "value": {"session": session, "take": true}}));
    assert_eq!(source(&host, session), first);
}

#[test]
fn looking_is_not_work() {
    let place = Place::new();
    let (host, _received) = place.host();
    let path = made(&place, &host, "notes.dkw", "Create");
    let session = open(&host, &path);
    for look in ["Versions", "Outline", "BibEntries", "Notations", "Languages", "Settle"] {
        // What each answers does not matter here: only that it leaves nothing in the folder.
        call(&host, json!({"type": look, "value": {"session": session}}));
    }
    close(&host, session);
    assert_eq!(place.working_folders(), 0);
}

#[test]
fn a_save_is_answered_once_the_text_is_on_the_disk() {
    for (name, making) in KINDS {
        let place = Place::new();
        let (host, _received) = place.host();
        let path = made(&place, &host, name, making);
        let session = open(&host, &path);
        let start = source(&host, session);
        for round in 0..5 {
            // Several changes wait before the save: a save that is answered when it is only asked
            // for is caught here.
            for step in 0..5 {
                let text = start.replacen("Title", &format!("Title {round}{step}"), 1);
                let set = call(&host, json!({"type": "SetSource", "value": {"session": session, "text": text}}));
                assert_ne!(set["type"], "Failed", "{set}");
            }
            let saved = call(&host, json!({"type": "Save", "value": {"session": session}}));
            let written = std::fs::read(text_file(&path)).expect("read");
            assert_eq!(saved, json!({"type": "Done"}), "{name}");
            // One file is packed: there the word is looked for by opening a copy of it.
            let copy = place.path(&format!("{round} {name}"));
            if text_file(&path) == path {
                std::fs::write(&copy, written).expect("copied");
                let (_, copied) = offered(&host, &copy);
                assert!(source(&host, copied).contains(&format!("Title {round}4")), "{name}");
                close(&host, copied);
            } else {
                assert!(String::from_utf8_lossy(&written).contains(&format!("Title {round}4")), "{name}");
            }
        }
    }
}
