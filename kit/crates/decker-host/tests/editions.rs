//! The editions of a presentation: the pages of its PDFs, and the edition that is presented. What a file must not have is
//! looked for in `ways_out.rs`.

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
fn a_pdf_of_an_edition_has_its_slides_and_an_edition_that_is_not_there_is_said() {
    let (place, host) = opened();
    let pages = |of: &str, edition: Option<&str>| {
        let path = place.path().join("out.pdf");
        let choices = json!({"edition": edition});
        let asked = json!({"session": 1, "path": path, "pages": of, "choices": choices});
        let reply = call(&host, json!({"type": "SlidesExportPdf", "value": asked}));
        if reply["type"] == "Failed" {
            return Err(reply["value"].as_str().unwrap_or_default().to_string());
        }
        let pdf = String::from_utf8_lossy(&std::fs::read(path).expect("written")).into_owned();
        assert!(matches!(edition, Some("internal" | "all")) || !pdf.contains("WHISPER"), "{of} {edition:?}");
        Ok(pdf.matches("/Type /Page\n").count())
    };
    let each = |edition| ["Clicks", "Slides", "Notes"].map(|of| pages(of, edition).expect("a PDF"));
    // By itself: the talk a page a click and with notes, else the handout.
    assert_eq!(each(None), [2, 1, 2]);
    assert_eq!(each(Some("talk")), [2, 2, 2]);
    assert_eq!(each(Some("client")), [1, 1, 1]);
    assert_eq!(each(Some("internal")), [2, 2, 2]);
    let said = pages("Slides", Some("press")).expect_err("no such edition");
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

#[test]
fn an_edition_of_a_presentation_prints_its_own_values() {
    let place = tempfile::tempdir().expect("a folder");
    let write = |name: &str, text: &str| std::fs::write(place.path().join(name), text).expect("written");
    let deck = "format = 7\n[editions.b]\nvalues = \"values-B.toml\"\n[editions.gone]\nvalues = \"values-C.toml\"\n\
                [[slides]]\n[[slides.elements]]\ntype = \"text\"\nrect = [60, 30, 840, 80]\n\
                paragraphs = [{ text = \"It is $val.depth$.\" }]\n";
    write("presentation.toml", deck);
    write("values.toml", "[values]\ndepth = 1111\n");
    write("values-B.toml", "[values]\ndepth = 2222\n");
    let host = Host::new(|_| {}).with_area(place::away());
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    call(&host, json!({"type": "Settle", "value": {"session": 1}}));

    // In a file, by the edition.
    let printed = |edition: Option<&str>| {
        let out = tempfile::tempdir().expect("a folder");
        let to = out.path().join("project");
        let asked = json!({"session": 1, "format": "TypstProject", "path": to, "edition": edition});
        let reply = call(&host, json!({"type": "Export", "value": asked}));
        assert_eq!(reply["type"], "Exported", "{reply}");
        let files = std::fs::read_dir(&to).expect("a project").flatten();
        let text: String = files.filter_map(|file| std::fs::read_to_string(file.path()).ok()).collect();
        (text.contains("1111"), text.contains("2222"))
    };
    assert_eq!((printed(None), printed(Some("b"))), ((true, false), (false, true)));

    // In a PDF, by the edition or by the file a person chooses.
    let path = place.path().join("out.pdf");
    let pdf = |choices: Value| {
        let asked = json!({"session": 1, "path": path, "choices": choices});
        call(&host, json!({"type": "SlidesExportPdf", "value": asked}))
    };
    assert_eq!(pdf(json!({"values": "values-B.toml"}))["type"], "Exported");
    let said = pdf(json!({"edition": "gone"}));
    assert_eq!(said["value"], "values-C.toml is not in the document folder.");
    let check = call(&host, json!({"type": "PdfCheck", "value": {"session": 1, "choices": {}}}));
    assert_eq!(check["value"]["value_files"], json!(["values.toml", "values-B.toml"]));
    // The names of the files are in the language of the presentation.
    assert_eq!(check["value"]["edition_names"]["all"], "Every slide");

    // On the screen, in every window.
    let model = call(&host, json!({"type": "SlidesModel", "value": {"session": 1}}));
    let slide = &model["value"]["slides"][0]["id"];
    let page = || call(&host, json!({"type": "SlidesPresent", "value": {"session": 1, "slide": slide, "click": 0}}));
    let present = |edition: Value| {
        call(&host, json!({"type": "SlidesPresentEdition", "value": {"session": 1, "edition": edition}}))
    };
    let talk = page();
    assert_eq!(present(json!("b"))["type"], "Done");
    assert_ne!(page()["value"]["page"]["svg"], talk["value"]["page"]["svg"]);
    assert_eq!(present(json!("gone"))["type"], "Failed");
    assert_eq!(present(Value::Null)["type"], "Done");
    assert_eq!(page()["value"]["page"]["svg"], talk["value"]["page"]["svg"]);
}

#[test]
fn a_pdf_says_what_its_edition_leaves_out() {
    let place = tempfile::tempdir().expect("a folder");
    let text = "1.  Why?\n\n    ::: {.solution}\n    So.\n    :::\n";
    std::fs::write(place.path().join("document.md"), text).expect("written");
    let host = Host::new(|_| {}).with_area(place::away());
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    let said = |choices: Value| {
        let asked = json!({"session": 1, "path": place.path().join("out.pdf"), "choices": choices});
        call(&host, json!({"type": "ExportPdf", "value": asked}))["value"][0]["message"].clone()
    };
    assert_eq!(said(json!({})), "One solution was left out.");
    assert_eq!(said(json!({"edition": "all"})), Value::Null);
}
