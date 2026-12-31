//! A thesis, the way decker Write works with one: opened, all its pages typeset, exported as PDF.
//!
//! The other tests have papers. A thesis has what a paper has not, all at once: chapters that
//! start a page, a table of contents, notes kept for the end, pages printed on both sides. Each
//! was right alone, and a document with chapters and a table of contents was refused whole.

use crate::place;
use std::sync::mpsc::channel;
use std::time::Duration;

use decker_corpus::long::{Filling, Long};
use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

/// The layout of a thesis, as the panel of the document writes it.
const LAYOUT: &str = "
[layout.page]
two_sided = true

[layout.headings]
chapters = true

[layout.numbering]
equations_by_section = true
figures_by_section = true
roman_front_matter = true

[layout.notes]
endnotes = true
";

#[test]
fn a_thesis_is_opened_and_exported_as_pdf_with_nothing_set_aside() {
    let place = tempfile::tempdir().expect("a folder");
    let long = Long { filling: Filling::Thesis, pages: 12 };
    long.write_to(place.path()).expect("written");
    // The layout goes before the end of the header.
    let text = long.document().replacen("name = \"Ana Le Gall\"\n", &format!("name = \"Ana Le Gall\"\n{LAYOUT}"), 1);
    std::fs::write(place.path().join("document.md"), text).expect("written");

    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
    })
    .with_area(place::away());
    let call = |call: Value| -> Value {
        let call: Call = serde_json::from_value(call).expect("a call the host knows");
        serde_json::to_value(host.call(call)).expect("a reply is JSON")
    };
    let opened = call(json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    assert_eq!(opened["type"], "Opened", "{opened}");
    let pdf = place.path().join("thesis.pdf");
    let done = call(json!({"type": "ExportPdf", "value": {"session": 1, "path": pdf}}));
    assert_eq!(done["type"], "Exported", "{done}");
    assert!(std::fs::read(&pdf).expect("the PDF").starts_with(b"%PDF"));

    // The pages of the window: all of them, and nothing to say about any block.
    let (mut pages, mut said) = (0, Vec::new());
    while let Ok(push) = received.recv_timeout(Duration::from_secs(5)) {
        if push["event"]["type"] == "Delta" {
            pages = push["event"]["value"]["page_count"].as_u64().expect("a number");
            said = push["event"]["value"]["diagnostics"].as_array().expect("a list").clone();
        }
    }
    // The title and the contents, three chapters, the entries and the notes.
    assert!(pages > 12, "{pages} pages");
    assert!(said.is_empty(), "{said:#?}");
}
