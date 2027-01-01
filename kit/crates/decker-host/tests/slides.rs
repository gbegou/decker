//! A presentation through the host, in JSON: the calls a window of slides makes, the
//! replies and the pushes it receives.

use crate::place;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use decker_host::{Call, Host, Push, SessionId};
use decker_slides::Presentation;
use decker_text::Text;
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

/// The presentation of a session, as JSON.
fn model(host: &Host, session: u64) -> Value {
    let reply = call(host, json!({"type": "SlidesModel", "value": {"session": session}}));
    assert_eq!(reply["type"], "SlidesModel");
    reply["value"].clone()
}

/// A new presentation in a folder, opened: the host, its pushes, the folder and the
/// session's number.
fn opened() -> (Host, Receiver<Value>, tempfile::TempDir, u64) {
    let place = tempfile::tempdir().expect("a folder to write in");
    let (host, received) = host();
    let path = place.path().join("talk");
    let made =
        call(&host, json!({"type": "CreatePresentation", "value": {"path": path, "title": "Tides", "theme": "Ocean"}}));
    assert_eq!(made, json!({"type": "Done"}));
    let opened = call(&host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(opened["value"]["kind"], "Presentation");
    assert_eq!(opened["value"]["recovery"], false);
    let session = opened["value"]["session"].as_u64().expect("a number");
    (host, received, place, session)
}

#[test]
fn a_window_opens_a_presentation_types_a_title_undoes_and_saves_all_in_json() {
    let (host, received, place, session) = opened();
    let delta = next(&received, "SlideDelta");
    assert_eq!((delta["revision"].as_u64(), delta["pages"].as_array().map(Vec::len)), (Some(0), Some(1)));
    let slide = delta["slides"][0].clone();
    assert_eq!(delta["pages"][0]["slide"], slide);
    assert_eq!(delta["shown"]["slide"], slide);
    assert!(delta["pages"][0]["page"]["svg"].as_str().is_some_and(|svg| svg.starts_with("<svg")));

    // The caret is put at the end of the title; the canvas hears what to draw.
    let title = model(&host, session)["slides"][0]["elements"][0]["id"].clone();
    let caret = json!({"element": title, "part": {"type": "Paragraph", "value": 0}, "offset": 5});
    let selection = json!({"type": "Text", "value": {"from": caret, "to": caret}});
    let selected = call(&host, json!({"type": "SlidesSelect", "value": {"session": session, "selection": selection}}));
    assert_eq!(selected, json!({"type": "Done"}));
    let shown = next(&received, "SlideShown");
    assert_eq!(shown["selection"], selection);
    // Where to draw the caret, from the letters on the page.
    assert!(shown["text"]["caret"]["x"].as_f64().is_some_and(|x| x > 0.0), "{shown}");

    // A key in the text: answered by what to draw, the caret one place to the left.
    let left = json!({"type": "Key", "value": {"key": "Left", "extend": false, "word": false}});
    call(&host, json!({"type": "SlidesInput", "value": {"session": session, "input": left}}));
    assert_eq!(next(&received, "SlideShown")["selection"]["value"]["to"]["offset"], 4);
    let right = json!({"type": "Key", "value": {"key": "LineEnd", "extend": false, "word": false}});
    call(&host, json!({"type": "SlidesInput", "value": {"session": session, "input": right}}));
    assert_eq!(next(&received, "SlideShown")["selection"]["value"]["to"]["offset"], 5);

    let typed = json!({"type": "Insert", "value": Text::plain(" rise")});
    call(&host, json!({"type": "SlidesRun", "value": {"session": session, "command": typed}}));
    let delta = next(&received, "SlideDelta");
    assert_eq!((delta["revision"].as_u64(), delta["undo"].as_str()), (Some(1), Some("Typing")));
    assert_eq!(delta["shown"]["selection"]["value"]["to"]["offset"], 10);

    call(&host, json!({"type": "SlidesUndo", "value": {"session": session}}));
    assert_eq!(next(&received, "SlideDelta")["redo"], "Typing");
    call(&host, json!({"type": "SlidesRedo", "value": {"session": session}}));
    next(&received, "SlideDelta");

    call(&host, json!({"type": "Save", "value": {"session": session}}));
    next(&received, "Saved");
    let source = call(&host, json!({"type": "Source", "value": {"session": session}}));
    let file = std::fs::read_to_string(place.path().join("talk/presentation.toml")).expect("the file");
    assert_eq!(source["value"], file);
    assert!(file.contains("Tides rise"));
    assert_eq!(call(&host, json!({"type": "Close", "value": {"session": session}})), json!({"type": "Done"}));
    assert_eq!(call(&host, json!({"type": "SlidesUndo", "value": {"session": session}}))["type"], "Failed");
}

#[test]
fn a_presentation_and_its_rectangles_come_back_from_json_exactly() {
    let (host, received, _place, session) = opened();
    next(&received, "SlideDelta");
    let mut sent = model(&host, session);
    let shown = sent.as_object_mut().and_then(|model| model.remove("shown")).expect("the slides of each edition");
    let read: Presentation = serde_json::from_value(sent.clone()).expect("a presentation");
    assert_eq!(serde_json::to_value(&read).expect("JSON"), sent);
    assert_eq!(serde_json::to_value(read.shown()).expect("JSON"), shown);

    // An element dragged to where its frame says it is: nothing moves, to the bit.
    let delta = {
        let slide = sent["slides"][0]["id"].clone();
        let shown =
            json!({"type": "Elements", "value": {"container": {"type": "Slide", "value": slide}, "elements": []}});
        call(&host, json!({"type": "SlidesSelect", "value": {"session": session, "selection": shown}}));
        next(&received, "SlideShown")
    };
    let frame = &delta["frames"][0];
    let place = json!({"type": "Place", "value": [[frame["element"], frame["rect"]]]});
    call(&host, json!({"type": "SlidesRun", "value": {"session": session, "command": place}}));
    next(&received, "SlideDelta");
    assert_eq!(model(&host, session)["slides"][0]["elements"][0]["attrs"]["rect"], frame["rect"]);
}

#[test]
fn a_slide_is_copied_presented_at_a_click_and_exported_as_pdf() {
    let (host, received, place, session) = opened();
    let delta = next(&received, "SlideDelta");
    let slide = delta["slides"][0].clone();

    let sorter = json!({"type": "Slides", "value": [slide]});
    call(&host, json!({"type": "SlidesSelect", "value": {"session": session, "selection": sorter}}));
    let copied = call(&host, json!({"type": "SlidesCopy", "value": {"session": session}}));
    assert_eq!((copied["type"].as_str(), copied["value"]["plain"].as_str()), (Some("SlidesCopied"), Some("Tides")));
    let paste = json!({"type": "Paste", "value": copied["value"]["clipboard"]});
    call(&host, json!({"type": "SlidesRun", "value": {"session": session, "command": paste}}));
    assert_eq!(next(&received, "SlideDelta")["slides"].as_array().map(Vec::len), Some(2));

    let page = call(&host, json!({"type": "SlidesPresent", "value": {"session": session, "slide": slide, "click": 0}}));
    assert_eq!(page["type"], "SlidesPage");
    assert_eq!(page["value"]["slide"], slide);
    let none = call(&host, json!({"type": "SlidesPresent", "value": {"session": session, "slide": 999, "click": 0}}));
    assert_eq!(none, json!({"type": "SlidesPage", "value": null}));

    let pdf = place.path().join("talk.pdf");
    let export = json!({"type": "SlidesExportPdf", "value": {"session": session, "path": pdf, "pages": "Clicks"}});
    assert_eq!(call(&host, export), json!({"type": "Exported", "value": []}));
    assert!(std::fs::read(&pdf).expect("written").starts_with(b"%PDF"));

    let check = json!({"type": "PdfCheck", "value": {"session": session, "choices": {"metadata": {"title": ""}, "standard": "ua-1"}}});
    assert_eq!(call(&host, check)["value"]["problems"][0]["code"], "pdf.title");
}

#[test]
fn the_moment_presented_is_kept_and_pushed_for_the_audience() {
    let (host, received, _place, session) = opened();
    let slide = next(&received, "SlideDelta")["slides"][0].clone();
    // Before the presenter shows anything, a window that follows learns there is nothing yet.
    let before = call(&host, json!({"type": "Follow", "value": {"session": session}}));
    assert_eq!(before["type"], "Followed");
    assert_eq!(before["value"]["kind"], "Presentation");
    assert_eq!(before["value"]["presenting"], Value::Null);

    let moment = json!({"showing": {"type": "Slide", "value": {"slide": slide, "click": 1}}, "cover": "Nothing"});
    let shown = call(&host, json!({"type": "TalkShow", "value": {"session": session, "presenting": moment}}));
    assert_eq!(shown, json!({"type": "Done"}));
    assert_eq!(next(&received, "Presenting"), moment);
    let now = call(&host, json!({"type": "Follow", "value": {"session": session}}));
    assert_eq!(now["value"]["presenting"], moment);
    // Where the speaker points goes with the moment.
    let showing = json!({"type": "Slide", "value": {"slide": slide, "click": 1}});
    let pointed = json!({"showing": showing, "cover": "White", "pointer": {"x": 250, "y": 900}});
    call(&host, json!({"type": "TalkShow", "value": {"session": session, "presenting": pointed}}));
    assert_eq!(next(&received, "Presenting"), pointed);

    let unknown = call(&host, json!({"type": "Follow", "value": {"session": 999}}));
    assert_eq!(unknown["type"], "Failed");
}

#[test]
fn a_new_presentation_is_refused_where_there_is_one() {
    let (host, _received, place, _session) = opened();
    let path = place.path().join("talk");
    let again = call(&host, json!({"type": "CreatePresentation", "value": {"path": path, "title": "B", "theme": "C"}}));
    assert_eq!(again["type"], "Failed");
    // A document opened beside it says it is one.
    let document = place.path().join("paper");
    call(&host, json!({"type": "Create", "value": {"path": document, "title": "Paper"}}));
    let opened = call(&host, json!({"type": "Open", "value": {"path": document, "author": "Ana"}}));
    assert_eq!(opened["value"]["kind"], "Document");
}

#[test]
fn a_presentation_is_exported_as_powerpoint_and_imported_back_as_a_new_one() {
    let (host, received, place, session) = opened();
    next(&received, "SlideDelta");
    let pptx = place.path().join("talk.pptx");
    let export = json!({"type": "Export", "value": {"session": session, "format": "PowerPoint", "path": pptx}});
    assert_eq!(call(&host, export)["type"], "Exported");
    assert!(std::fs::read(&pptx).expect("written").starts_with(b"PK"));
    // Another format is refused for a presentation.
    let latex = place.path().join("latex");
    let export = json!({"type": "Export", "value": {"session": session, "format": "Latex", "path": latex}});
    assert_eq!(call(&host, export)["type"], "Failed");

    let back = place.path().join("back");
    let import = json!({"type": "Import", "value": {"source": pptx, "path": back}});
    assert_eq!(call(&host, import)["type"], "Imported");
    let opened = call(&host, json!({"type": "Open", "value": {"path": back, "author": "Ana"}}));
    assert_eq!(opened["value"]["kind"], "Presentation");
}

#[test]
fn slides_saved_as_drawings_hold_no_word_of_the_camera_when_they_are_anonymous() {
    const CAMERA: &str = "Owner Barnabe Kerleo";
    // Three times the letters, for the three ways they can be cut in base64.
    let coded = [&CAMERA[..18], &CAMERA[1..19], &CAMERA[2..20]].map(|part| STANDARD.encode(part));
    for anonymous in [false, true] {
        let place = tempfile::tempdir().expect("a folder");
        let folder = place.path().join("talk");
        std::fs::create_dir_all(&folder).expect("a folder");
        let file = if anonymous { "[file]\nanonymous = true\n" } else { "" };
        let slide = "[[slides]]\n[[slides.elements]]\ntype = \"picture\"\nsource = \"wave.jpg\"\nrect = [0, 0, 4, 3]\n";
        std::fs::write(folder.join("presentation.toml"), format!("title = \"T\"\n{file}{slide}")).expect("written");
        let mut jpeg = include_bytes!("../../decker-typeset/tests/damaged/wave.jpg").to_vec();
        jpeg.splice(2..2, [&[0xFF, 0xFE, 0, 22], CAMERA.as_bytes()].concat());
        std::fs::write(folder.join("wave.jpg"), jpeg).expect("written");

        let (host, received) = host();
        let opened = call(&host, json!({"type": "Open", "value": {"path": folder, "author": "Ana"}}));
        next(&received, "SlideDelta");
        let to = place.path().join("drawings");
        let export = json!({"type": "Export", "value":
            {"session": opened["value"]["session"], "format": "Svg", "path": to}});
        let said = call(&host, export);
        let drawing = std::fs::read_to_string(to.join("slide-01.svg")).expect("a drawing");
        assert!(drawing.contains("data:image/jpeg"), "the photograph is on the slide");
        assert_eq!(coded.iter().any(|part| drawing.contains(part)), !anonymous);
        let codes: Vec<&str> =
            said["value"].as_array().expect("a list").iter().filter_map(|one| one["code"].as_str()).collect();
        assert_eq!(codes, if anonymous { vec!["export.anonymous"] } else { Vec::new() }, "{said}");
    }
}

#[test]
fn a_picture_sent_as_bytes_is_written_into_the_folder_of_the_presentation() {
    let (host, received, place, session) = opened();
    next(&received, "SlideDelta");
    // "PNG!" in base64.
    let sent =
        json!({"type": "AddPictureData", "value": {"session": session, "name": "../wave.png", "data": "UE5HIQ=="}});
    assert_eq!(call(&host, sent), json!({"type": "Path", "value": "figures/wave.png"}));
    assert_eq!(std::fs::read(place.path().join("talk/figures/wave.png")).expect("the copy"), b"PNG!");
    let broken = json!({"type": "AddPictureData", "value": {"session": session, "name": "a.png", "data": "%%"}});
    assert_eq!(call(&host, broken)["type"], "Failed");
}

#[test]
fn only_the_files_inside_the_folder_of_a_presentation_are_given_to_a_page() {
    let (host, received, place, session) = opened();
    next(&received, "SlideDelta");
    let clips = place.path().join("talk/clips");
    std::fs::create_dir_all(&clips).expect("a folder");
    std::fs::write(clips.join("tide.webm"), b"clip").expect("written");
    std::fs::write(place.path().join("secret.txt"), b"no").expect("written");

    let session = SessionId(u32::try_from(session).expect("small"));
    let found = host.presentation_file(session, "clips/tide.webm").expect("inside");
    assert_eq!(std::fs::read(found).expect("read"), b"clip");
    assert_eq!(host.presentation_file(session, "../secret.txt"), None);
    assert_eq!(host.presentation_file(session, &place.path().join("secret.txt").display().to_string()), None);
    assert_eq!(host.presentation_file(session, "clips"), None, "a folder is not a file");
    assert_eq!(host.presentation_file(session, "clips/none.webm"), None);
    assert_eq!(host.presentation_file(SessionId(999), "clips/tide.webm"), None);
}

#[test]
fn words_are_found_in_a_presentation_and_replaced_all_at_once() {
    let (host, _received, _place, session) = opened();
    let find = json!({"type": "Find", "value": {"session": session, "query": {
        "words": "tides", "match_case": false, "whole_words": true}}});
    let reply = call(&host, find.clone());
    assert_eq!(reply["type"], "FoundInSlides");
    let found = reply["value"].as_array().expect("the finds").len();
    assert!(found >= 1, "the title of the first slide");
    assert_eq!((&reply["value"][0]["start"], &reply["value"][0]["end"]), (&json!(0), &json!(5)));

    let query = json!({"words": "Tides", "match_case": true, "whole_words": false});
    let command = json!({"type": "ReplaceAll", "value": {"query": query, "with": "Waves"}});
    let run = json!({"type": "SlidesRun", "value": {"session": session, "command": command}});
    assert_eq!(call(&host, run), json!({"type": "Done"}));
    assert_eq!(call(&host, find)["value"], json!([]));
    assert!(model(&host, session)["slides"][0].to_string().contains("Waves"));
}

#[test]
fn a_version_of_a_presentation_is_saved_and_restored() {
    let (host, _received, _place, session) = opened();
    let signer = json!({"name": "Ana", "email": ""});
    let save = |note: &str| {
        let value = json!({"session": session, "note": note, "signer": signer});
        call(&host, json!({"type": "SaveVersion", "value": value}))
    };
    let first = save("As sent");
    assert_eq!(first["type"], "Versions", "{first}");
    let version = first["value"]["versions"][0]["id"].clone();
    let text = |host: &Host| call(host, json!({"type": "Source", "value": {"session": session}}))["value"].to_string();
    let before = text(&host);

    let query = json!({"words": "Tides", "match_case": true, "whole_words": false});
    let command = json!({"type": "ReplaceAll", "value": {"query": query, "with": "Waves"}});
    call(&host, json!({"type": "SlidesRun", "value": {"session": session, "command": command}}));
    assert_ne!(text(&host), before);
    let value = json!({"session": session, "version": version, "signer": signer});
    let list = call(&host, json!({"type": "RestoreVersion", "value": value}));
    assert_eq!(list["type"], "Versions", "{list}");
    // The state before was kept as a version too: "As sent", what was changed, what was restored.
    assert_eq!(list["value"]["versions"].as_array().map(Vec::len), Some(3));
    assert_eq!(text(&host), before);
}

#[test]
fn every_export_says_which_slides_were_left_out() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let path = place.path().join("talk");
    std::fs::create_dir(&path).expect("made");
    let deck = "width = 960.0\nheight = 540.0\n[[slides]]\n[[slides]]\nonly = [\"draft\"]\n";
    std::fs::write(path.join("presentation.toml"), deck).expect("written");
    let (host, _received) = host();
    let session = &call(&host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}))["value"]["session"];
    for (format, name) in [("PowerPoint", "a.pptx"), ("Svg", "svg"), ("Png", "png"), ("TypstProject", "typst")] {
        let asked = json!({"session": session, "format": format, "path": place.path().join(name)});
        let reply = call(&host, json!({"type": "Export", "value": asked}));
        assert!(reply.to_string().contains("One draft slide was left out."), "{format}: {reply}");
    }
}
