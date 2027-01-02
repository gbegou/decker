//! A window shows pictures made for its size; a PDF, which is also what is printed, holds the pictures as they are in
//! the folder. Each test first sees a small picture on the screen, so that a kept small one would be caught.

use crate::place::{call, next, open, Place};

use std::path::Path;

use decker_host::Host;
use serde_json::{json, Value};

/// How many pixels wide the picture of these tests is.
const WIDTH: usize = 256;

/// Copies a picture of [`WIDTH`] pixels into a folder, as `plot.png`.
fn put_plot(folder: &Path) {
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker/icons/library/128x128@2x.png");
    std::fs::copy(icon, folder.join("plot.png")).expect("copied");
}

/// How many letters the first picture of an SVG takes; `None` when it has none.
fn picture(page: &Value) -> Option<usize> {
    let data = page["svg"].as_str()?.split_once("base64,")?.1;
    data.find('"')
}

/// The widths of the pictures in a PDF, in pixels. What says it is always readable in the file, packed or not.
fn widths_in(pdf: &Path) -> Vec<usize> {
    let bytes = std::fs::read(pdf).expect("the PDF is there");
    let text = String::from_utf8_lossy(&bytes);
    let after = text.split("/Width ").skip(1);
    after.filter_map(|rest| rest.split(|letter: char| !letter.is_ascii_digit()).next()?.parse().ok()).collect()
}

/// Exports a PDF and checks that the picture in it is whole.
fn assert_whole(host: &Host, kind: &str, session: u64, pdf: &Path) {
    let value = json!({"session": session, "path": pdf, "choices": {"edition": "all"}});
    let reply = call(host, json!({"type": kind, "value": value}));
    assert_eq!(reply["type"], "Exported", "{reply}");
    let widths = widths_in(pdf);
    assert!(!widths.is_empty() && widths.iter().all(|width| *width == WIDTH), "{widths:?}");
}

#[test]
fn the_pdf_of_a_document_has_the_picture_of_the_folder() {
    let place = Place::new();
    let (host, received) = place.host();
    let folder = place.path("paper");
    std::fs::create_dir(&folder).expect("made");
    put_plot(&folder);
    std::fs::write(folder.join("document.md"), "![A plot](plot.png){width=80%}\n").expect("written");
    let session = open(&host, &folder);
    let whole = picture(&next(&received, "Delta")["pages"][0]).expect("on the page");
    call(&host, json!({"type": "Look", "value": {"session": session, "first": 0, "last": 0, "scale": 0.125}}));
    let shown = picture(&next(&received, "Pages")[0]).expect("still there");
    assert!(shown * 2 < whole, "the window has {shown} letters of {whole}");
    assert_whole(&host, "ExportPdf", session, &place.path("paper.pdf"));
}

#[test]
fn the_pdf_of_a_presentation_has_the_picture_of_the_folder() {
    let place = Place::new();
    let (host, received) = place.host();
    let folder = place.path("talk");
    let made = json!({"type": "CreatePresentation", "value": {"path": folder, "title": "Tides", "theme": "Ocean"}});
    assert_eq!(call(&host, made), json!({"type": "Done"}));
    put_plot(&folder);
    let session = open(&host, &folder);
    let slide = next(&received, "SlideDelta")["slides"][0].clone();
    let what = json!({"type": "Picture", "value": {"source": "plot.png", "size": null}});
    let put = json!({"type": "InsertElement", "value": {"what": what, "rect": null}});
    call(&host, json!({"type": "SlidesRun", "value": {"session": session, "command": put}}));
    next(&received, "SlideDelta");
    let shown = |width: Option<u32>| {
        let asked = json!({"session": session, "slide": slide, "click": 0, "width": width});
        let reply = call(&host, json!({"type": "SlidesPresent", "value": asked}));
        picture(&reply["value"]["page"]).expect("on the slide")
    };
    assert!(shown(Some(100)) * 2 < shown(None), "the window has a small one");
    assert_whole(&host, "SlidesExportPdf", session, &place.path("talk.pdf"));
}
