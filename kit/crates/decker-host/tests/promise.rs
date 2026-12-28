//! What is promised to a person about their file (`docs/dev/architecture/files.md`), through the
//! host: for a document and for a presentation, kept as one file and as a folder.

use std::path::{Path, PathBuf};

use decker_host::Host;
use serde_json::json;

use crate::place::{call, close, next, open, source, write, Place};

/// A document, one with chapters in files of their own ([`THESIS`]) and a presentation, as a file and
/// as a folder: the name, and the call that makes it.
const KINDS: [(&str, &str); 6] = [
    ("notes.dkw", "Create"),
    ("notes", "Create"),
    ("thesis.dkw", "Create"),
    ("thesis", "Create"),
    ("talk.dks", "CreatePresentation"),
    ("talk", "CreatePresentation"),
];

/// What a document called a thesis holds: what is typed in it goes in its first chapter.
const THESIS: &str = "::: {.chapter file=\"chapters/tank.md\"}\n# The Title\n\nDeep.\n:::\n\n\
                      ::: {.chapter file=\"chapters/tides.md\"}\n# Tides\n\nThe sea rises twice a day.\n:::\n";

/// Makes one of [`KINDS`] and gives its path.
fn made(place: &Place, host: &Host, name: &str, making: &str) -> PathBuf {
    let path = place.path(name);
    let reply = call(host, json!({"type": making, "value": {"path": path, "title": "Title", "theme": ""}}));
    assert_eq!(reply, json!({"type": "Done"}), "{name}");
    if name.contains("thesis") {
        let session = open(host, &path);
        let text = format!("{}\n{THESIS}", source(host, session));
        assert_eq!(write(host, session, &text), json!({"type": "Done"}), "{name}");
        close(host, session);
    }
    path
}

/// What a file or a folder holds: the text, and the chapters in files of their own.
fn bytes(path: &Path) -> Vec<Vec<u8>> {
    let files = [text_file(path), path.join("chapters/tank.md"), path.join("chapters/tides.md")];
    files.iter().filter_map(|file| std::fs::read(file).ok()).collect()
}

/// Changes the open text without saving, and gives what it then is.
fn type_in(host: &Host, session: u64, word: &str) -> String {
    let before = source(host, session);
    let title = if before.contains("The Title") { "The Title" } else { "Title" };
    let after = before.replacen(title, &format!("{title} {word}"), 1);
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
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let chapter = |path: &Path| path.join("chapters/tank.md");
    for (from, to) in [(chapter(from), chapter(at)), (text_file(from), text_file(at))] {
        if from.exists() {
            // Copied beside, dated, then renamed: decker, looking at any moment, sees one change and not two.
            let beside = to.with_extension("arriving");
            std::fs::copy(from, &beside).expect("it arrives");
            let file = std::fs::File::options().write(true).open(&beside).expect("opened");
            file.set_modified(later).expect("dated");
            drop(file);
            std::fs::rename(&beside, &to).expect("in its place");
        }
    }
}

#[test]
fn save_as_takes_the_unsaved_work_along_and_leaves_the_original_as_it_was_saved() {
    for (name, making) in KINDS {
        let place = Place::new();
        let (host, _received) = place.host();
        let path = made(&place, &host, name, making);
        let session = open(&host, &path);
        let before = bytes(&path);
        let work = type_in(&host, session, "new");
        let copy = place.path(&format!("copy {name}"));
        let saved = call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": copy}}));
        assert_eq!(saved, json!({"type": "Done"}), "{name}");
        assert_eq!(bytes(&path), before, "{name}: the original did not change");
        close(&host, session);
        assert_eq!(bytes(&path), before, "{name}");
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
fn unsaved_work_of_a_folder_stays_on_its_computer_and_an_app_that_only_looks_leaves_it() {
    for (name, making) in KINDS.into_iter().filter(|(name, _)| !name.contains('.')) {
        let (ana, ben) = (Place::new(), Place::new());
        let ((host, _received), (other, _heard)) = (ana.host(), ben.host());
        let path = made(&ana, &host, name, making);
        let files = |path: &Path| {
            let entries = std::fs::read_dir(path).expect("listed").flatten();
            entries.map(|entry| entry.file_name()).collect::<std::collections::BTreeSet<_>>()
        };
        let before = files(&path);
        let session = open(&host, &path);
        let work = type_in(&host, session, "new");
        close(&host, session);
        assert_eq!(files(&path), before, "{name}: nothing of it is in the folder");

        // The folder is copied to the computer of Ben, who is asked nothing.
        let there = ben.path(name);
        decker_container::copy_folder(&path, &there, &[]).expect("copied");
        assert!(!offered(&other, &there).0, "{name}");

        let viewer = Host::new(|_| {}).with_area(ana.area()).for_viewing();
        let (asked, looked) = offered(&viewer, &path);
        assert!(!asked, "{name}: there is nothing to decide in an app that only looks");
        close(&viewer, looked);
        let (asked, session) = offered(&host, &path);
        assert!(asked, "{name}");
        call(&host, json!({"type": "Recover", "value": {"session": session, "take": true}}));
        assert_eq!(source(&host, session), work, "{name}");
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
        assert_eq!(bytes(&path), bytes(&theirs), "{name}: nor there");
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

#[test]
fn a_chapter_changed_on_both_sides_is_asked_about_and_read_alone() {
    let place = Place::new();
    let (host, received) = place.host();
    let path = made(&place, &host, "thesis", "Create");
    let session = open(&host, &path);
    let text = source(&host, session).replace("Deep.", "Deeper.").replace("twice", "two times");
    call(&host, json!({"type": "SetSource", "value": {"session": session, "text": text}}));
    let theirs = "+++\nmain = \"../document.md\"\n+++\n\n# The Title\n\nTheirs.\n";
    std::fs::write(path.join("chapters/tank.md"), theirs).expect("written");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let file = std::fs::File::options().write(true).open(path.join("chapters/tank.md")).expect("opened");
    file.set_modified(later).expect("dated");
    assert_eq!(next(&received, "FileChanged"), json!(["chapters/tank.md"]));
    let refused = call(&host, json!({"type": "Save", "value": {"session": session}}));
    let said = refused["value"].as_str().unwrap_or_default();
    assert!(said.contains("tank.md has changed on disk"), "{said}");
    call(&host, json!({"type": "ReloadChapters", "value": {"session": session}}));
    let now = source(&host, session);
    assert!(now.contains("Theirs.") && now.contains("two times"), "{now}");
    let saved = call(&host, json!({"type": "Save", "value": {"session": session}}));
    assert_eq!(saved, json!({"type": "Done"}));
}

/// The words of a text, without the files of its chapters: which chapter is in a file is no change
/// that can be rejected.
fn words(text: &str) -> Vec<&str> {
    text.lines().filter(|line| !line.is_empty() && !line.starts_with(":::")).collect()
}

#[test]
fn versions_are_compared_brought_back_and_received_with_their_chapters() {
    let place = Place::new();
    let (host, _received) = place.host();
    let path = made(&place, &host, "thesis", "Create");
    let (key, signer) = (json!({"name": "", "secret": ""}), json!({"name": "Ana", "email": ""}));
    let ana = open(&host, &path);
    let shared = place.path("shared");
    call(&host, json!({"type": "ShareWith", "value": {"session": ana, "place": shared}}));
    let send = |session: u64| {
        call(&host, json!({"type": "Send", "value": {"session": session, "key": key, "signer": signer}}))
    };
    let receive = |session: u64| {
        call(&host, json!({"type": "Receive", "value": {"session": session, "key": key, "signer": signer}}))["value"]
            .clone()
    };
    let sent = send(ana);
    assert_eq!(sent["type"], "Versions", "{sent}");
    let first = sent["value"]["versions"][0]["id"].clone();
    let start = source(&host, ana);

    // Ben moves a paragraph to the other chapter and adds one in a file of its own.
    let folder = place.path("ben");
    call(&host, json!({"type": "Join", "value": {"place": shared, "path": folder, "key": key}}));
    let ben = open(&host, &folder);
    let late = "\n::: {.chapter file=\"chapters/late.md\"}\n# Late\n\nLast.\n:::\n";
    let theirs = start.replace("Deep.\n", "Deep.\n\nA paragraph about the depth of the tank.\n") + late;
    write(&host, ben, &theirs);
    assert_eq!(send(ben)["type"], "Versions");

    // Ana has changed the other chapter: both files are kept, and nothing is said to clash.
    let mine = start.replace("twice", "two times");
    write(&host, ana, &mine);
    let received = receive(ana);
    assert_eq!((&received["conflicts"], &received["differences"]), (&json!(0), &json!(0)), "{received}");
    let accept = json!({"type": "Decide", "value": {"scope": {"type": "All"}, "decision": "Accept"}});
    call(&host, json!({"type": "Run", "value": {"session": ana, "command": accept, "before": null}}));
    assert_eq!(source(&host, ana), theirs.replace("twice", "two times"));
    call(&host, json!({"type": "Save", "value": {"session": ana}}));
    assert!(path.join("chapters/late.md").is_file());

    // Both change one chapter: it is named.
    assert_eq!(send(ana)["type"], "Versions");
    receive(ben);
    call(&host, json!({"type": "Run", "value": {"session": ben, "command": accept, "before": null}}));
    for (session, words) in [(ben, "The last paragraph, by Ben."), (ana, "The last paragraph, by Ana.")] {
        let text = source(&host, session).replace("A paragraph about the depth of the tank.", words);
        write(&host, session, &text);
    }
    let sent = send(ben);
    assert_eq!(sent["type"], "Versions", "{sent}");
    let received = receive(ana);
    assert_eq!((&received["conflicts"], &received["conflict_files"]), (&json!(1), &json!(["chapters/tank.md"])));

    // The first version, whole: compared, and brought back without the file it did not have.
    let before = source(&host, ana);
    let compared = call(&host, json!({"type": "CompareVersion", "value": {"session": ana, "version": first}}));
    assert_eq!(compared["type"], "Compared", "{compared}");
    let pages: u64 = serde_json::from_value(compared["value"]["session"].clone()).expect("a session");
    let reject = json!({"type": "Decide", "value": {"scope": {"type": "All"}, "decision": "Reject"}});
    call(&host, json!({"type": "Run", "value": {"session": pages, "command": reject, "before": null}}));
    assert_eq!(words(&source(&host, pages)), words(&start));
    assert_eq!(source(&host, ana), before, "the document stays as it is");
    let back = json!({"type": "RestoreVersion", "value": {"session": ana, "version": first, "signer": signer}});
    assert_eq!(call(&host, back)["type"], "Versions");
    assert_eq!(source(&host, ana), start);
    assert!(!path.join("chapters/late.md").exists());
}
