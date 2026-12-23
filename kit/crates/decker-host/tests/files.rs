//! Documents and presentations kept as one file, through the host and in JSON: made, opened,
//! saved, closed, copied from a file to a folder and back, with their versions.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use decker_host::{Area, Call, Host, Push};
use serde_json::{json, Value};

/// A place for files and for the working folders, in a temporary folder.
struct Place {
    /// The temporary folder.
    home: tempfile::TempDir,
}

impl Place {
    /// A new place.
    fn new() -> Place {
        Place { home: tempfile::tempdir().expect("a folder to write in") }
    }

    /// A path in the place: the names have spaces and French letters, as the owner's files do.
    fn path(&self, name: &str) -> PathBuf {
        self.home.path().join(name)
    }

    /// The working folders kept for open files.
    fn area(&self) -> Area {
        Area::at(&self.home.path().join("travail"))
    }

    /// How many working folders there are.
    fn working_folders(&self) -> usize {
        std::fs::read_dir(self.area().root()).map(|entries| entries.count()).unwrap_or(0)
    }

    /// A host that keeps its working folders here, with the pushes it makes.
    fn host(&self) -> (Host, Receiver<Value>) {
        let (pushes, received) = channel();
        let host = Host::new(move |push: Push| {
            let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
        });
        (host.with_area(self.area()), received)
    }
}

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Waits for the next push of a kind of event.
fn next(received: &Receiver<Value>, kind: &str) -> Value {
    loop {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the session pushes");
        if push["event"]["type"] == kind {
            return push["event"]["value"].clone();
        }
    }
}

/// Opens a path, and gives the number of the session.
fn open(host: &Host, path: &Path) -> u64 {
    let opened = call(host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(opened["type"], "Opened", "{opened}");
    opened["value"]["session"].as_u64().expect("a number")
}

/// Sets the text of an open document as source, and saves.
fn write(host: &Host, session: u64, text: &str) -> Value {
    call(host, json!({"type": "SetSource", "value": {"session": session, "text": text}}));
    call(host, json!({"type": "Save", "value": {"session": session}}))
}

/// The source of an open document.
fn source(host: &Host, session: u64) -> String {
    call(host, json!({"type": "Source", "value": {"session": session}}))["value"].as_str().expect("text").to_string()
}

/// Closes a session.
fn close(host: &Host, session: u64) {
    assert_eq!(call(host, json!({"type": "Close", "value": {"session": session}})), json!({"type": "Done"}));
}

/// Makes a new document file, with a title.
fn create(host: &Host, path: &Path) {
    let made = call(host, json!({"type": "Create", "value": {"path": path, "title": "Mémoire"}}));
    assert_eq!(made, json!({"type": "Done"}));
}

#[test]
fn a_document_is_made_as_a_file_edited_saved_closed_and_found_again() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("Thèse finale.dkw");
    create(&host, &file);
    assert!(file.is_file(), "one file, not a folder");
    assert_eq!(place.working_folders(), 0);

    let session = open(&host, &file);
    assert_eq!(place.working_folders(), 1, "the file is unpacked while it is open");
    write(&host, session, "# Mémoire\n\nL'eau profonde.\n");
    close(&host, session);
    assert_eq!(place.working_folders(), 0, "closed and saved: nothing is left");

    let again = open(&host, &file);
    assert_eq!(source(&host, again), "# Mémoire\n\nL'eau profonde.\n");
    close(&host, again);
}

#[test]
fn the_working_folder_is_named_in_the_reply_and_holds_the_files_of_the_document() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("rapport.dkw");
    create(&host, &file);
    let opened = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    let folder = PathBuf::from(opened["value"]["folder"].as_str().expect("a folder"));
    assert!(folder.join("document.md").is_file());
    assert_eq!(folder.file_name().and_then(|name| name.to_str()), Some("rapport"));
    // A folder opened as a folder says it is its own.
    let plain = place.path("plain");
    create(&host, &plain);
    let opened = call(&host, json!({"type": "Open", "value": {"path": plain, "author": ""}}));
    assert_eq!(opened["value"]["folder"].as_str(), plain.to_str());
}

#[test]
fn the_versions_travel_with_the_file() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("histoire.dkw");
    create(&host, &file);
    let session = open(&host, &file);
    write(&host, session, "First draft.\n");
    let signer = json!({"name": "Ana", "email": ""});
    let saved =
        call(&host, json!({"type": "SaveVersion", "value": {"session": session, "note": "Sent", "signer": signer}}));
    assert_eq!(saved["type"], "Versions", "{saved}");
    close(&host, session);

    // Opened again, from the file alone, the version is there.
    let again = open(&host, &file);
    let listed = call(&host, json!({"type": "Versions", "value": {"session": again}}));
    assert_eq!(listed["value"]["versions"][0]["note"], "Sent");
    close(&host, again);
}

#[test]
fn a_file_open_twice_is_refused_and_a_file_changed_by_someone_else_is_not_overwritten() {
    let place = Place::new();
    let (host, received) = place.host();
    let file = place.path("partagé.dkw");
    create(&host, &file);
    let session = open(&host, &file);
    let busy = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    assert_eq!(busy["type"], "Failed");
    assert!(busy["value"].as_str().expect("a sentence").contains("already open"), "{busy}");

    // A co-author's copy arrives through the synchronised folder.
    let theirs = place.path("theirs.dkw");
    create(&host, &theirs);
    let other = open(&host, &theirs);
    write(&host, other, "Their words, which are many more than ours.\n");
    close(&host, other);
    std::fs::rename(&theirs, &file).expect("their file arrives");

    let refused = write(&host, session, "Our words.\n");
    assert_eq!(refused["type"], "Failed");
    assert!(refused["value"].as_str().expect("a sentence").contains("changed by someone else"), "{refused}");
    next(&received, "FileChanged");

    assert_eq!(call(&host, json!({"type": "SaveOver", "value": {"session": session}})), json!({"type": "Done"}));
    close(&host, session);
    let again = open(&host, &file);
    assert_eq!(source(&host, again), "Our words.\n");
}

#[test]
fn work_not_saved_when_the_file_is_closed_is_offered_again() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("brouillon.dkw");
    create(&host, &file);
    let session = open(&host, &file);
    call(&host, json!({"type": "SetSource", "value": {"session": session, "text": "Not saved.\n"}}));
    close(&host, session);
    assert_eq!(place.working_folders(), 1, "the unsaved work is kept");

    let opened = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    assert_eq!(opened["value"]["recovery"], true);
    let session = opened["value"]["session"].as_u64().expect("a number");
    call(&host, json!({"type": "Recover", "value": {"session": session, "take": true}}));
    assert_eq!(source(&host, session), "Not saved.\n");
    write(&host, session, "Not saved.\n");
    close(&host, session);
    assert_eq!(place.working_folders(), 0);
}

#[test]
fn save_as_changes_a_file_into_a_folder_and_back_with_its_versions() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("un.dkw");
    create(&host, &file);
    let session = open(&host, &file);
    write(&host, session, "Words.\n");
    let signer = json!({"name": "Ana", "email": ""});
    call(&host, json!({"type": "SaveVersion", "value": {"session": session, "note": "One", "signer": signer}}));

    let folder = place.path("dossier ouvert");
    assert_eq!(
        call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": folder}})),
        json!({"type": "Done"})
    );
    assert_eq!(std::fs::read_to_string(folder.join("document.md")).expect("the document"), "Words.\n");
    assert!(folder.join(".git").is_dir(), "the versions are copied");
    // A place that holds something is not written over.
    let taken = call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": folder}}));
    assert_eq!(taken["type"], "Failed");
    close(&host, session);

    let as_folder = open(&host, &folder);
    let back = place.path("deux.dkw");
    assert_eq!(
        call(&host, json!({"type": "SaveAs", "value": {"session": as_folder, "path": back}})),
        json!({"type": "Done"})
    );
    close(&host, as_folder);
    let session = open(&host, &back);
    assert_eq!(source(&host, session), "Words.\n");
    let listed = call(&host, json!({"type": "Versions", "value": {"session": session}}));
    assert_eq!(listed["value"]["versions"][0]["note"], "One");
    close(&host, session);
}

#[test]
fn a_presentation_is_a_dks_file_and_a_document_cannot_have_that_ending() {
    let place = Place::new();
    let (host, _received) = place.host();
    let talk = place.path("Conférence.dks");
    let made = call(
        &host,
        json!({"type": "CreatePresentation", "value": {"path": talk, "title": "La mer", "theme": "Ocean"}}),
    );
    assert_eq!(made, json!({"type": "Done"}));
    let opened = call(&host, json!({"type": "Open", "value": {"path": talk, "author": ""}}));
    assert_eq!(opened["value"]["kind"], "Presentation");
    let folder = PathBuf::from(opened["value"]["folder"].as_str().expect("a folder"));
    assert!(folder.join("presentation.toml").is_file());
    let session = opened["value"]["session"].as_u64().expect("a number");

    let copy = place.path("copie.dks");
    assert_eq!(
        call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": copy}})),
        json!({"type": "Done"})
    );
    assert!(copy.is_file());
    let wrong = call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": place.path("x.dkw")}}));
    assert_eq!(wrong["type"], "Failed");
    close(&host, session);

    let wrong = call(&host, json!({"type": "Create", "value": {"path": place.path("y.dks"), "title": "T"}}));
    assert_eq!(wrong["type"], "Failed");
    assert!(wrong["value"].as_str().expect("a sentence").contains(".dkw"), "{wrong}");
    assert!(!place.path("y.dks").exists());
}

#[test]
fn a_file_of_another_format_is_imported_as_a_file() {
    let place = Place::new();
    let (host, _received) = place.host();
    let markdown = place.path("note.md");
    std::fs::write(&markdown, "# Title\n\nSome words.\n").expect("a source");
    let imported =
        call(&host, json!({"type": "Import", "value": {"source": markdown, "path": place.path("importé.dkw")}}));
    assert_eq!(imported["type"], "Imported", "{imported}");
    let session = open(&host, &place.path("importé.dkw"));
    assert!(source(&host, session).contains("Some words."));
    close(&host, session);
}

#[test]
fn a_host_that_only_looks_opens_a_file_that_is_open_for_work() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("diapos.dks");
    call(&host, json!({"type": "CreatePresentation", "value": {"path": file, "title": "T", "theme": "Plain"}}));
    let editing = open(&host, &file);

    let (pushes, _heard) = channel();
    let viewer = Host::new(move |push: Push| {
        let _ = pushes.send(push);
    })
    .with_area(place.area())
    .for_viewing();
    let looked = call(&viewer, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    assert_eq!(looked["type"], "Opened", "{looked}");
    let folder = PathBuf::from(looked["value"]["folder"].as_str().expect("a folder"));
    assert!(folder.join("presentation.toml").is_file());
    let session = looked["value"]["session"].as_u64().expect("a number");
    assert_eq!(call(&viewer, json!({"type": "Close", "value": {"session": session}})), json!({"type": "Done"}));
    assert!(!folder.exists(), "a private copy leaves nothing");
    close(&host, editing);
}

#[test]
fn a_save_that_cannot_be_written_is_not_said_to_be_done_and_the_work_is_kept() {
    for (name, making, text) in
        [("notes.dkw", "Create", "document.md"), ("talk.dks", "CreatePresentation", "presentation.toml")]
    {
        let place = Place::new();
        let (host, _received) = place.host();
        let file = place.path(name);
        let made = call(&host, json!({"type": making, "value": {"path": file, "title": "T", "theme": ""}}));
        assert_eq!(made, json!({"type": "Done"}));
        let opened = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
        let session = opened["value"]["session"].as_u64().expect("a number");
        let folder = PathBuf::from(opened["value"]["folder"].as_str().expect("a folder"));
        // The text is first written beside itself: a folder of that name refuses it, as a full
        // disk does.
        let trap = folder.join(format!(".{text}.saving/inside"));
        std::fs::create_dir_all(&trap).expect("made");
        let before = source(&host, session);
        let changed = before.replace("\"T\"", "\"Tides\"");
        assert_ne!(changed, before, "{name}");
        let saved = write(&host, session, &changed);
        assert_eq!(saved["type"], "Failed", "{name}: {saved}");
        let copy = place.path(&format!("copy {name}"));
        let copied = call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": copy}}));
        assert_eq!(copied["type"], "Failed", "{name}: {copied}");
        assert!(!copy.exists(), "{name}: no copy of the old text passes for the new one");
        // The cause gone, the same work is saved.
        std::fs::remove_dir_all(trap.parent().expect("a folder")).expect("removed");
        assert_eq!(call(&host, json!({"type": "Save", "value": {"session": session}}))["type"], "Done", "{name}");
        close(&host, session);
        let again = open(&host, &file);
        assert_eq!(source(&host, again), changed, "{name}");
    }
}

#[test]
fn a_file_closed_after_a_save_that_failed_is_offered_again() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("notes.dkw");
    create(&host, &file);
    let opened = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    let session = opened["value"]["session"].as_u64().expect("a number");
    let folder = PathBuf::from(opened["value"]["folder"].as_str().expect("a folder"));
    std::fs::create_dir_all(folder.join(".document.md.saving/inside")).expect("made");
    write(&host, session, "Not on the disk.\n");
    close(&host, session);
    let opened = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    assert_eq!(opened["value"]["recovery"], true, "{opened}");
}
