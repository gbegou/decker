//! Going on where a document was left: the place is on this computer, for a folder, a file and a
//! chapter alone, and never in what is given to someone else.

use std::path::Path;

use decker_host::Host;
use serde_json::{json, Value};

mod place;
use place::{call, close, open, Place};

/// Puts the caret at the start of the heading with a title.
fn go_to(host: &Host, session: u64, title: &str) {
    let outline = call(host, json!({"type": "Outline", "value": {"session": session}}));
    let entry = outline["value"].as_array().expect("done").iter().find(|entry| entry["title"] == title).expect(title);
    let caret = json!({"block": entry["block"], "part": {"type": "Body"}, "offset": 0});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    call(host, json!({"type": "Input", "value": {"session": session, "input": select}}));
}

/// The section where a document is said to have been left.
fn left(host: &Host, session: u64) -> Value {
    call(host, json!({"type": "LeftAt", "value": {"session": session}}))["value"]["section"].clone()
}

const TEXT: &str = "# Waves\n\nDeep.\n\n# Tides\n\nSlow.\n";

/// A folder with a document.
fn folder(place: &Place, name: &str) -> std::path::PathBuf {
    let folder = place.path(name);
    std::fs::create_dir_all(&folder).expect("done");
    std::fs::write(folder.join("document.md"), TEXT).expect("done");
    folder
}

/// Whether a file under `root`, or its name, holds a word.
fn holds(root: &Path, word: &str) -> bool {
    std::fs::read_dir(root).expect("done").flatten().any(|entry| {
        let path = entry.path();
        path.is_dir() && holds(&path, word)
            || path.is_file() && String::from_utf8_lossy(&std::fs::read(&path).expect("done")).contains(word)
    })
}

#[test]
fn a_document_says_where_it_was_left_on_this_computer_only() {
    let (here, there) = (Place::new(), Place::new());
    let folder = folder(&here, "Thèse");
    let (host, _pushes) = here.host();
    let session = open(&host, &folder);
    assert_eq!(left(&host, session), Value::Null, "never opened before");
    go_to(&host, session, "Tides");
    close(&host, session);
    assert_eq!(std::fs::read_dir(&folder).expect("done").count(), 1, "nothing is written in the folder");
    assert!(!holds(&folder, "same_before"));

    let session = open(&host, &folder);
    assert_eq!(left(&host, session), "Tides");
    close(&host, session);
    let session = open(&host, &folder);
    assert_eq!(left(&host, session), "Tides", "a look at the first page forgets nothing");
    let (other, _pushes) = there.host();
    let seen = open(&other, &folder);
    assert_eq!(left(&other, seen), Value::Null, "another computer");
}

#[test]
fn a_file_is_known_by_its_name_and_a_save_is_enough() {
    let place = Place::new();
    let (host, _pushes) = place.host();
    let (file, folder) = (place.path("Mémoire.dkw"), folder(&place, "Mémoire"));
    let session = open(&host, &folder);
    let saved = json!({"type": "SaveAs", "value": {"session": session, "path": file, "go_on": true}});
    assert_eq!(call(&host, saved)["type"], "Path");
    go_to(&host, session, "Tides");
    assert_eq!(call(&host, json!({"type": "Save", "value": {"session": session}}))["type"], "Done");
    assert_eq!(left(&host, session), "Tides", "noted before the document is closed: decker may not get to it");
    close(&host, session);
    let session = open(&host, &file);
    assert_eq!(left(&host, session), "Tides");
    // The person's copy, unpacked, has nothing of it.
    let unpacked = place.path("unpacked");
    decker_container::unpack(&file, &unpacked).expect("done");
    assert!(!holds(&unpacked, "same_before"));
}

#[test]
fn a_chapter_alone_has_a_place_of_its_own() {
    let place = Place::new();
    let (host, _pushes) = place.host();
    let folder = place.path("Thesis");
    std::fs::create_dir_all(folder.join("chapters")).expect("done");
    std::fs::write(folder.join("document.md"), "::: {.chapter file=\"chapters/tank.md\"}\n:::\n").expect("done");
    std::fs::write(
        folder.join("chapters/tank.md"),
        "+++\nmain = \"../document.md\"\n+++\n\n# Tank\n\nOne.\n\n## Walls\n\nTwo.\n",
    )
    .expect("done");
    let chapter = folder.join("chapters/tank.md");
    let session = open(&host, &chapter);
    go_to(&host, session, "Walls");
    close(&host, session);
    let whole = open(&host, &folder);
    assert_eq!(left(&host, whole), Value::Null);
    let session = open(&host, &chapter);
    assert_eq!(left(&host, session), "Walls");
}
