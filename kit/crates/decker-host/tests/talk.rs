//! decker Talk through the host, in JSON: a PDF opened to be presented (its pages, notes and
//! links), what the presenter shows, and the ink drawn, as a window that follows sees them.

use crate::place;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

/// A host whose pushes are read from a channel, as JSON.
fn host() -> (Host, Receiver<Value>) {
    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        // The test may have stopped listening.
        let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
    })
    .with_area(place::away());
    (host, received)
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

/// A PDF of a presentation of two slides, written by decker in a folder: the folder and the
/// path of the PDF.
fn a_pdf(host: &Host, received: &Receiver<Value>) -> (tempfile::TempDir, std::path::PathBuf) {
    let place = tempfile::tempdir().expect("a folder to write in");
    let path = place.path().join("talk");
    let made = json!({"type": "CreatePresentation", "value": {"path": path, "title": "Tides", "theme": "Ocean"}});
    assert_eq!(call(host, made), json!({"type": "Done"}));
    let opened = call(host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    let session = opened["value"]["session"].clone();
    next(received, "SlideDelta");
    let add = json!({"type": "SlidesRun", "value": {"session": session, "command": {"type": "AddSlide", "value": {"layout": null}}}});
    call(host, add);
    next(received, "SlideDelta");
    let pdf = place.path().join("tides.pdf");
    let export =
        json!({"type": "SlidesExportPdf", "value": {"session": session, "path": pdf, "choices": {"edition": "all"}}});
    assert_eq!(call(host, export), json!({"type": "Exported", "value": []}));
    call(host, json!({"type": "Close", "value": {"session": session}}));
    (place, pdf)
}

#[test]
fn a_pdf_is_opened_and_its_pages_drawn() {
    let (host, received) = host();
    let (_place, pdf) = a_pdf(&host, &received);
    let opened = call(&host, json!({"type": "Open", "value": {"path": pdf, "author": "Ana"}}));
    assert_eq!(opened["value"]["kind"], "Pdf", "{opened}");
    let session = opened["value"]["session"].clone();

    let talk = call(&host, json!({"type": "PdfTalk", "value": {"session": session}}));
    assert_eq!(talk["type"], "PdfTalk");
    let pages = talk["value"]["layout"]["pages"].as_array().expect("pages").len();
    assert!(pages >= 1);
    assert_eq!(talk["value"]["notes"].as_array().map(Vec::len), Some(pages));
    assert!(talk["value"]["notes_file"].as_str().is_some_and(|file| file.ends_with("tides.notes.md")));

    let page = call(&host, json!({"type": "PdfPage", "value": {"session": session, "page": 0, "part": "Whole"}}));
    assert!(page["value"]["svg"].as_str().is_some_and(|svg| svg.contains("<svg")));
    let half = call(&host, json!({"type": "PdfPage", "value": {"session": session, "page": 0, "part": "Left"}}));
    let (whole, left) =
        (page["value"]["width"].as_f64().unwrap_or(0.0), half["value"]["width"].as_f64().unwrap_or(0.0));
    assert!((whole - 2.0 * left).abs() < 1e-6);
    let none = call(&host, json!({"type": "PdfPage", "value": {"session": session, "page": 99, "part": "Whole"}}));
    assert_eq!(none, json!({"type": "PdfPage", "value": null}));

    // A note written goes into the file beside the PDF, and comes back.
    let note = json!({"type": "PdfSetNote", "value": {"session": session, "page": 0, "text": "Welcome."}});
    assert_eq!(call(&host, note), json!({"type": "Done"}));
    assert!(std::fs::read_to_string(pdf.with_file_name("tides.notes.md")).unwrap().contains("# 1\n\nWelcome."));
    let talk = call(&host, json!({"type": "PdfTalk", "value": {"session": session}}));
    assert_eq!(talk["value"]["notes"][0], "Welcome.");

    assert_eq!(call(&host, json!({"type": "Close", "value": {"session": session}})), json!({"type": "Done"}));
    assert_eq!(call(&host, json!({"type": "PdfTalk", "value": {"session": session}}))["type"], "Failed");
}

#[test]
fn a_window_that_follows_a_pdf_sees_the_page_shown_and_the_ink() {
    let (host, received) = host();
    let (_place, pdf) = a_pdf(&host, &received);
    let opened = call(&host, json!({"type": "Open", "value": {"path": pdf, "author": "Ana"}}));
    let session = opened["value"]["session"].clone();

    let shown = json!({"showing": {"type": "Page", "value": {"page": 1, "part": "Whole"}}, "cover": "Nothing"});
    assert_eq!(
        call(&host, json!({"type": "TalkShow", "value": {"session": session, "presenting": shown}})),
        json!({"type": "Done"})
    );
    assert_eq!(next(&received, "Presenting"), shown);

    let place = json!({"type": "Page", "value": 1});
    let stroke = json!({"tool": "Pen", "color": "#d81b60", "width": 30, "points": [[100, 100, 50], [200, 150, 60]]});
    let start = json!({"place": place, "edit": {"type": "Start", "value": stroke}});
    call(&host, json!({"type": "TalkInk", "value": {"session": session, "change": start}}));
    assert_eq!(next(&received, "Ink"), start);
    let more = json!({"place": place, "edit": {"type": "Extend", "value": [[300, 200, 70]]}});
    call(&host, json!({"type": "TalkInk", "value": {"session": session, "change": more}}));
    let other = json!({"place": {"type": "Page", "value": 0}, "edit": {"type": "Start", "value": stroke}});
    call(&host, json!({"type": "TalkInk", "value": {"session": session, "change": other}}));
    let undo = json!({"place": {"type": "Page", "value": 0}, "edit": {"type": "Undo"}});
    call(&host, json!({"type": "TalkInk", "value": {"session": session, "change": undo}}));

    let followed = call(&host, json!({"type": "Follow", "value": {"session": session}}));
    assert_eq!(followed["value"]["kind"], "Pdf");
    assert!(followed["value"]["path"].as_str().is_some_and(|path| path.ends_with("tides.pdf")));
    assert_eq!(followed["value"]["presenting"], shown);
    let ink = followed["value"]["ink"].as_array().expect("ink").clone();
    assert_eq!(ink.len(), 1, "the page whose only stroke was taken back has none: {ink:?}");
    assert_eq!(ink[0]["place"], place);
    assert_eq!(ink[0]["strokes"][0]["points"].as_array().map(Vec::len), Some(3));

    // A key pressed in the audience's window goes to the presenter's, for a PDF as for a presentation.
    let key = json!({"type": "TalkKey", "value": {"key": "ArrowRight", "released": false, "repeat": false, "ctrl": false, "meta": false, "shift": false, "alt": false}});
    let told = call(&host, json!({"type": "Tell", "value": {"session": session, "request": key}}));
    assert_eq!(told, json!({"type": "Done"}));
    assert_eq!(next(&received, "Window"), key);

    // Closed, what was presented is forgotten.
    call(&host, json!({"type": "Close", "value": {"session": session}}));
    let refused = call(&host, json!({"type": "TalkShow", "value": {"session": session, "presenting": shown}}));
    assert_eq!(refused["type"], "Failed");
}

#[test]
fn a_file_that_is_not_a_pdf_is_refused() {
    let (host, _received) = host();
    let place = tempfile::tempdir().expect("a folder to write in");
    let fake = place.path().join("fake.pdf");
    std::fs::write(&fake, "not a pdf").unwrap();
    let opened = call(&host, json!({"type": "Open", "value": {"path": fake, "author": "Ana"}}));
    assert_eq!(opened["type"], "Failed");
}

/// How many letters the SVG a reply holds has, its layers together.
fn drawn(reply: &Value) -> usize {
    let value = &reply["value"];
    let layers = value["layers"].as_array().into_iter().flatten().filter_map(|layer| layer["pictures"].as_array());
    let of_layers: usize = layers.flatten().filter_map(|picture| picture["svg"].as_str()).map(str::len).sum();
    let of_page = value["svg"].as_str().or(value["page"]["svg"].as_str()).map_or(0, str::len);
    of_layers + of_page
}

/// A photo or a plot is brought down to the size it has in a small view, in every picture a
/// small view asks for; without a width it is whole.
#[test]
fn a_small_view_is_given_small_pictures() {
    let (host, received) = host();
    let place = tempfile::tempdir().expect("a folder to write in");
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let talk = place.path().join("talk");
    std::fs::create_dir(&talk).expect("made");
    for file in ["presentation.toml", "notations.toml", "references.bib"] {
        let sample = crates.join("decker-typeset/tests/samples/talk").join(file);
        std::fs::copy(sample, talk.join(file)).expect("copied");
    }
    std::fs::copy(crates.join("decker/icons/library/128x128@2x.png"), talk.join("tank.png")).expect("copied");
    // The picture of the third slide appears at a click: the slide has layers.
    let file = talk.join("presentation.toml");
    let text = std::fs::read_to_string(&file).expect("read");
    let steps = "radius = 0.1\n\n[[slides.elements.steps]]\nopacity = 0.0\n\n\
                 [[slides.elements.steps]]\nat = 1\nopacity = 1.0\n";
    std::fs::write(&file, text.replace("radius = 0.1\n", steps)).expect("written");

    let opened = call(&host, json!({"type": "Open", "value": {"path": talk, "author": "Ana"}}));
    let session = opened["value"]["session"].clone();
    let slide = next(&received, "SlideDelta")["slides"][2].clone();
    let asked = |kind: &str, width: Option<u32>| {
        // What a call has no use for is left out of it by the host.
        let value = json!({"session": session, "slide": slide, "click": 1, "width": width});
        drawn(&call(&host, json!({"type": kind, "value": value})))
    };
    for kind in ["SlidesPresent", "SlidesLayers"] {
        let (whole, small) = (asked(kind, None), asked(kind, Some(200)));
        assert!(small > 0 && small + 10_000 < whole, "{kind}: {small} letters of {whole}");
    }
    let (whole, small) = (asked("SlidesFitted", Some(4000)), asked("SlidesFitted", Some(200)));
    assert!(small > 0 && small + 10_000 < whole, "thumbnail: {small} letters of {whole}");

    let pdf = place.path().join("talk.pdf");
    let export =
        json!({"type": "SlidesExportPdf", "value": {"session": session, "path": pdf, "choices": {"edition": "all"}}});
    assert_eq!(call(&host, export)["type"], "Exported");
    let opened = call(&host, json!({"type": "Open", "value": {"path": pdf, "author": "Ana"}}));
    let page = |width: Option<u32>| {
        let value = json!({"session": opened["value"]["session"], "page": 2, "part": "Whole", "width": width});
        drawn(&call(&host, json!({"type": "PdfPage", "value": value})))
    };
    let (whole, small) = (page(None), page(Some(200)));
    assert!(small > 0 && small + 10_000 < whole, "PDF: {small} letters of {whole}");
}
