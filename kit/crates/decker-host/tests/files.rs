//! Documents and presentations kept as one file, through the host and in JSON: made, opened,
//! saved, closed, copied from a file to a folder and back, with their versions.

use std::path::PathBuf;
use std::sync::mpsc::channel;

use decker_host::{Host, Push};
use serde_json::json;

use crate::place::{call, close, create, next, open, source, write, Place};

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
fn a_font_put_in_the_folder_travels_with_the_file_and_one_the_computer_does_not_have_is_refused() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("marées.dkw");
    create(&host, &file);
    let fonts =
        |opened: &serde_json::Value| PathBuf::from(opened["value"]["folder"].as_str().expect("a folder")).join("fonts");
    let opened = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    let session = serde_json::from_value(opened["value"]["session"].clone()).expect("a session");
    let asked = json!({"type": "AddComputerFont", "value": {"session": session, "family": "No Such Math"}});
    let refused = call(&host, asked);
    assert_eq!(refused["value"], "The font \"No Such Math\" is not on this computer.");
    assert!(!fonts(&opened).exists());

    std::fs::create_dir(fonts(&opened)).expect("made");
    std::fs::write(fonts(&opened).join("Tide.otf"), "a font").expect("written");
    write(&host, session, "+++\n[layout.text]\nmath_font = \"Tide\"\n+++\n\n$x$\n");
    close(&host, session);
    let again = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
    assert_eq!(std::fs::read(fonts(&again).join("Tide.otf")).expect("kept"), b"a font");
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

    // Something is typed here, and a co-author's copy arrives through the synchronized folder.
    let theirs = place.path("theirs.dkw");
    create(&host, &theirs);
    let other = open(&host, &theirs);
    write(&host, other, "Their words, which are many more than ours.\n");
    close(&host, other);
    call(&host, json!({"type": "SetSource", "value": {"session": session, "text": "Our word.\n"}}));
    std::fs::rename(&theirs, &file).expect("their file arrives");

    let refused = write(&host, session, "Our words.\n");
    assert_eq!(refused["type"], "Failed");
    assert!(refused["value"].as_str().expect("a sentence").contains("changed on disk"), "{refused}");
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
        // The person can always put the work elsewhere: it does not go through this disk.
        assert_eq!(copied["type"], "Done", "{name}: {copied}");
        let copied = open(&host, &copy);
        assert_eq!(source(&host, copied), changed, "{name}: the copy has the new text");
        close(&host, copied);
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

#[test]
fn a_file_the_system_refuses_is_explained_without_the_words_of_the_system() {
    let place = Place::new();
    let (host, _received) = place.host();
    let missing = place.path("nothing.dkw");
    let mut said = vec![call(&host, json!({"type": "Open", "value": {"path": missing, "author": ""}}))];
    let file = place.path("notes.dkw");
    create(&host, &file);
    let session = open(&host, &file);
    // A file stands where the folder of the copies should be.
    std::fs::write(place.path("not a folder"), "").expect("written");
    let inside = |name: &str| place.path("not a folder").join(name);
    said.push(call(&host, json!({"type": "SaveAs", "value": {"session": session, "path": inside("copy.dkw")}})));
    said.push(call(&host, json!({"type": "ExportPdf", "value": {"session": session, "path": inside("paper.pdf")}})));
    close(&host, session);
    for (reply, name) in said.iter().zip(["“nothing.dkw”", "“copy.dkw”: its folder was not found", "“paper.pdf”"])
    {
        let why = reply["value"].as_str().unwrap_or_default();
        assert_eq!(reply["type"], "Failed", "{reply}");
        assert!(why.contains(name) && why.ends_with('.') && !why.contains("os error"), "{why}");
    }
}

/// Hurts one byte of a version, in a file. Which piece is hurt matters: git can go on without the
/// text of an earlier version, not without the version itself.
fn hurt_a_version(file: &std::path::Path, id: &str) {
    let mut bytes = std::fs::read(file).expect("read");
    // Two characters of the name, `/` and the 38 others, then the bytes of the piece.
    let name = format!(".git/objects/{}/{}", &id[..2], &id[2..]);
    let found = bytes.windows(name.len()).position(|part| part == name.as_bytes()).expect("the version is there");
    bytes[found + name.len() + 5] ^= 0xff;
    std::fs::write(file, bytes).expect("written");
}

#[test]
fn a_damaged_file_is_left_alone_and_what_is_whole_in_it_opens_from_another() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = place.path("Thèse.dkw");
    create(&host, &file);
    let session = open(&host, &file);
    write(&host, session, "Deep water.\n");
    let signer = json!({"name": "Ana", "email": ""});
    let version = json!({"type": "SaveVersion", "value": {"session": session, "note": "Sent", "signer": signer}});
    let saved = call(&host, version);
    let id = saved["value"]["versions"][0]["id"].as_str().expect("a version").to_string();
    close(&host, session);

    // First the version, then the end of the file.
    for (rank, damage) in ["a version", "the end"].into_iter().enumerate() {
        let file = place.path(&format!("copy {rank}.dkw"));
        std::fs::copy(place.path("Thèse.dkw"), &file).expect("copied");
        if rank == 0 {
            hurt_a_version(&file, &id);
        } else {
            let whole = std::fs::read(&file).expect("read");
            std::fs::write(&file, &whole[..whole.len() - 30]).expect("cut");
        }
        let before = std::fs::read(&file).expect("read");
        let refused = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
        assert_eq!(refused["type"], "Failed", "{damage}: {refused}");
        let said = refused["value"].as_str().expect("a sentence");
        assert!(said.contains("is damaged") && said.contains("What could be read was saved in"), "{said}");
        assert_eq!(std::fs::read(&file).expect("read"), before, "the damaged file is as it was");

        let back = place.path(&format!("copy {rank} (recovered).dkw"));
        let session = open(&host, &back);
        assert_eq!(source(&host, session), "Deep water.\n", "{damage}");
        write(&host, session, "Deeper water.\n");
        let listed = call(&host, json!({"type": "Versions", "value": {"session": session}}));
        assert!(rank == 0 || listed["value"]["versions"][0]["note"] == "Sent", "{damage}: {listed}");
        let version = json!({"type": "SaveVersion", "value": {"session": session, "note": "Again", "signer": signer}});
        let saved = call(&host, version);
        // git cannot go on from a version of which a piece is lost, and says so; the text is safe.
        let goes_on = if rank == 0 { saved["type"] == "Failed" } else { saved["type"] == "Versions" };
        assert!(goes_on, "{damage}: {saved}");
        close(&host, session);
        // Asked again, the file made the first time is not replaced.
        let again = call(&host, json!({"type": "Open", "value": {"path": file, "author": ""}}));
        assert!(again["value"].as_str().is_some_and(|said| said.contains("already")), "{again}");
    }
}
