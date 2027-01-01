//! Files made by an earlier decker still open and say the same: a thesis is written over years.
//!
//! `kit/tests/files/<month>/` holds files as decker wrote them that month, and beside each, in a
//! `.txt`, what it says: the words of each block, or of each slide. **A folder is never written
//! again**: when a change of format makes this test fail, the reader is what must change, so that
//! it still reads the old form. After a change of format, add a folder for the new one:
//! `DECKER_FILES=2027-03 cargo test -p decker-host --test all old_files::`.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use decker_host::{Area, Call, Host};
use serde_json::{json, Value};

/// Makes a call given as JSON and gives what the reply holds.
fn asked(host: &Host, kind: &str, value: Value) -> Value {
    let call: Call = serde_json::from_value(json!({"type": kind, "value": value})).expect("a call the host knows");
    let reply = serde_json::to_value(host.call(call)).expect("a reply is JSON");
    assert_ne!(reply["type"], "Failed", "{kind}: {reply}");
    reply["value"].clone()
}

/// The folder of the kept files.
fn kept() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/files")
}

/// What a value holds that a person wrote or chose: its texts and its numbers, in order. The
/// numbers given to blocks and slides when a file is read are left out.
fn words(value: &Value, out: &mut String) {
    match value {
        Value::String(text) if !text.is_empty() => {
            let _ = write!(out, "{text} ");
        }
        Value::Number(number) => {
            let _ = write!(out, "{number} ");
        }
        Value::Array(items) => items.iter().for_each(|one| words(one, out)),
        Value::Object(fields) => {
            for (name, one) in fields {
                if name != "id" {
                    words(one, out);
                }
            }
        }
        _ => {}
    }
}

/// What a file says, a line for each block, slide, layout and theme, and for the title block.
fn said(host: &Host, file: &Path) -> String {
    let opened = asked(host, "Open", json!({"path": file, "author": "Ana"}));
    let session = opened["session"].as_u64().expect("a session");
    let mut out = String::new();
    let mut line = |name: &str, value: &Value| {
        let _ = write!(out, "{name}: ");
        words(value, &mut out);
        out = format!("{}\n", out.trim_end());
    };
    if opened["kind"] == "Presentation" {
        let model = asked(host, "SlidesModel", json!({"session": session}));
        // What the file says, without what is worked out of it.
        for (name, value) in model.as_object().expect("an object").iter().filter(|(name, _)| *name != "shown") {
            match value.as_array() {
                Some(items) => items.iter().for_each(|one| line(name, one)),
                None => line(name, value),
            }
        }
    } else {
        for block in asked(host, "Blocks", json!({"session": session}))["blocks"].as_array().expect("blocks") {
            line("block", &json!([block["kind"], block["attrs"]]));
        }
        let whole = asked(host, "Whole", json!({"session": session}));
        line("header", &json!([whole["meta"], whole["layout"]]));
        line("review", &asked(host, "Review", json!({"session": session})));
        for part in ["BibEntries", "Notations"] {
            // The entries and the notations beside the text, found and read.
            let listed = asked(host, part, json!({"session": session}));
            line(part, if part == "BibEntries" { &listed["entries"] } else { &listed["rows"] });
        }
    }
    asked(host, "Close", json!({"session": session}));
    out
}

/// What decker made wrongly of a file that month, and what it makes of it now. The files are read
/// as they were; only what is worked out from them is mended, so the record is read so.
const MENDED: &[(&str, &str)] = &[
    // The title of an entry as it prints: `\TeX` and `\LaTeX` were left out of it.
    (" book The book ", " book The TeXbook "),
    (" book : A Document ", " book LaTeX: A Document "),
    // Where a slide is shown is said by its tags, and a slide without tags is in every edition.
    (" Cut Everywhere ", " Cut "),
    // A paragraph of a slide on the left, a text at the top of its box were those that had no place of their
    // own: they say none now.
    (" Text Top ", " Text "),
    (" Shape Top ", " Shape "),
    (" Text Left ", " Text "),
    (" Left Run ", " Run "),
    (" Left 0 Run ", " 0 Run "),
    (" Left 1 Run ", " 1 Run "),
    // A reference that asks for no form of its own follows the layout.
    (" Reference Full ", " Reference Auto "),
];

/// Checks that a file still says what it said: each word of each line, in order. A later decker
/// may say more (a block has a new setting, with its value for the files that do not name it).
fn same(expected: &str, now: &str, file: &Path) {
    let now: Vec<&str> = now.lines().collect();
    let expected = MENDED.iter().fold(expected.to_string(), |said, (was, is)| said.replace(was, is));
    for (rank, line) in expected.lines().enumerate() {
        let here = now.get(rank).copied().unwrap_or_default();
        let mut words = here.split(' ');
        let lost = line.split(' ').find(|word| !words.any(|one| one == *word));
        assert!(lost.is_none(), "{} lost {lost:?}\nit said: {line}\nand says: {here}", file.display());
    }
    assert_eq!(expected.lines().count(), now.len(), "{} holds more or less than it did", file.display());
}

/// Makes the files of a month from the samples of the tests.
fn make(host: &Host, into: &Path) {
    std::fs::create_dir_all(into).expect("made");
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples");
    let place = tempfile::tempdir().expect("a folder");
    let everything = place.path().join("everything");
    std::fs::create_dir_all(&everything).expect("made");
    std::fs::copy(samples.join("everything.md"), everything.join("document.md")).expect("copied");
    std::fs::copy(samples.join("tank.png"), everything.join("tank.png")).expect("copied");
    let from =
        [(everything, "everything.dkw"), (samples.join("science"), "science.dkw"), (samples.join("talk"), "talk.dks")];
    for (folder, name) in from {
        let copy = place.path().join(format!("{name}-folder"));
        decker_container::copy_folder(&folder, &copy, &[]).expect("copied");
        let session = asked(host, "Open", json!({"path": copy, "author": "Ana"}))["session"].clone();
        asked(host, "SaveAs", json!({"session": session, "path": into.join(name)}));
        if name == "talk.dks" {
            asked(host, "LayoutsSave", json!({"session": session, "path": into.join("look.dkl")}));
        }
        asked(host, "Close", json!({"session": session}));
        std::fs::write(into.join(name).with_extension("txt"), said(host, &into.join(name))).expect("written");
    }
}

#[test]
fn the_files_of_every_month_still_open_and_say_the_same() {
    let home = tempfile::tempdir().expect("a folder");
    let host = Host::new(|_| {}).with_area(Area::at(&home.path().join("area")));
    if let Ok(month) = std::env::var("DECKER_FILES") {
        let into = kept().join(month);
        assert!(!into.exists(), "{} is there already, and is never written again", into.display());
        make(&host, &into);
    }
    let mut seen = 0;
    for month in std::fs::read_dir(kept()).expect("the kept files").flatten().filter(|one| one.path().is_dir()) {
        for name in ["everything.dkw", "science.dkw", "talk.dks"] {
            // A copy: opening a file leaves a lock beside it.
            let copy = home.path().join(name);
            std::fs::copy(month.path().join(name), &copy).expect("copied");
            let expected =
                std::fs::read_to_string(month.path().join(name).with_extension("txt")).expect("what it says");
            same(&expected, &said(&host, &copy), &month.path().join(name));
            seen += 1;
        }
        // The layouts of the talk start another one.
        let (look, new) = (home.path().join("look.dkl"), home.path().join(format!("new-{seen}.dks")));
        std::fs::copy(month.path().join("look.dkl"), &look).expect("copied");
        asked(&host, "CreateWithLayouts", json!({"path": new, "title": "New", "layouts": look}));
    }
    assert!(seen >= 3, "the kept files are found");
}
