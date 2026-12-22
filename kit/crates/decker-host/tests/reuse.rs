//! Slides and layouts of another presentation through the host, in JSON: from a file that is
//! open elsewhere, through a file of layouts, into a file.

use std::path::{Path, PathBuf};

use decker_host::{Area, Call, Host};
use serde_json::{json, Value};

/// A host that keeps its working folders in a temporary folder.
fn host(home: &Path) -> Host {
    Host::new(|_| {}).with_area(Area::at(&home.join("area")))
}

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, kind: &str, value: Value) -> Value {
    let call: Call = serde_json::from_value(json!({"type": kind, "value": value})).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Makes a presentation file and opens it.
fn talk(host: &Host, home: &Path, name: &str, theme: &str) -> (PathBuf, u64) {
    let path = home.join(name);
    let made = call(host, "CreatePresentation", json!({"path": path, "title": name, "theme": theme}));
    assert_eq!(made["type"], "Done", "{made}");
    (path.clone(), open(host, &path))
}

/// Opens a file and gives the number of its session.
fn open(host: &Host, path: &Path) -> u64 {
    let opened = call(host, "Open", json!({"path": path, "author": "Ana"}));
    opened["value"]["session"].as_u64().unwrap_or_else(|| panic!("{opened}"))
}

/// The source of an open presentation.
fn source(host: &Host, session: u64) -> String {
    call(host, "Source", json!({"session": session}))["value"].as_str().expect("text").to_string()
}

#[test]
fn slides_come_from_a_file_open_elsewhere_and_are_saved_with_it() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (theirs, from) = talk(&host, home.path(), "Théorie.dks", "Desert");
    let picture = home.path().join("tank.svg");
    std::fs::write(&picture, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>").expect("written");
    let added = call(&host, "AddPicture", json!({"session": from, "path": picture}));
    let text = source(&host, from)
        + &format!("\n[[slides.elements]]\ntype = \"picture\"\nrect = [0, 0, 90, 90]\nsource = {}\n", added["value"]);
    call(&host, "SetSource", json!({"session": from, "text": text}));
    let saved = call(&host, "Save", json!({"session": from}));
    assert_eq!(saved["type"], "Done", "{saved}");

    let seen = call(&host, "SlidesOverview", json!({"path": theirs}));
    assert_eq!(seen["value"]["slides"][0]["title"], "Théorie.dks", "{}", seen["type"]);

    let (ours, session) = talk(&host, home.path(), "Exposé.dks", "Ocean");
    let bring = json!({"session": session, "path": theirs, "slides": [0], "look": "Theirs"});
    let brought = call(&host, "SlidesBring", bring);
    assert_eq!(brought["type"], "SlidesBrought", "{brought}");
    assert_eq!(brought["value"]["missing"], json!([]));
    call(&host, "Save", json!({"session": session}));
    call(&host, "Close", json!({"session": session}));
    let again = open(&host, &ours);
    let text = source(&host, again);
    assert!(text.contains("Desert") && text.contains("figures/tank.svg"), "{text}");
    let folder = home.path().join("unpacked");
    decker_container::unpack(&ours, &folder).expect("unpacked");
    assert!(folder.join("figures/tank.svg").is_file(), "the picture is in the file");
}

#[test]
fn layouts_are_saved_applied_and_started_from() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (_, from) = talk(&host, home.path(), "theirs.dks", "Desert");
    let layouts = home.path().join("Laboratoire.dkl");
    for _ in 0..2 {
        // The second time replaces the first.
        let saved = call(&host, "LayoutsSave", json!({"session": from, "path": layouts}));
        assert_eq!(saved["type"], "Done", "{saved}");
    }
    let refused = call(&host, "LayoutsSave", json!({"session": from, "path": home.path().join("theirs.dks")}));
    assert_eq!(refused["type"], "Failed", "a presentation is not replaced by layouts");

    let (_, session) = talk(&host, home.path(), "ours.dks", "Ocean");
    let applied = call(&host, "LayoutsApply", json!({"session": session, "path": layouts}));
    assert_eq!(applied["type"], "SlidesBrought", "{applied}");
    let text = source(&host, session);
    assert!(text.contains("Desert") && !text.contains("Ocean"), "{text}");

    let new = home.path().join("new.dks");
    let made = call(&host, "CreateWithLayouts", json!({"path": new, "title": "Tides", "layouts": layouts}));
    assert_eq!(made["type"], "Done", "{made}");
    let text = source(&host, open(&host, &new));
    assert!(text.contains("Desert") && text.contains("Tides"), "{text}");

    let opened = call(&host, "Open", json!({"path": layouts, "author": "Ana"}));
    assert!(opened["value"].as_str().is_some_and(|why| why.contains("holds layouts")), "{opened}");
    let nothing = call(&host, "SlidesOverview", json!({"path": home.path().join("lost.dks")}));
    assert_eq!(nothing["type"], "Failed");
}

#[test]
fn a_picture_is_measured_as_typst_does() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (_, session) = talk(&host, home.path(), "talk.dks", "Ocean");
    let svg = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI0MCIgaGVpZ2h0PSIyMCIvPg==";
    let path = call(&host, "PutPicture", json!({"session": session, "name": "wave.svg", "data": svg}));
    let size = call(&host, "SlidesPictureSize", json!({"session": session, "source": path["value"]}));
    let (width, height) = (size["value"]["width"].as_f64(), size["value"]["height"].as_f64());
    assert_eq!(width.zip(height).map(|(width, height)| width / height), Some(2.0), "{size}");
    let none = call(&host, "SlidesPictureSize", json!({"session": session, "source": "lost.png"}));
    assert_eq!(none["value"], json!(null));
}
