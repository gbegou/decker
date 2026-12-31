//! The calls a script makes (the Python package, `docs/dev/python.md`), as the JSON it
//! sends: the handshake, batches, steps of undo, blocks, settling, Markdown, pictures,
//! measures.

use crate::place;
use std::sync::mpsc::{channel, Receiver};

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

/// A call about session 1.
fn on(host: &Host, kind: &str, fields: Value) -> Value {
    let mut value = json!({"session": 1});
    for (name, field) in fields.as_object().into_iter().flatten() {
        value[name] = field.clone();
    }
    call(host, json!({"type": kind, "value": value}))
}

/// A document in a new folder, opened as session 1.
fn opened(text: &str) -> (Host, Receiver<Value>, tempfile::TempDir) {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join("document.md"), text).expect("the document is written");
    let (host, received) = host();
    let reply = call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    assert_eq!(reply["value"]["session"], 1, "{reply}");
    (host, received, place)
}

/// The source of the document, as the host has it now.
fn source(host: &Host) -> String {
    on(host, "Source", json!({}))["value"].as_str().expect("a source").to_string()
}

/// A command that appends a paragraph after a block.
fn add_paragraph(after: Option<u64>, words: &str) -> Value {
    let style = json!({
        "bold": false, "italic": false, "underline": false, "strike": false, "small_caps": false, "code": false,
        "script": "Normal"
    });
    let run = json!({"kind": {"type": "Run", "value": {"text": words, "style": style}}, "comments": []});
    let kind = json!({"type": "Paragraph", "value": {"text": [run]}});
    let command = json!({"type": "InsertBlock", "value": {"after": after, "kind": kind, "continues": false}});
    json!({"type": "Run", "value": {"session": 1, "command": command, "before": null}})
}

#[test]
fn hello_names_the_protocol_the_program_and_what_it_can_do() {
    let (host, _received) = host();
    let reply = call(&host, json!({"type": "Hello", "value": {"protocol": decker_host::PROTOCOL, "client": "test"}}));
    assert_eq!(reply["type"], "Hello");
    assert_eq!(reply["value"]["protocol"], decker_host::PROTOCOL);
    assert_eq!(reply["value"]["schema"], decker_host::schema_fingerprint());
    let capabilities = reply["value"]["capabilities"].as_array().expect("a list");
    assert!(capabilities.iter().any(|name| name == "batch") && capabilities.iter().any(|name| name == "steps"));
    assert!(reply["value"]["decker"].as_str().is_some_and(|version| !version.is_empty()));
}

#[test]
fn a_client_of_another_protocol_is_refused_with_a_sentence() {
    let (host, _received) = host();
    let reply = call(&host, json!({"type": "Hello", "value": {"protocol": 999, "client": "decker-kit 9.9"}}));
    assert_eq!(reply["type"], "Failed");
    assert!(
        reply["value"].as_str().is_some_and(|why| why.contains("decker-kit 9.9") && why.contains("999")),
        "{reply}"
    );
}

#[test]
fn the_fingerprint_is_fnv_1a_of_the_text_whatever_its_line_ends() {
    // The Python package computes the same number: this one is fixed so that both agree.
    assert_eq!(decker_host::fingerprint(""), "cbf29ce484222325");
    assert_eq!(decker_host::fingerprint("a\n"), decker_host::fingerprint("a\r\n"));
    assert_eq!(decker_host::fingerprint("a"), "af63dc4c8601ec8c");
}

#[test]
fn a_batch_makes_its_calls_in_order_and_stops_at_the_first_failure() {
    let (host, _received, _place) = opened("First.\n");
    let batch = json!({"type": "Batch", "value": {"calls": [
        add_paragraph(Some(1), "Second."),
        // No block 99: the command does not apply, and the batch ends here.
        {"type": "Run", "value": {"session": 1, "command": {"type": "RemoveBlock", "value": {"block": 99}}, "before": null}},
        add_paragraph(Some(1), "Never."),
    ]}});
    let reply = call(&host, batch);
    assert_eq!(reply["type"], "Batch");
    let replies = reply["value"].as_array().expect("a list");
    assert_eq!(replies.len(), 2, "{reply}");
    assert_eq!(replies[0], json!({"type": "Done"}));
    assert_eq!(replies[1]["type"], "Failed");
    assert!(replies[1]["value"].as_str().is_some_and(|why| why.contains("99")), "{reply}");
    // What was done before the failure stays done; what came after was not.
    assert_eq!(source(&host), "First.\n\nSecond.\n");
}

#[test]
fn a_batch_that_goes_through_has_an_answer_for_each_call() {
    let (host, _received, _place) = opened("First.\n");
    let reply = call(
        &host,
        json!({"type": "Batch", "value": {"calls": [add_paragraph(Some(1), "Two."), add_paragraph(Some(1), "One and a half.")]}}),
    );
    assert_eq!(reply["value"], json!([{"type": "Done"}, {"type": "Done"}]));
    assert_eq!(source(&host), "First.\n\nOne and a half.\n\nTwo.\n");
}

#[test]
fn the_commands_of_a_step_are_one_undo_and_a_failed_step_is_taken_back() {
    let (host, _received, _place) = opened("First.\n");
    let undo = || call(&host, json!({"type": "Input", "value": {"session": 1, "input": {"type": "Undo"}}}));

    assert_eq!(on(&host, "BeginStep", json!({"name": "Add two"})), json!({"type": "Done"}));
    call(
        &host,
        json!({"type": "Batch", "value": {"calls": [add_paragraph(Some(1), "Two."), add_paragraph(Some(1), "One and a half.")]}}),
    );
    assert_eq!(on(&host, "EndStep", json!({"keep": true})), json!({"type": "Done"}));
    assert_eq!(source(&host), "First.\n\nOne and a half.\n\nTwo.\n");
    // One undo takes both away.
    undo();
    assert_eq!(source(&host), "First.\n");

    // A step that is not kept leaves the document as it was, with nothing to redo.
    on(&host, "BeginStep", json!({"name": "Mistake"}));
    call(&host, json!({"type": "Batch", "value": {"calls": [add_paragraph(Some(1), "Oops.")]}}));
    assert_eq!(source(&host), "First.\n\nOops.\n");
    on(&host, "EndStep", json!({"keep": false}));
    assert_eq!(source(&host), "First.\n");
    call(&host, json!({"type": "Input", "value": {"session": 1, "input": {"type": "Redo"}}}));
    assert_eq!(source(&host), "First.\n");
}

#[test]
fn only_one_step_is_open_at_a_time_and_ending_none_is_refused() {
    let (host, _received, _place) = opened("First.\n");
    assert_eq!(on(&host, "EndStep", json!({"keep": true}))["type"], "Failed");
    on(&host, "BeginStep", json!({"name": "One"}));
    let again = on(&host, "BeginStep", json!({"name": "Two"}));
    assert!(again["value"].as_str().is_some_and(|why| why.contains("One")), "{again}");
}

#[test]
fn the_blocks_come_with_the_revision_they_are_of() {
    let (host, _received, _place) = opened("# Title\n\nWords.\n");
    let before = on(&host, "Blocks", json!({}));
    assert_eq!(before["type"], "Blocks");
    assert_eq!(before["value"]["blocks"].as_array().map(Vec::len), Some(2));
    assert_eq!(before["value"]["blocks"][0]["kind"]["type"], "Heading");

    call(&host, add_paragraph(Some(2), "More."));
    let after = on(&host, "Blocks", json!({}));
    assert_eq!(after["value"]["blocks"].as_array().map(Vec::len), Some(3));
    assert!(after["value"]["revision"].as_u64() > before["value"]["revision"].as_u64());
}

#[test]
fn the_selection_is_nothing_until_a_person_or_a_script_selects() {
    let (host, _received, _place) = opened("Words.\n");
    assert_eq!(on(&host, "Selection", json!({})), json!({"type": "Selection", "value": {"type": "Nothing"}}));
    let caret = json!({"block": 1, "part": {"type": "Body"}, "offset": 2});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    on(&host, "Input", json!({"input": select}));
    let reply = on(&host, "Selection", json!({}));
    assert_eq!(reply["value"]["type"], "Text");
    assert_eq!(reply["value"]["value"]["focus"]["offset"], 2);
}

#[test]
fn settling_waits_for_the_pages_and_exporting_then_gives_the_document_as_it_is() {
    let (host, _received, place) = opened("# Title\n\nWords.\n");
    // The change is made, and the export asked at once: only the wait makes it the new
    // document that is written.
    call(&host, add_paragraph(Some(2), "Added words."));
    let settled = on(&host, "Settle", json!({}));
    assert_eq!(settled["type"], "Settled");
    assert_eq!(settled["value"]["page_count"], 1);
    assert!(settled["value"]["revision"].as_u64() >= Some(1));
    assert!(settled["value"]["diagnostics"].as_array().is_some());
    let pdf = place.path().join("out.pdf");
    assert_eq!(on(&host, "ExportPdf", json!({"path": pdf})), json!({"type": "Exported", "value": []}));
    assert!(std::fs::read(&pdf).expect("the PDF is there").starts_with(b"%PDF"));
}

#[test]
fn settling_a_session_that_is_not_open_says_so() {
    let (host, _received) = host();
    assert_eq!(on(&host, "Settle", json!({}))["type"], "Failed");
    assert_eq!(on(&host, "Blocks", json!({}))["type"], "Failed");
}

#[test]
fn markdown_is_inserted_as_blocks_with_their_labels_in_one_undo() {
    let (host, _received, _place) = opened("First.\n\nLast.\n");
    let markdown = "## Method\n\nWe ran it twice.\n\n$$\nE = m c^2\n$$ {#eq:mass}\n";
    let reply = on(&host, "InsertMarkdown", json!({"after": 1, "markdown": markdown}));
    assert_eq!(reply["type"], "Inserted", "{reply}");
    let ids = reply["value"].as_array().expect("ids");
    assert_eq!(ids.len(), 3, "{reply}");
    let text = source(&host);
    assert!(text.starts_with("First.\n\n## Method\n\nWe ran it twice.\n\n$$"), "{text}");
    assert!(text.contains("{#eq:mass}") && text.ends_with("Last.\n"), "{text}");

    call(&host, json!({"type": "Input", "value": {"session": 1, "input": {"type": "Undo"}}}));
    assert_eq!(source(&host), "First.\n\nLast.\n");
}

#[test]
fn markdown_after_a_block_that_is_not_there_changes_nothing() {
    let (host, _received, _place) = opened("First.\n");
    let reply = on(&host, "InsertMarkdown", json!({"after": 77, "markdown": "Words.\n"}));
    assert_eq!(reply["type"], "Failed");
    assert_eq!(source(&host), "First.\n");
}

#[test]
fn a_page_comes_as_a_png_and_a_page_that_is_not_there_is_refused() {
    let (host, _received, _place) = opened("Words.\n");
    on(&host, "Settle", json!({}));
    let reply = on(&host, "PagePng", json!({"page": 0, "pixels": 1.0}));
    assert_eq!(reply["type"], "Png", "{reply}");
    // The first bytes of a PNG file, in base64.
    assert!(reply["value"].as_str().is_some_and(|data| data.starts_with("iVBORw0KGgo")));
    assert_eq!(on(&host, "PagePng", json!({"page": 5, "pixels": 1.0}))["type"], "Failed");
}

#[test]
fn the_measures_are_those_of_the_layout() {
    let (host, _received, _place) = opened("Words.\n");
    let reply = on(&host, "Measures", json!({}));
    assert_eq!(reply["type"], "Measures");
    let measures = &reply["value"];
    assert!((measures["page_width"].as_f64().expect("a width") - 595.28).abs() < 1.0, "{measures}");
    let (text, column) =
        (measures["text_width"].as_f64().expect("a width"), measures["column_width"].as_f64().expect("a width"));
    assert!(text > 300.0 && text < 595.0 && column <= text, "{measures}");
    assert_eq!(measures["columns"], 1);
    assert!(measures["size"].as_f64().is_some_and(|size| size > 6.0 && size < 20.0));
}

#[test]
fn a_slide_comes_as_a_png_and_a_presentation_settles() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let (host, _received) = host();
    let path = place.path().join("talk");
    call(&host, json!({"type": "CreatePresentation", "value": {"path": path, "title": "Tides", "theme": "Ocean"}}));
    call(&host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    let settled = on(&host, "Settle", json!({}));
    assert_eq!(settled["type"], "Settled", "{settled}");
    assert_eq!(settled["value"]["page_count"], 1);
    let model = on(&host, "SlidesModel", json!({}));
    let slide = model["value"]["slides"][0]["id"].clone();
    let reply = on(&host, "SlidesPng", json!({"slide": slide, "click": 0, "pixels": 0.5}));
    assert_eq!(reply["type"], "Png", "{reply}");
    assert!(reply["value"].as_str().is_some_and(|data| data.starts_with("iVBORw0KGgo")));
    // Steps work on a presentation too (macros need them); `Blocks` is still for documents.
    assert_eq!(on(&host, "BeginStep", json!({"name": "x"}))["type"], "Done");
    assert_eq!(on(&host, "EndStep", json!({"keep": false}))["type"], "Done");
    let blocks = on(&host, "Blocks", json!({}));
    assert_eq!(blocks["type"], "Failed", "{blocks}");
}

#[test]
fn an_element_is_read_and_changed_by_the_fields_of_the_file() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let (host, _received) = host();
    let path = place.path().join("talk");
    call(&host, json!({"type": "CreatePresentation", "value": {"path": path, "title": "Tides", "theme": "Ocean"}}));
    call(&host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    let model = on(&host, "SlidesModel", json!({}));
    let of = json!({"type": "Element", "value": model["value"]["slides"][0]["elements"][0]["id"]});
    let words = json!([{"text": "**Tides** of $x$"}]);
    let done = on(&host, "ChangeSlideFields", json!({"of": of, "set": {"paragraphs": words, "rotation": 5}}));
    assert_eq!(done["type"], "Done", "{done}");
    let fields = || on(&host, "SlideFields", json!({"of": of}))["value"].clone();
    assert_eq!((&fields()["paragraphs"], &fields()["rotation"]), (&words, &json!(5.0)));
    // `null` is the usual value, and a wrong name is refused with what was wrong.
    on(&host, "ChangeSlideFields", json!({"of": of, "set": {"rotation": null}}));
    assert!(fields().get("rotation").is_none());
    let refused = on(&host, "ChangeSlideFields", json!({"of": of, "set": {"nonsense": 1}}));
    assert!(refused["value"].as_str().is_some_and(|why| why.contains("nonsense")), "{refused}");
    let gone = on(&host, "SlideFields", json!({"of": {"type": "Slide", "value": 9999}}));
    assert_eq!(gone["type"], "Failed", "{gone}");
    // The sizes a figure has to fit are those of the slide.
    let measures = on(&host, "Measures", json!({}));
    let width = |name: &str| measures["value"][name].as_f64().unwrap_or_default();
    assert!(width("text_width") > 100.0 && width("text_width") < width("page_width"), "{measures}");
}

#[test]
fn a_picture_is_put_under_its_name_and_a_second_one_replaces_it() {
    use base64::Engine as _;
    let (host, _received, place) = opened("Words.\n");
    let svg = |color: &str| {
        let drawing = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="{color}"/></svg>"#
        );
        base64::engine::general_purpose::STANDARD.encode(drawing)
    };
    let first = on(&host, "PutPicture", json!({"name": "decay.svg", "data": svg("red")}));
    assert_eq!(first, json!({"type": "Path", "value": "figures/decay.svg"}));
    let second = on(&host, "PutPicture", json!({"name": "decay.svg", "data": svg("blue")}));
    assert_eq!(second, json!({"type": "Path", "value": "figures/decay.svg"}));
    // One file, with the second drawing in it.
    let files: Vec<_> = std::fs::read_dir(place.path().join("figures")).expect("a folder").flatten().collect();
    assert_eq!(files.len(), 1);
    assert!(std::fs::read_to_string(files[0].path()).expect("a file").contains("blue"));
    // Not a picture: refused, and nothing written.
    assert_eq!(on(&host, "PutPicture", json!({"name": "notes.txt", "data": svg("red")}))["type"], "Failed");
}

#[test]
fn blocks_given_whole_are_inserted_with_their_labels_in_one_undo() {
    let (host, _received, _place) = opened("First.\n");
    let first = on(&host, "Blocks", json!({}))["value"]["blocks"][0].clone();
    let mut equation = first.clone();
    equation["kind"] = json!({"type": "Equation", "value": {"source": "a^2 + b^2", "numbered": true}});
    equation["attrs"]["label"] = json!("eq:pythagoras");
    let reply = on(&host, "InsertBlocks", json!({"after": 1, "blocks": [equation]}));
    assert_eq!(reply["type"], "Inserted", "{reply}");
    let text = source(&host);
    assert!(text.contains("a^2 + b^2") && text.contains("{#eq:pythagoras}"), "{text}");
    call(&host, json!({"type": "Input", "value": {"session": 1, "input": {"type": "Undo"}}}));
    assert_eq!(source(&host), "First.\n");
}
