//! The host from the outside: calls as the JSON a window sends, replies and pushes as
//! the JSON it receives.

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
    host.set_macro_settings(place::settings_away());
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

/// A folder with a document in it.
fn folder(text: &str) -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join("document.md"), text).expect("the document is written");
    place
}

/// Compares the first document with one of its versions, and gives what came of it.
fn compare(host: &Host, version: &Value) -> Value {
    let compared = call(host, json!({"type": "CompareVersion", "value": {"session": 1, "version": version}}));
    assert_eq!(compared["type"], "Compared", "{compared}");
    compared["value"].clone()
}

#[test]
fn a_window_opens_a_document_types_in_it_and_saves_all_in_json() {
    let place = folder("# Waves\n\nDeep water.\n");
    let (host, received) = host();
    let opened = call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    assert_eq!(
        opened,
        json!({"type": "Opened", "value": {
            "session": 1, "recovery": false, "source_only": false, "kind": "Document", "folder": place.path(), "chapter": null
        }})
    );
    let delta = next(&received, "Delta");
    assert_eq!((delta["page_count"].as_u64(), delta["pages"][0]["index"].as_u64()), (Some(1), Some(0)));
    // What is shown of the selection follows every delta: nothing is selected yet.
    assert_eq!(next(&received, "Shown")["selection"], json!({"type": "Nothing"}));

    let outline = call(&host, json!({"type": "Outline", "value": {"session": 1}}));
    assert_eq!(outline["value"][0]["title"], "Waves");
    let paragraph = outline["value"][0]["block"].as_u64().expect("an id") + 1;

    // The caret is put after "Deep", then a word is typed.
    let caret = json!({"block": paragraph, "part": {"type": "Body"}, "offset": 4});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    assert_eq!(
        call(&host, json!({"type": "Input", "value": {"session": 1, "input": select}})),
        json!({"type": "Done"})
    );
    // On a slow machine, one more push of the opening may come first, without a caret.
    assert!((0..3).any(|_| next(&received, "Shown")["caret"]["x"].as_f64().is_some()));
    let typed = json!({"type": "Type", "value": " cold"});
    call(&host, json!({"type": "Input", "value": {"session": 1, "input": typed}}));
    let delta = next(&received, "Delta");
    assert_eq!((delta["revision"].as_u64(), delta["counts"]["words"].as_u64()), (Some(1), Some(4)));
    assert_eq!(next(&received, "Shown")["selection"]["value"]["focus"]["offset"], 9);

    call(&host, json!({"type": "Save", "value": {"session": 1}}));
    next(&received, "Saved");
    let saved = std::fs::read_to_string(place.path().join("document.md")).expect("the file is there");
    assert_eq!(saved, "# Waves\n\nDeep cold water.\n");
}

#[test]
fn a_panel_reads_a_block_changes_a_field_and_sends_it_back() {
    let place = folder("$$\nE = m\n$$\n");
    let (host, received) = host();
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": ""}}));
    next(&received, "Delta");
    let whole = call(&host, json!({"type": "Whole", "value": {"session": 1}}));
    assert_eq!(whole["value"]["layout"]["page"]["columns"], 1);

    // The equation is the first block; ids are given from 1.
    let mut block = call(&host, json!({"type": "Block", "value": {"session": 1, "block": 1}}))["value"].clone();
    assert_eq!(block["kind"]["value"]["source"], "E = m");
    block["kind"]["value"]["source"] = json!("E = m c^2");
    let command = json!({"type": "ChangeBlock", "value": {"block": 1, "kind": block["kind"]}});
    let run = json!({"type": "Run", "value": {"session": 1, "command": command, "before": null}});
    assert_eq!(call(&host, run), json!({"type": "Done"}));
    assert_eq!(next(&received, "Delta")["undo"], "Change block");

    let pdf = place.path().join("out.pdf");
    let export = call(&host, json!({"type": "ExportPdf", "value": {"session": 1, "path": pdf}}));
    assert_eq!(export, json!({"type": "Exported", "value": []}));
    assert!(std::fs::read(&pdf).expect("the PDF is there").starts_with(b"%PDF"));

    // What a PDF would be, before it is made: a choice left out is as the document says.
    let choices = json!({"standard": "ua-1", "pages": "1", "metadata": {"title": "Energy", "date": "none"}});
    let said = call(&host, json!({"type": "PdfCheck", "value": {"session": 1, "choices": choices}}));
    assert_eq!(said["value"]["written"]["title"], "Energy", "{said}");
    assert_eq!(said["value"]["written"]["date"], "none");
    assert_eq!(said["value"]["problems"][0]["code"], "pdf.pages");
}

#[test]
fn a_call_that_cannot_be_done_says_why() {
    let (host, _received) = host();
    let missing = call(&host, json!({"type": "Open", "value": {"path": "/nowhere/at/all", "author": ""}}));
    assert_eq!(missing["type"], "Failed");
    let unknown = call(&host, json!({"type": "Save", "value": {"session": 7}}));
    assert_eq!(unknown, json!({"type": "Failed", "value": "Document 7 is no longer open."}));
}

#[test]
fn versions_are_saved_compared_with_and_brought_back() {
    let place = folder("Deep water.\n");
    let (host, _received) = host();
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    let signer = json!({"name": "Ana", "email": ""});
    let source = |host: &Host| call(host, json!({"type": "Source", "value": {"session": 1}}))["value"].clone();

    // Before the first version the list is empty, and there is something to keep.
    let none = call(&host, json!({"type": "Versions", "value": {"session": 1}}));
    assert_eq!(
        none["value"],
        json!({"versions": [], "changed": true, "elsewhere": null, "shared": null, "agreed": false, "sent": false})
    );

    let save = |note: &str| json!({"type": "SaveVersion", "value": {"session": 1, "note": note, "signer": signer}});
    let first = call(&host, save("First draft"));
    assert_eq!(first["value"]["versions"][0]["note"], "First draft");
    assert_eq!(first["value"]["versions"][0]["author"], "Ana");
    assert_eq!(first["value"]["changed"], false);
    // Nothing changed: no second version.
    assert_eq!(call(&host, save("Again"))["type"], "Failed");

    // The document is edited (not saved by the person: the version saves it).
    let edited = json!({"type": "SetSource", "value": {"session": 1, "text": "Deep cold water.\n"}});
    call(&host, edited);
    let second = call(&host, save("Colder"));
    assert_eq!(second["value"]["versions"].as_array().map(Vec::len), Some(2));
    let old = second["value"]["versions"][1]["id"].clone();

    // Comparing with the first version marks the word that was added, in another session: the document stays as it is.
    let compared = compare(&host, &old);
    let (pages, name) = (&compared["session"], &compared["moved"]);
    assert_eq!(name, &json!([]));
    let review = call(&host, json!({"type": "Review", "value": {"session": pages}}));
    assert_eq!(review["value"]["changes"].as_array().map(Vec::len), Some(1));
    assert_eq!(source(&host), "Deep cold water.\n");
    assert_eq!(call(&host, json!({"type": "Close", "value": {"session": pages}})), json!({"type": "Done"}));
    // Nothing changed since the last one: there are no pages to show.
    assert_eq!(compare(&host, &second["value"]["versions"][0]["id"])["session"], json!(null));

    // Going back makes the old one the newest version.
    let restore = json!({"type": "RestoreVersion", "value": {"session": 1, "version": old, "signer": signer}});
    let back = call(&host, restore);
    let notes: Vec<_> =
        back["value"]["versions"].as_array().expect("a list").iter().map(|v| v["note"].clone()).collect();
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert!(notes[0].as_str().is_some_and(|note| note.starts_with("Restored the version of")), "{notes:?}");
    assert!(notes[0].as_str().is_some_and(|note| note.ends_with(": First draft")), "{notes:?}");
    assert_eq!(source(&host), "Deep water.\n");
}

#[test]
fn two_people_revise_one_document_and_their_work_is_merged() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let (ana_folder, shared, ben_folder) =
        (place.path().join("ana"), place.path().join("shared"), place.path().join("ben"));
    std::fs::create_dir(&ana_folder).expect("made");
    let start = "The first paragraph of all.\n\nThe second paragraph of all.\n";
    std::fs::write(ana_folder.join("document.md"), start).expect("written");
    let (host, _received) = host();
    let key = json!({"name": "", "secret": ""});
    let signer = |name: &str| json!({"name": name, "email": ""});
    let source = |session: u32| call(&host, json!({"type": "Source", "value": {"session": session}}))["value"].clone();
    let edit = |session: u32, text: &str| {
        call(&host, json!({"type": "SetSource", "value": {"session": session, "text": text}}));
    };

    // Ana (session 1) shares her document and sends it.
    call(&host, json!({"type": "Open", "value": {"path": ana_folder, "author": "Ana"}}));
    let shared_with = call(&host, json!({"type": "ShareWith", "value": {"session": 1, "place": shared}}));
    assert_eq!(shared_with["value"]["shared"], json!(shared));
    let send = |session: u32, name: &str| {
        call(&host, json!({"type": "Send", "value": {"session": session, "key": key, "signer": signer(name)}}))
    };
    assert_eq!(send(1, "Ana")["type"], "Versions");

    // Ben (session 2) joins, edits the second paragraph, and sends.
    let joined = call(&host, json!({"type": "Join", "value": {"place": shared, "path": ben_folder, "key": key}}));
    assert_eq!(joined, json!({"type": "Done"}));
    call(&host, json!({"type": "Open", "value": {"path": ben_folder, "author": "Ben"}}));
    edit(2, "The first paragraph of all.\n\nThe second paragraph of all, by Ben.\n");
    assert_eq!(send(2, "Ben")["type"], "Versions");

    // Ana edited the first paragraph meanwhile: sending is refused until she receives.
    edit(1, "The first paragraph of all, by Ana.\n\nThe second paragraph of all.\n");
    assert_eq!(send(1, "Ana")["type"], "Failed");
    let receive = |session: u32, name: &str| {
        call(&host, json!({"type": "Receive", "value": {"session": session, "key": key, "signer": signer(name)}}))
    };
    assert_eq!(
        receive(1, "Ana")["value"],
        json!({"from": "Ben", "to_review": 1, "conflicts": 0, "conflict_files": [], "same_sentence": 0, "moved": [], "differences": 0, "told_apart": []})
    );

    // Ben's change is a tracked change under his name; Ana accepts it and sends.
    let review = call(&host, json!({"type": "Review", "value": {"session": 1}}));
    assert_eq!(review["value"]["changes"][0]["revision"]["author"], "Ben");
    let accept = json!({"type": "Decide", "value": {"scope": {"type": "All"}, "decision": "Accept"}});
    call(&host, json!({"type": "Run", "value": {"session": 1, "command": accept, "before": null}}));
    let both = "The first paragraph of all, by Ana.\n\nThe second paragraph of all, by Ben.\n";
    assert_eq!(source(1), both);
    assert_eq!(send(1, "Ana")["type"], "Versions");
    // There is nothing more to receive.
    assert_eq!(receive(1, "Ana")["value"]["from"], json!(null));

    // Ben receives Ana's work: once accepted, both have the same document.
    assert_eq!(receive(2, "Ben")["value"]["from"], "Ana");
    call(&host, json!({"type": "Run", "value": {"session": 2, "command": accept, "before": null}}));
    assert_eq!(source(2), both);

    // Ben accepted all and sends: Ana receives a version of his with nothing left to accept.
    assert_eq!(send(2, "Ben")["type"], "Versions");
    let received = &receive(1, "Ana")["value"];
    assert_eq!((&received["from"], &received["to_review"]), (&json!("Ben"), &json!(0)));
}

#[test]
fn a_typst_project_is_opened_as_source_typeset_and_saved() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let file = place.path().join("main.typ");
    std::fs::write(&file, "= Waves\n").expect("written");
    let (host, received) = host();
    let opened = call(&host, json!({"type": "Open", "value": {"path": file, "author": "Ana"}}));
    assert_eq!(opened["value"]["source_only"], true);
    assert_eq!(next(&received, "Delta")["page_count"], 1);
    assert_eq!(call(&host, json!({"type": "Source", "value": {"session": 1}}))["value"], "= Waves\n");

    let typed = json!({"type": "SetSource", "value": {"session": 1, "text": "= Waves\n\n#nothing()\n"}});
    assert_eq!(call(&host, typed), json!({"type": "Done"}));
    let delta = next(&received, "Delta");
    assert_eq!(delta["diagnostics"][0]["place"]["value"]["line"], 3);
    call(&host, json!({"type": "Save", "value": {"session": 1}}));
    next(&received, "Saved");
    assert_eq!(std::fs::read_to_string(&file).expect("read"), "= Waves\n\n#nothing()\n");

    let pdf = place.path().join("out.pdf");
    assert_eq!(
        call(&host, json!({"type": "ExportPdf", "value": {"session": 1, "path": pdf}})),
        json!({"type": "Done"})
    );
    // A call that means nothing for a project says that no document has this number.
    assert_eq!(call(&host, json!({"type": "Outline", "value": {"session": 1}}))["type"], "Failed");
    assert_eq!(call(&host, json!({"type": "Close", "value": {"session": 1}})), json!({"type": "Done"}));
}

#[test]
fn a_second_window_follows_a_document_and_hears_what_the_first_asks_of_it() {
    let place = folder("# Waves\n\nDeep water.\n");
    let (host, received) = host();
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    next(&received, "Shown");

    // The second window names the session and learns what it holds.
    let followed = call(&host, json!({"type": "Follow", "value": {"session": 1}}));
    assert_eq!(followed["type"], "Followed");
    assert_eq!(followed["value"]["kind"], "Document");
    assert_eq!(followed["value"]["path"], json!(place.path().display().to_string()));
    let unknown = call(&host, json!({"type": "Follow", "value": {"session": 99}}));
    assert_eq!(unknown["type"], "Failed");

    // What it asks of the first window comes after the edit it sent just before: the
    // selection has moved by the time "reveal" is heard.
    let outline = call(&host, json!({"type": "Outline", "value": {"session": 1}}));
    let block = outline["value"][0]["block"].clone();
    call(
        &host,
        json!({"type": "Input", "value": {"session": 1, "input": {"type": "Select", "value": {"type": "Block", "value": block}}}}),
    );
    let told = call(&host, json!({"type": "Tell", "value": {"session": 1, "request": {"type": "Reveal"}}}));
    assert_eq!(told, json!({"type": "Done"}));
    let mut seen = Vec::new();
    while seen.last() != Some(&json!("Window")) {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the session pushes");
        seen.push(push["event"]["type"].clone());
    }
    assert!(seen.contains(&json!("Shown")), "{seen:?}");
    let panel = call(
        &host,
        json!({"type": "Tell", "value": {"session": 1, "request": {"type": "Dock", "value": {"panel": "notations"}}}}),
    );
    assert_eq!(panel, json!({"type": "Done"}));
    assert_eq!(next(&received, "Window"), json!({"type": "Dock", "value": {"panel": "notations"}}));

    // Closing the session tells every window that only follows it.
    call(&host, json!({"type": "Close", "value": {"session": 1}}));
    next(&received, "Closed");
}

#[test]
fn numbers_that_wait_are_brought_up_to_date_when_asked_and_before_a_file_is_written() {
    let place = folder("+++\nnumbers_on_demand = true\n+++\n\n# One {#sec:one}\n\nSee @sec:one.\n");
    let (host, received) = host();
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": ""}}));
    assert_eq!(next(&received, "Delta")["old_numbers"], false);

    let begin = || {
        let heading = json!({"level": 1, "text": [], "numbered": true, "appendix": false});
        let insert = json!({"after": null, "kind": {"type": "Heading", "value": heading}, "continues": false});
        let command = json!({"type": "InsertBlock", "value": insert});
        let run = json!({"type": "Run", "value": {"session": 1, "command": command, "before": null}});
        assert_eq!(call(&host, run), json!({"type": "Done"}));
        assert_eq!(next(&received, "Delta")["old_numbers"], true);
    };
    begin();
    assert_eq!(call(&host, json!({"type": "UpdateNumbers", "value": {"session": 1}})), json!({"type": "Done"}));
    assert_eq!(next(&received, "Delta")["old_numbers"], false);

    begin();
    let path = place.path().join("out.pdf");
    call(&host, json!({"type": "ExportPdf", "value": {"session": 1, "path": path}}));
    assert_eq!(next(&received, "Delta")["old_numbers"], false, "the pages agree with the file");
}

#[test]
fn drawings_in_latex_code_wait_for_the_person_and_are_left_for_a_program() {
    let place = folder("![A drawing.](drawings/a.pdf){#fig:a}\n");
    std::fs::create_dir(place.path().join("drawings")).expect("made");
    std::fs::write(place.path().join("drawings/a.tex"), "\\documentclass{article}\\begin{document}A.\\end{document}\n")
        .expect("written");
    let settings = tempfile::tempdir().expect("a folder");
    let (host, _received) = host();
    host.set_macro_settings(decker_session::Settings::at(Some(settings.path().to_path_buf())));
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    let export = |drawings: Value| {
        let to = place.path().join("out");
        let mut value = json!({"session": 1, "format": "Latex", "path": to});
        if !drawings.is_null() {
            value["drawings"] = drawings;
        }
        call(&host, json!({"type": "Export", "value": value}))
    };
    // Who does not say anything, as a script of before, runs nothing.
    let said = |reply: &Value| reply["value"][0]["message"].as_str().unwrap_or_default().to_string();
    let left = export(Value::Null);
    assert!(said(&left).contains("nobody agreed"), "{left}");
    let asked = export(json!("Ask"));
    if asked["type"] == "Exported" {
        eprintln!("skipped: no pdflatex here");
        return;
    }
    assert_eq!(asked, json!({"type": "DrawingsNeedConsent", "value": ["drawings/a.tex"]}));
    assert_eq!(export(json!("Agreed")), json!({"type": "Exported", "value": []}));
    assert!(place.path().join("drawings/a.pdf").is_file());
    // Agreed once, it is for the document.
    std::fs::remove_file(place.path().join("drawings/a.pdf")).expect("removed");
    assert_eq!(export(json!("Ask")), json!({"type": "Exported", "value": []}));
}

#[test]
fn nothing_is_sent_when_a_choice_waits_or_when_what_waits_cannot_be_known() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let send = |name: &str, text: &str| {
        let folder = place.path().join(name);
        // A history that git cannot read.
        std::fs::create_dir_all(folder.join(".git")).expect("made");
        std::fs::write(folder.join("document.md"), text).expect("written");
        let (host, _received) = host();
        call(&host, json!({"type": "Open", "value": {"path": folder, "author": "Ana"}}));
        let who = json!({"name": "Ana", "email": ""});
        let sent = json!({"session": 1, "key": {"name": "", "secret": ""}, "signer": who});
        call(&host, json!({"type": "Send", "value": sent}))
    };
    let choice =
        "+++\ntitle = \"Mine\"\n\n[[differences]]\nid = 2\nof = \"title\"\nname = \"title\"\nauthor = \"Ben\"\n\
                  theirs = \"title = \\\"His\\\"\"\n+++\n\nText.\n";
    let told = send("choice", choice);
    assert!(told["value"].as_str().is_some_and(|why| why.contains("1 received change waits")), "{told}");
    assert_eq!(send("none", "Text.\n")["type"], "Failed");
}
