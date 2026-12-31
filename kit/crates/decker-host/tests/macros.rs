//! Macros run from a window: the host starts the person's Python on a file, the script attaches
//! to the open document (`decker.current()`), its changes are one step of undo and are taken back
//! when it fails or is stopped, the window's own edits are refused while it runs, the macros of a
//! document are listed with their names and asked about once.
//!
//! These tests start the real Python of the machine (3.10 or newer, as the Python tests need) and
//! the package of the repository.

use crate::place;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use decker_host::{Call, Host, Push};
use decker_session::{Event, MacroEnd, MacroEvent, MacroOutcome, Settings};
use serde_json::{json, Value};

/// What a test works with: the host, what it pushes, the folder of the document and the folder
/// of the person's settings.
struct Window {
    /// The host.
    host: Host,
    /// The macro events it pushed.
    events: Receiver<MacroEvent>,
    /// The document or presentation's folder.
    folder: tempfile::TempDir,
    /// The settings folder: kept alive for the test.
    _settings: tempfile::TempDir,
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

/// The first Python on the `PATH`.
fn python_of_the_machine() -> Option<std::path::PathBuf> {
    let names = if cfg!(windows) { ["python.exe", "python3.exe"] } else { ["python3", "python"] };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|folder| names.map(|name| folder.join(name)))
        .find(|file| file.is_file() && !file.to_string_lossy().contains("WindowsApps"))
}

/// A window on a folder that `fill` prepares, opened as session 1.
fn window(fill: impl FnOnce(&std::path::Path)) -> Window {
    let folder = tempfile::tempdir().expect("a folder");
    fill(folder.path());
    let settings = tempfile::tempdir().expect("a folder");
    let (pushes, events) = channel();
    let host = Host::new(move |push: Push| {
        if let Event::Macro(event) = push.event {
            let _ = pushes.send(event);
        }
    })
    .with_area(place::away());
    let kept = Settings::at(Some(settings.path().to_path_buf()));
    // The Python of the machine is chosen: a macro would ask which one first.
    kept.set_python(python_of_the_machine().as_deref()).expect("written");
    host.set_macro_settings(kept);
    let reply = call(&host, json!({"type": "Open", "value": {"path": folder.path(), "author": "Ana"}}));
    assert_eq!(reply["value"]["session"], 1, "{reply}");
    Window { host, events, folder, _settings: settings }
}

/// A window on a document of three words.
fn document() -> Window {
    window(|folder| std::fs::write(folder.join("document.md"), "# Tank\n\nThree words here.\n").expect("written"))
}

/// A window on a new presentation.
fn presentation() -> Window {
    window(|folder| {
        decker_session::create_presentation(folder, "Tides", "Ocean").expect("a presentation");
    })
}

/// Writes a macro in the document's `macros/` folder; gives its path.
fn write_macro(window: &Window, file: &str, text: &str) -> String {
    let folder = window.folder.path().join("macros");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join(file), text).expect("a macro");
    folder.join(file).to_string_lossy().into_owned()
}

/// Runs a macro (agreeing to the document's macros) and waits for its end.
fn run(window: &Window, path: &str) -> MacroEnd {
    let reply = on(&window.host, "RunMacro", json!({"path": path, "consent": true}));
    assert_eq!(reply["type"], "Done", "{reply}");
    finished(window)
}

/// Waits for the end of the run, with what it printed before it.
fn finished(window: &Window) -> MacroEnd {
    loop {
        match window.events.recv_timeout(Duration::from_secs(60)).expect("the macro ends in time") {
            MacroEvent::Finished(end) => return end,
            MacroEvent::Started { .. } | MacroEvent::Output { .. } | MacroEvent::GettingPython { .. } => {}
        }
    }
}

/// The text of the blocks of the document, one to a line.
fn words(window: &Window) -> Vec<String> {
    let blocks = on(&window.host, "Blocks", json!({}));
    let text = serde_json::to_string(&blocks["value"]["blocks"]).expect("JSON");
    text.split("\"text\":\"").skip(1).filter_map(|rest| rest.split('"').next()).map(String::from).collect()
}

#[test]
fn a_macro_changes_the_open_document_as_one_step_of_undo() {
    let window = document();
    let path = write_macro(
        &window,
        "two.py",
        "\"\"\"Add two paragraphs\"\"\"\nimport decker_kit as decker\ndoc = decker.current()\n\
         print('before', len(doc.paragraphs()))\ndoc.append_paragraph('First.')\ndoc.append_paragraph('Second.')\n",
    );
    let before = words(&window);
    let end = run(&window, &path);
    assert_eq!(end.outcome, MacroOutcome::Done, "{end:?}");
    let after = words(&window);
    assert_eq!(after.len(), before.len() + 2, "{after:?}");
    // One Undo takes both back: the step is the macro's.
    let undone = on(&window.host, "Input", json!({"input": {"type": "Undo"}}));
    assert_eq!(undone["type"], "Done", "{undone}");
    assert_eq!(words(&window), before);
}

#[test]
fn a_macro_that_fails_leaves_the_document_as_it_was_and_says_where() {
    let window = document();
    let path = write_macro(
        &window,
        "bad.py",
        "import decker_kit as decker\ndoc = decker.current()\ndoc.append_paragraph('Never seen.')\ndoc.flush()\nraise ValueError('no such figure')\n",
    );
    let before = words(&window);
    let end = run(&window, &path);
    assert_eq!(end.outcome, MacroOutcome::Failed, "{end:?}");
    assert!(end.message.contains("ValueError: no such figure"), "{end:?}");
    assert_eq!(end.line, Some(5), "{end:?}");
    assert!(end.restored);
    assert_eq!(words(&window), before);
}

#[test]
fn an_abort_shows_its_message_and_restores_the_document() {
    let window = document();
    let path = write_macro(
        &window,
        "stop.py",
        "import decker_kit as decker\ndoc = decker.current()\ndoc.append_paragraph('x')\nraise decker.Abort('Put the caret in a table first.')\n",
    );
    let before = words(&window);
    let end = run(&window, &path);
    assert_eq!(end.outcome, MacroOutcome::Aborted);
    assert_eq!(end.message, "Put the caret in a table first.");
    assert_eq!(words(&window), before);
}

#[test]
fn the_window_cannot_edit_while_a_macro_runs_and_stop_puts_the_document_back() {
    let window = document();
    let path = write_macro(
        &window,
        "slow.py",
        "import decker_kit as decker, time\ndoc = decker.current()\ndoc.append_paragraph('Half done.')\ndoc.flush()\nprint('ready', flush=True)\ntime.sleep(60)\n",
    );
    let before = words(&window);
    let started = on(&window.host, "RunMacro", json!({"path": path, "consent": true}));
    assert_eq!(started["type"], "Done", "{started}");
    // Wait until the macro has changed the document, so that the refusal is not a race.
    loop {
        match window.events.recv_timeout(Duration::from_secs(60)).expect("output") {
            MacroEvent::Output { text, .. } if text == "ready" => break,
            MacroEvent::Finished(end) => panic!("ended too early: {end:?}"),
            _ => {}
        }
    }
    let typed = on(&window.host, "Input", json!({"input": {"type": "Undo"}}));
    assert_eq!(typed["type"], "Failed", "{typed}");
    assert!(typed["value"].as_str().is_some_and(|why| why.contains("is already running")), "{typed}");
    // Reading is allowed.
    assert_eq!(on(&window.host, "Source", json!({}))["type"], "Source");
    let again = on(&window.host, "RunMacro", json!({"path": path, "consent": true}));
    assert_eq!(again["type"], "Failed", "{again}");

    on(&window.host, "StopMacro", json!({}));
    let end = finished(&window);
    assert_eq!(end.outcome, MacroOutcome::Stopped, "{end:?}");
    assert_eq!(words(&window), before);
    // The window may edit again.
    let ok = on(&window.host, "Input", json!({"input": {"type": "Undo"}}));
    assert_eq!(ok["type"], "Done", "{ok}");
}

#[test]
fn the_macros_of_a_document_are_listed_by_name_and_asked_about_once() {
    let window = document();
    let path =
        write_macro(&window, "tidy_up.py", "\"\"\"Tidy the headings\n\nMakes them tidy.\n\"\"\"\nprint('ran')\n");
    let listed = on(&window.host, "MacroList", json!({}));
    let first = &listed["value"]["macros"][0];
    assert_eq!(first["name"], "Tidy the headings", "{listed}");
    assert_eq!(first["description"], "Makes them tidy.");
    assert_eq!(first["scope"], "Document");
    assert_eq!(first["trusted"], false);

    let asked = on(&window.host, "RunMacro", json!({"path": path, "consent": false}));
    assert_eq!(asked["type"], "MacroNeedsConsent", "{asked}");
    assert!(asked["value"]["text"].as_str().is_some_and(|text| text.contains("print('ran')")));
    let end = run(&window, &path);
    assert_eq!(end.outcome, MacroOutcome::Done, "{end:?}");

    // Agreed for this document: no question the next time, and the list says so.
    let again = on(&window.host, "RunMacro", json!({"path": path, "consent": false}));
    assert_eq!(again["type"], "Done", "{again}");
    finished(&window);
    assert_eq!(on(&window.host, "MacroList", json!({}))["value"]["macros"][0]["trusted"], true);
}

#[test]
fn a_new_macro_is_written_and_the_interpreter_is_reported() {
    let window = document();
    let made = on(&window.host, "NewMacro", json!({"name": "Count words", "scope": "Document", "from": null}));
    assert_eq!(made["type"], "Path", "{made}");
    let path = made["value"].as_str().expect("a path").to_string();
    assert!(path.ends_with("count_words.py"));
    // The starter runs as it is.
    let end = run(&window, &path);
    assert_eq!(end.outcome, MacroOutcome::Done, "{end:?}");
    let interpreter = on(&window.host, "MacroInterpreter", json!({}));
    assert_eq!(interpreter["value"]["problem"], Value::Null, "{interpreter}");
    let bad = on(&window.host, "SetMacroInterpreter", json!({"path": "/no/such/python"}));
    assert_eq!(bad["type"], "Failed");
}

#[test]
fn a_macro_adds_a_slide_and_one_undo_takes_it_away() {
    let window = presentation();
    let path = write_macro(
        &window,
        "slide.py",
        "import decker_kit as decker\npres = decker.current()\nslide = pres.add_slide(layout='Title and content')\n\
         slide.placeholder('title').text = 'Waves'\nslide.placeholder('body1').text = 'One\\nTwo'\n",
    );
    let count =
        |window: &Window| on(&window.host, "SlidesModel", json!({}))["value"]["slides"].as_array().map_or(0, Vec::len);
    assert_eq!(count(&window), 1);
    let end = run(&window, &path);
    assert_eq!(end.outcome, MacroOutcome::Done, "{end:?}");
    assert_eq!(count(&window), 2);
    let model = on(&window.host, "SlidesModel", json!({}));
    assert!(model.to_string().contains("Waves"));
    let undone = on(&window.host, "SlidesUndo", json!({}));
    assert_ne!(undone["type"], "Failed", "an undo right after the end is not refused: {undone}");
    // An undo is sent on to the session without waiting: give it a moment to be done.
    for _ in 0..100 {
        if count(&window) == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(count(&window), 1);
}

#[test]
fn a_macro_of_a_presentation_that_fails_is_rolled_back() {
    let window = presentation();
    let path = write_macro(
        &window,
        "bad.py",
        "import decker_kit as decker\npres = decker.current()\npres.add_slide(layout='Title and content')\npres.flush()\nraise RuntimeError('boom')\n",
    );
    let end = run(&window, &path);
    assert_eq!(end.outcome, MacroOutcome::Failed, "{end:?}");
    assert_eq!(on(&window.host, "SlidesModel", json!({}))["value"]["slides"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_macro_asks_once_which_python_when_none_was_chosen() {
    let window = document();
    let path = write_macro(&window, "say.py", "print('hello')\n");
    let run = json!({"path": path, "consent": true});
    // Back to automatic, with nothing of decker's own: the window has to ask.
    assert_eq!(on(&window.host, "SetMacroInterpreter", json!({"path": null}))["type"], "Done");
    assert_eq!(on(&window.host, "RunMacro", run.clone())["type"], "MacroNeedsPython");
    let list = on(&window.host, "MacroPythons", json!({}));
    let fit = |one: &&Value| one["problem"].is_null() && one["version"].is_string();
    let python = list["value"]["pythons"].as_array().expect("a list").iter().find(fit).expect("a Python").clone();
    // Chosen for this document alone, which is said.
    let chosen = json!({"path": python["path"], "for_document": true});
    let reply = on(&window.host, "SetMacroInterpreter", chosen);
    assert_eq!(reply["type"], "Done", "{reply}");
    let used = on(&window.host, "MacroInterpreter", json!({}));
    assert_eq!((&used["value"]["for_document"], &used["value"]["path"]), (&json!(true), &python["path"]));
    assert_eq!(on(&window.host, "RunMacro", run)["type"], "Done");
    assert_eq!(finished(&window).outcome, MacroOutcome::Done);
}
