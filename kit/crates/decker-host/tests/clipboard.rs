//! The clipboard through the host, in JSON: what a window does to copy with HTML and to
//! paste what Word or a browser put on the clipboard.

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

/// Waits for the next push of a kind of event from a session.
fn next(received: &Receiver<Value>, session: u64, kind: &str) -> Value {
    loop {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the session pushes");
        if push["event"]["type"] == kind && push["session"] == session {
            return push["event"]["value"].clone();
        }
    }
}

/// Opens a document with this source; gives its session.
fn open(host: &Host, received: &Receiver<Value>, folder: &std::path::Path, source: &str) -> u64 {
    std::fs::write(folder.join("document.md"), source).expect("the document is written");
    let opened = call(host, json!({"type": "Open", "value": {"path": folder, "author": "Ana"}}));
    let session = opened["value"]["session"].as_u64().expect("a number");
    next(received, session, "Delta");
    session
}

#[test]
fn a_selection_is_copied_as_source_and_as_html() {
    let place = tempfile::tempdir().expect("a folder");
    let (host, received) = host();
    let session = open(&host, &received, place.path(), "# Waves\n\nDeep *cold* water, $x^2$.\n");

    // Nothing is selected yet.
    let nothing = call(&host, json!({"type": "CopyRich", "value": {"session": session}}));
    assert_eq!(nothing, json!({"type": "CopiedRich", "value": null}));

    call(&host, json!({"type": "Input", "value": {"session": session, "input": {"type": "SelectAll"}}}));
    let copied = call(&host, json!({"type": "CopyRich", "value": {"session": session}}));
    let (source, html) =
        (copied["value"]["source"].as_str().expect("source"), copied["value"]["html"].as_str().expect("html"));
    assert!(source.starts_with("# Waves"), "{source}");
    assert!(html.starts_with("<h1>Waves</h1><p>Deep <em>cold</em> water, "), "{html}");
    assert!(html.contains("$x^2$"), "the formula is its LaTeX: {html}");
}

#[test]
fn a_copy_has_the_points_of_its_exercise() {
    let place = tempfile::tempdir().expect("a folder");
    let (host, received) = host();
    let text =
        "+++\n[editions.paper]\n\n[editions.long]\nshows = [\"long\"]\n+++\n\n# Tides ($val.exercisePoints$)\n\n\
                ::: {.answer points=\"2\"}\n:::\n\n::: {.answer points=\"3\" only=\"long\"}\n:::\n\n\
                # Waves ($val.exercisePoints$)\n\n::: {.answer points=\"4\"}\n:::\n";
    let session = open(&host, &received, place.path(), text);
    let copied = |edition: &str| {
        let asked = json!({"type": "CopyRich", "value": {"session": session, "edition": edition}});
        call(&host, asked)["value"]["html"].as_str().expect("html").to_string()
    };
    call(&host, json!({"type": "Input", "value": {"session": session, "input": {"type": "SelectAll"}}}));
    let (paper, long) = (copied("paper"), copied("long"));
    assert!(paper.contains("$2$") && paper.contains("$4$"), "{paper}");
    assert!(long.contains("$5$"), "{long}");
    // Some words of the heading alone.
    let text = json!({"anchor": {"block": 1, "part": {"type": "Body"}, "offset": 0}, "focus": {"block": 1, "part": {"type": "Body"}, "offset": 9}});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": text}});
    call(&host, json!({"type": "Input", "value": {"session": session, "input": select}}));
    let words = copied("long");
    assert!(words.contains("$5$") && !words.contains("<h1>"), "{words}");
}

#[test]
fn html_from_another_program_is_pasted_as_blocks_in_one_step() {
    let place = tempfile::tempdir().expect("a folder");
    let (host, received) = host();
    let session = open(&host, &received, place.path(), "First.\n");
    let html = "<html><body><!--StartFragment--><h2 style='mso-bidi:1'>Plan</h2>\
                <p>Do <b>this</b> <a href=\"https://example.org\">now</a></p><ul><li>one</li><li>two</li></ul>\
                <script>evil()</script><!--EndFragment--></body></html>";
    call(&host, json!({"type": "PasteHtml", "value": {"session": session, "html": html}}));
    let source = || {
        call(&host, json!({"type": "Source", "value": {"session": session}}))["value"]
            .as_str()
            .expect("text")
            .to_string()
    };
    let pasted = source();
    assert!(pasted.contains("## Plan") && pasted.contains("**this**"), "{pasted}");
    assert!(pasted.contains("[now](https://example.org)") && pasted.contains("- one"), "{pasted}");
    assert!(!pasted.contains("evil") && !pasted.contains('<'), "{pasted}");

    call(&host, json!({"type": "Input", "value": {"session": session, "input": {"type": "Undo"}}}));
    assert_eq!(source(), "First.\n");
}

#[test]
fn html_pasted_on_a_slide_keeps_its_lists_and_its_bold_words() {
    let place = tempfile::tempdir().expect("a folder");
    let (host, received) = host();
    let slides = "[[slides]]\n\n[[slides.elements]]\ntype = \"text\"\nrect = [60.0, 60.0, 400.0, 200.0]\n";
    std::fs::write(place.path().join("presentation.toml"), slides).expect("the presentation is written");
    let opened = call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    let session = opened["value"]["session"].as_u64().expect("a number");
    next(&received, session, "SlideDelta");
    let html = "<p>Two <b>sites</b></p><ul><li>North<ul><li>cliff</li></ul></li></ul>";
    let pasted = call(&host, json!({"type": "PasteHtml", "value": {"session": session, "html": html}}));
    assert_eq!(pasted, json!({"type": "Done"}));
    let model = call(&host, json!({"type": "SlidesModel", "value": {"session": session}}));
    let text = model.to_string();
    for wanted in ["sites", "North", "cliff", "\"bold\":true", "\"bullet\":1"] {
        assert!(text.contains(wanted), "{wanted}: {text}");
    }
}

#[test]
fn a_formula_of_latex_is_read_as_typst_math() {
    let (host, _received) = host();
    let latex = r"\begin{equation}\label{eq:power} P = \frac{\rho g}{2} \end{equation}";
    let read = call(&host, json!({"type": "ReadLatexFormula", "value": {"latex": latex}}));
    let formula = json!({"source": "P = (rho g)/2", "display": true, "numbered": true, "label": "eq:power"});
    assert_eq!(read, json!({"type": "Formula", "value": formula}));
}
