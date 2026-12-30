//! The named values in the files made for others: the numbers are there, and neither the names nor what nothing prints.

use std::io::Read;
use std::path::Path;

use decker_host::{Call, Host};
use serde_json::{json, Value};

use crate::place;

const VALUES: &str = "[values.D1]\nvalue = 0.25\nunit = \"m\"\ndigits = 3\n\n[values.secret]\nvalue = 7391\n";

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Every file under a path as text, the parts of an archive too.
fn all(path: &Path) -> String {
    if path.is_dir() {
        let inside = std::fs::read_dir(path).expect("a folder");
        return inside.map(|one| all(&one.expect("a file").path())).collect();
    }
    let bytes = std::fs::read(path).expect("a file");
    let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(&bytes)) else {
        return String::from_utf8_lossy(&bytes).into_owned();
    };
    let mut parts = String::new();
    for index in 0..archive.len() {
        let mut part = Vec::new();
        archive.by_index(index).expect("a part").read_to_end(&mut part).expect("read");
        parts.push_str(&String::from_utf8_lossy(&part));
    }
    parts
}

/// A host with a folder open, the text of its document or of its presentation in it.
fn opened(name: &str, text: &str) -> (tempfile::TempDir, Host) {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join(name), text).expect("written");
    std::fs::write(place.path().join("values.toml"), VALUES).expect("written");
    let host = Host::new(|_| {}).with_area(place::away());
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    (place, host)
}

#[test]
fn every_format_has_the_numbers_and_never_the_names() {
    let text = "+++\nlanguage = \"fr\"\n+++\n\nLe tuyau : $val.D1$.\n\n| a | b |\n|---|---|\n| $val.D1$ | $num.D1$ |\n";
    let (place, host) = opened("document.md", text);
    std::fs::write(place.path().join("values-B.toml"), "[values.D1]\nvalue = 0.4\n").expect("written");
    let made = tempfile::tempdir().expect("a folder");
    let export = |format: &str, values: Option<&str>| {
        let path = made.path().join(format!("{format}{}", values.unwrap_or("")));
        let asked = json!({"session": 1, "format": format, "path": path, "values": values});
        let reply = call(&host, json!({"type": "Export", "value": asked}));
        assert_eq!(reply["type"], "Exported", "{format}: {reply}");
        all(&path)
    };
    for format in ["TypstProject", "Latex", "Pandoc", "Word"] {
        let (ours, other) = (export(format, None), export(format, Some("values-B.toml")));
        assert!(
            ["0,250", "0\",\"250", "0{,}250", "0{\",\"}250"].iter().any(|number| ours.contains(number)),
            "{format}: {ours}"
        );
        for hidden in ["val.D1", "num.D1", "7391", "secret"] {
            assert!(!ours.contains(hidden), "{format} has {hidden}");
        }
        assert!(!other.contains("250") || format != "Pandoc", "{format}: {other}");
    }
}

#[test]
fn a_word_file_that_comes_back_unchanged_changes_no_formula() {
    let (place, host) = opened("document.md", "The pipe is $val.D1$ wide.\n");
    let sent = place.path().join("paper.docx");
    call(&host, json!({"type": "Export", "value": {"session": 1, "format": "Word", "path": sent}}));
    let signer = json!({"name": "Ana", "email": ""});
    let merged = call(&host, json!({"type": "MergeWord", "value": {"session": 1, "path": sent, "signer": signer}}));
    assert_eq!((&merged["type"], &merged["value"]["to_review"]), (&json!("Merged"), &json!(0)), "{merged}");
    let source = call(&host, json!({"type": "Source", "value": {"session": 1}}));
    assert_eq!(source["value"], "The pipe is $val.D1$ wide.\n");
}

#[test]
fn a_powerpoint_file_has_the_numbers() {
    let slides = "[[slides]]\n\n[[slides.elements]]\ntype = \"text\"\nrect = [60.0, 30.0, 840.0, 80.0]\n\n\
                  [[slides.elements.paragraphs]]\ntext = \"The pipe is $val.D1$ wide.\"\n";
    let (place, host) = opened("presentation.toml", slides);
    let path = place.path().join("out.pptx");
    let reply = call(&host, json!({"type": "Export", "value": {"session": 1, "format": "PowerPoint", "path": path}}));
    assert_eq!(reply["type"], "Exported", "{reply}");
    let written = all(&path);
    assert!(written.contains("0.250") && !written.contains("val.D1") && !written.contains("7391"), "{written}");
}
