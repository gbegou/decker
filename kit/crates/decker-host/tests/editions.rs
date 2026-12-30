//! The files made of an edition of a presentation: what the edition leaves out is in none of them, in any form.

use std::io::Read;
use std::path::Path;

use decker_host::{Call, Host};
use serde_json::{json, Value};

use crate::place;

/// Four slides: for all, only in the talk, a draft, and one with the tag `internal`, whose every part says WHISPER.
const DECK: &str = r##"title = "Tides"
bibliography = ["references.bib"]

[[pictures]]
file = "whisper.svg"
credit = "Whisperer"

[editions.client]
name = "For the client"

[editions.internal]
shows = ["internal"]

[[slides]]
notes = "Said to all."

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "Forall {{slide}} of {{slides}}" }]

[[slides.elements]]
type = "references"
rect = [60, 200, 300, 80]

[[slides.elements]]
type = "symbols"
rect = [400, 200, 300, 80]

[[slides.elements]]
type = "credits"
rect = [60, 300, 300, 80]

[[slides]]
only = ["talk"]

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "Spoken" }]

[[slides]]
only = ["draft"]

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "Unfinished" }]

[[slides]]
name = "WHISPER name"
section = "WHISPER part"
only = ["internal"]
notes = "WHISPER aloud, $whisper$."

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "WHISPER $whisper$ [@whisper2020]" }]

[[slides.elements]]
type = "picture"
source = "whisper.svg"
description = "WHISPER drawing"
rect = [60, 200, 100, 100]
"##;

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Every file under a path as text, with its name, the parts of an archive too.
fn all(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if path.is_dir() {
        let inside = std::fs::read_dir(path).expect("a folder");
        return inside.map(|one| all(&one.expect("a file").path())).collect();
    }
    let bytes = std::fs::read(path).expect("a file");
    let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(&bytes)) else {
        return format!("{name}\n{}\n", String::from_utf8_lossy(&bytes));
    };
    let mut parts = String::new();
    for index in 0..archive.len() {
        let mut part = Vec::new();
        archive.by_index(index).expect("a part").read_to_end(&mut part).expect("read");
        parts.push_str(&String::from_utf8_lossy(&part));
    }
    parts
}

/// A host with the deck open as session 1.
fn opened() -> (tempfile::TempDir, Host) {
    let place = tempfile::tempdir().expect("a folder");
    let write = |name: &str, text: &str| std::fs::write(place.path().join(name), text).expect("written");
    write("presentation.toml", DECK);
    write("notations.toml", "[notations.whisper]\nsymbol = \"w\"\ndescription = \"WHISPER symbol\"\n");
    write("references.bib", "@book{whisper2020, title={WHISPER book}, author={Whisperer, A.}, year={2020}}\n");
    write(
        "whisper.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"><rect width=\"9\" height=\"9\"/></svg>",
    );
    let host = Host::new(|_| {}).with_area(place::away());
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    call(&host, json!({"type": "Settle", "value": {"session": 1}}));
    (place, host)
}

#[test]
fn no_file_of_a_deck_has_a_word_of_a_slide_left_out() {
    let (_place, host) = opened();
    let made = tempfile::tempdir().expect("a folder");
    let export = |format: &str, edition: Option<&str>| {
        let path = made.path().join(format!("{format}-{}", edition.unwrap_or("usual")));
        let asked = json!({"session": 1, "format": format, "path": path, "edition": edition});
        let reply = call(&host, json!({"type": "Export", "value": asked}));
        assert_eq!(reply["type"], "Exported", "{format}: {reply}");
        all(&path)
    };
    for format in ["PowerPoint", "TypstProject", "Svg"] {
        for edition in [None, Some("talk"), Some("handout"), Some("client")] {
            let written = export(format, edition);
            assert!(format == "Svg" || written.contains("Forall"), "{format} {edition:?}: {written}");
            for hidden in ["whisper", "WHISPER", "Whisperer"] {
                let at = written.find(hidden).map(|at| written[..at].lines().rev().take(3).collect::<Vec<_>>());
                assert!(at.is_none(), "{format} {edition:?} has {hidden}: {at:?}");
            }
            assert!(edition.is_none() || !written.contains("Unfinished"), "{format} {edition:?}");
        }
        assert!(format == "Svg" || export(format, Some("internal")).contains("WHISPER"), "{format}");
    }
    // The notes of the talk are for its slides, and one page of a drawing is one slide.
    let slides = |edition| std::fs::read_dir(made.path().join(format!("Svg-{edition}"))).expect("a folder").count();
    assert_eq!([slides("usual"), slides("talk"), slides("client")], [1, 2, 1]);
}

#[test]
fn a_pdf_of_an_edition_has_its_slides_and_an_edition_that_is_not_there_is_said() {
    let (place, host) = opened();
    let pages = |of: &str, edition: Option<&str>| {
        let path = place.path().join("out.pdf");
        let choices = json!({"edition": edition});
        let asked = json!({"session": 1, "path": path, "of": of, "choices": choices});
        let reply = call(&host, json!({"type": "SlidesExportPdf", "value": asked}));
        if reply["type"] == "Failed" {
            return Err(reply["value"].as_str().unwrap_or_default().to_string());
        }
        let pdf = String::from_utf8_lossy(&std::fs::read(path).expect("written")).into_owned();
        let is_whole = edition == Some("internal") || (of, edition) == ("Everything", None);
        assert!(is_whole || !pdf.contains("WHISPER"), "{of} {edition:?}");
        Ok(pdf.matches("/Type /Page\n").count())
    };
    let each = |edition| ["Talk", "Handout", "Notes", "Everything"].map(|of| pages(of, edition).expect("a PDF"));
    assert_eq!(each(None)[..3], [2, 1, 2]);
    assert_eq!(each(Some("talk")), [2, 2, 2, 2]);
    assert_eq!(each(Some("client")), [1, 1, 1, 1]);
    assert_eq!(each(Some("internal")), [2, 2, 2, 2]);
    let said = pages("Handout", Some("press")).expect_err("no such edition");
    assert_eq!(said, "The presentation has no edition \"press\". It has: talk, handout, client, internal, all.");
}

#[test]
fn an_edition_is_presented_in_every_window_until_the_talk_is_again() {
    let (_place, host) = opened();
    let model = call(&host, json!({"type": "SlidesModel", "value": {"session": 1}}));
    let ids: Vec<Value> =
        model["value"]["slides"].as_array().expect("slides").iter().map(|one| one["id"].clone()).collect();
    let shown = || -> Vec<bool> {
        let page = |id| call(&host, json!({"type": "SlidesPresent", "value": {"session": 1, "slide": id, "click": 0}}));
        ids.iter().map(|id| !page(id)["value"].is_null()).collect()
    };
    let present = |edition: Value| {
        call(&host, json!({"type": "SlidesPresentEdition", "value": {"session": 1, "edition": edition}}))["type"]
            .clone()
    };
    assert_eq!(shown(), [true, true, false, false]);
    assert_eq!(present(json!("internal")), "Done");
    assert_eq!(shown(), [true, false, false, true]);
    assert_eq!(present(json!("press")), "Failed");
    let followed = call(&host, json!({"type": "Follow", "value": {"session": 1}}));
    assert_eq!(followed["value"]["edition"], "internal", "a window that comes later presents it too");
    assert_eq!(present(json!(null)), "Done");
    assert_eq!(shown(), [true, true, false, false]);
}
