//! The managers of decker Write and the spelling of both apps, through the host in JSON, as a
//! window calls them: the notations, the person's library of entries and of notations, the words
//! of a document and of a presentation.
//!
//! `decker-session` tests what each of them does; here is what would leave a window's button
//! doing nothing: a call that reaches the wrong place, or an answer that says nothing.

use std::path::Path;

use decker_host::{Area, Call, Host};
use serde_json::{json, Value};

/// Runs a test in a program of its own, with a home of its own: the person's settings, word list
/// and libraries are found by an environment variable, which only a new program can be given.
/// `name` is the name of the test function that calls this.
fn at_home(name: &str, test: fn(&Host, &Path)) {
    const FOLDER: &str = "DECKER_SETTINGS_FOLDER";
    const INSIDE: &str = "DECKER_TEST_HOME";
    if let Some(home) = std::env::var_os(INSIDE) {
        let home = Path::new(&home);
        return test(&Host::new(|_| {}).with_area(Area::at(&home.join("area"))), home);
    }
    let home = tempfile::tempdir().expect("a folder");
    let program = std::env::current_exe().expect("the test program");
    // The name of a test begins with that of its file: all of them are in one program.
    let name = format!("managers::{name}");
    let ended = std::process::Command::new(program)
        .args(["--exact", &name, "--nocapture"])
        .env(FOLDER, home.path().join("settings"))
        .env(INSIDE, home.path())
        .output()
        .expect("the test program starts again");
    let said = String::from_utf8_lossy(&ended.stdout);
    // A name that no test has is no failure for the program: it runs nothing and ends well.
    let ran = ended.status.success() && said.contains("1 passed");
    assert!(ran, "{name}: {said}{}", String::from_utf8_lossy(&ended.stderr));
}

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, kind: &str, value: Value) -> Value {
    let call: Call = serde_json::from_value(json!({"type": kind, "value": value})).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Makes a call that is answered with something, and gives what it holds.
fn asked(host: &Host, kind: &str, value: Value) -> Value {
    let reply = call(host, kind, value);
    assert_ne!(reply["type"], "Failed", "{kind}: {reply}");
    reply["value"].clone()
}

/// Asks until the answer holds something: the dictionaries are read in the background, and
/// nothing is misspelled before they are there.
fn once(ask: impl Fn() -> Value) -> Value {
    for _ in 0..600 {
        let answer = ask();
        if !answer.is_null() && answer.as_array().is_none_or(|list| !list.is_empty()) {
            return answer;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the dictionary never came");
}

/// Opens a document with this text in a folder of `home`.
fn document(host: &Host, home: &Path, text: &str) -> u64 {
    let folder = home.join("paper");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(folder.join("document.md"), text).expect("written");
    asked(host, "Open", json!({"path": folder, "author": "Ana"}))["session"].as_u64().expect("a session")
}

/// The text of an open document or presentation.
fn source(host: &Host, session: u64) -> String {
    asked(host, "Source", json!({"session": session})).as_str().expect("text").to_string()
}

/// A notation as the form of the manager sends it: its LaTeX and Typst, one of them empty.
fn notation(name: &str, latex: &str, typst: &str) -> Value {
    json!({
        "kind": "Notation", "name": name, "group": "", "style": "", "sort": "", "keywords": [], "arguments": 0,
        "symbol": [{"language": "en", "latex": latex, "typst": typst}],
        "description": [{"language": "en", "text": "A speed"}], "units": [], "short": [], "long": []
    })
}

#[test]
fn a_notation_given_in_one_language_gets_the_other_and_is_counted_where_it_is_used() {
    at_home("a_notation_given_in_one_language_gets_the_other_and_is_counted_where_it_is_used", |host, home| {
        let session = document(host, home, "The speed $speed = 2$ is known.\n");
        let put = |entry: Value| {
            call(
                host,
                "ChangeNotations",
                json!({"session": session, "change": {"type": "Put", "value": {"old": null, "entry": entry}}}),
            )
        };
        let changed = put(notation("speed", "\\vec{v}_0", ""));
        assert_eq!(changed["type"], "NotationsChanged", "{changed}");
        let listed = asked(host, "Notations", json!({"session": session}));
        let row = &listed["rows"][0];
        assert_eq!(row["entry"]["symbol"][0]["typst"], "arrow(v)_0", "{row}");
        assert_eq!(row["uses"].as_array().map(Vec::len), Some(1), "{row}");
        let file = std::fs::read_to_string(home.join("paper/notations.toml")).expect("the file is made");
        assert!(file.contains("speed") && file.contains("vec{v}_0"), "{file}");

        // A form with nothing in it, or that one of the two languages cannot say, is refused with
        // the reason, and changes nothing.
        for (entry, reason) in [
            (notation("empty", "", " "), "needs a symbol"),
            (notation("odd", "\\nosuchcommand{x}", ""), "Could not convert the LaTeX form"),
        ] {
            let refused = put(entry);
            assert_eq!(refused["type"], "Failed", "{refused}");
            assert!(refused["value"].as_str().is_some_and(|said| said.contains(reason)), "{refused}");
        }
        assert_eq!(asked(host, "Notations", json!({"session": session}))["rows"].as_array().map(Vec::len), Some(1));
        assert_eq!(std::fs::read_to_string(home.join("paper/notations.toml")).expect("still there"), file);
    });
}

#[test]
fn the_macros_of_a_latex_preamble_are_offered_and_the_chosen_ones_are_notations() {
    at_home("the_macros_of_a_latex_preamble_are_offered_and_the_chosen_ones_are_notations", |host, home| {
        let session = document(host, home, "The number $Rey$.\n");
        let preamble = "\\newcommand{\\Rey}{\\mathit{Re}}\n\\newacronym{dns}{DNS}{direct numerical simulation}\n";
        let read = asked(host, "ReadPreamble", json!({"session": session, "text": preamble}));
        let names: Vec<&str> = read.as_array().expect("a list").iter().filter_map(|one| one["name"].as_str()).collect();
        assert_eq!(names, ["Rey", "dns"], "{read}");
        assert!(read.as_array().expect("a list").iter().all(|one| one["status"] == "New"), "{read}");
        let items: Vec<Value> = read
            .as_array()
            .expect("a list")
            .iter()
            .map(|one| json!({"entry": one["entry"], "replace": false}))
            .collect();
        asked(
            host,
            "ChangeNotations",
            json!({"session": session, "change": {"type": "Import", "value": {"items": items}}}),
        );
        let rows = asked(host, "Notations", json!({"session": session}))["rows"].clone();
        assert_eq!(rows.as_array().map(Vec::len), Some(2), "{rows}");
    });
}

#[test]
fn an_entry_and_a_notation_go_to_the_persons_library_and_come_to_another_document() {
    at_home("an_entry_and_a_notation_go_to_the_persons_library_and_come_to_another_document", |host, home| {
        let session = document(host, home, "+++\nbibliography = [\"r.bib\"]\n+++\n\nSee [@a] and $speed$.\n");
        std::fs::write(home.join("paper/r.bib"), "@book{a, title = {A}, keywords = {waves}}\n").expect("written");
        asked(host, "Reload", json!({"session": session}));
        let put = json!({"type": "Put", "value": {"old": null, "entry": notation("speed", "", "v")}});
        asked(host, "ChangeNotations", json!({"session": session, "change": put}));

        let (entries, notations) = (home.join("all.bib"), home.join("all.toml"));
        for (kind, path) in [("Bibliography", &entries), ("Notations", &notations)] {
            std::fs::write(path, "").expect("written");
            asked(host, "ChooseLibrary", json!({"session": session, "kind": kind, "path": path}));
        }
        let sent = asked(
            host,
            "ChangeLibrary",
            json!({"session": session, "change": {"type": "Send", "value": {"keys": ["a"]}}}),
        );
        assert_eq!(sent["count"], 1, "{sent}");
        let sent = asked(
            host,
            "ChangeNotationLibrary",
            json!({"session": session, "change": {"type": "Send", "value": {"names": ["speed"]}}}),
        );
        assert_eq!(sent["count"], 1, "{sent}");
        assert!(std::fs::read_to_string(&entries).expect("there").contains("@book{a,"));

        let view = asked(host, "Library", json!({"session": session, "reload": true}));
        assert_eq!(
            (&view["entries"][0]["key"], &view["entries"][0]["in_document"]),
            (&json!("a"), &json!(true)),
            "{view}"
        );
        assert_eq!(view["keywords"][0]["keyword"], "waves", "{view}");
        let view = asked(host, "NotationLibrary", json!({"session": session, "reload": true}));
        assert_eq!(view["entries"].as_array().map(Vec::len), Some(1), "{view}");
        // A library that is not there is said, and is not a panic of the window.
        let missing = home.join("nowhere/lost.bib");
        asked(host, "ChooseLibrary", json!({"session": session, "kind": "Bibliography", "path": missing}));
        let view = asked(host, "Library", json!({"session": session, "reload": true}));
        assert_eq!(view["entries"].as_array().map(Vec::len), Some(0), "{view}");
    });
}

#[test]
fn a_misspelt_word_of_a_document_is_corrected_ignored_and_learnt() {
    at_home("a_misspelt_word_of_a_document_is_corrected_ignored_and_learnt", |host, home| {
        let session = document(host, home, "The tnak is ful of watr.\n");
        let found = once(|| asked(host, "NextMisspelt", json!({"session": session, "forward": true})));
        let at = json!({"type": "Document", "value": found["start"]});
        let offered = asked(host, "Suggest", json!({"session": session, "at": at}));
        assert!(offered["suggestions"].as_array().is_some_and(|words| words.contains(&json!("tank"))), "{offered}");
        call(host, "ReplaceWord", json!({"session": session, "at": at, "with": "tank"}));
        assert_eq!(source(host, session), "The tank is ful of watr.\n");
        assert_eq!(call(host, "IgnoreWordInDocument", json!({"session": session, "word": "ful"}))["type"], "Done");
        assert_eq!(call(host, "AddWordToDictionary", json!({"session": session, "word": "watr"}))["type"], "Done");
        let next = asked(host, "NextMisspelt", json!({"session": session, "forward": true}));
        assert_eq!(next, Value::Null, "nothing is left to correct");
        let list = std::fs::read_to_string(home.join("paper/spelling.txt")).expect("the list of the document");
        assert!(list.contains("ful") && !list.contains("watr"), "{list}");
        let folder = asked(host, "DictionaryFolder", json!({"session": session}));
        assert!(folder.as_str().is_some_and(|path| path.starts_with(&*home.to_string_lossy())), "{folder}");
    });
}

#[test]
fn a_misspelt_word_of_a_presentation_is_corrected_ignored_and_learnt() {
    at_home("a_misspelt_word_of_a_presentation_is_corrected_ignored_and_learnt", |host, home| {
        let path = home.join("talk.dks");
        asked(host, "CreatePresentation", json!({"path": path, "title": "The tnak is ful", "theme": "Ocean"}));
        let session =
            asked(host, "Open", json!({"path": path, "author": "Ana"}))["session"].as_u64().expect("a session");
        let model = asked(host, "SlidesModel", json!({"session": session}));
        let title = model["slides"][0]["elements"][0]["id"].clone();
        let element = json!({"element": title, "part": {"type": "Paragraph", "value": 0}});
        let at = json!({"type": "Slide", "value": {"site": {"type": "Element", "value": element}, "offset": 5}});
        once(|| asked(host, "Squiggles", json!({"session": session, "first": 0, "last": 0})));
        let offered = asked(host, "Suggest", json!({"session": session, "at": at}));
        assert_eq!((&offered["word"], &offered["misspelt"]), (&json!("tnak"), &json!(true)), "{offered}");
        call(host, "ReplaceWord", json!({"session": session, "at": at, "with": "tank"}));
        assert!(source(host, session).contains("The tank is ful"), "{}", source(host, session));

        // What is drawn is what was typeset last: the slides are waited for.
        let wrong = || {
            asked(host, "Settle", json!({"session": session}));
            asked(host, "Squiggles", json!({"session": session, "first": 0, "last": 0})).as_array().map(Vec::len)
        };
        assert_eq!(wrong(), Some(1), "ful");
        assert_eq!(call(host, "SetSpelling", json!({"session": session, "on": false}))["type"], "Done");
        assert_eq!(wrong(), Some(0), "nothing is underlined when the check is off");
        asked(host, "SetSpelling", json!({"session": session, "on": true}));
        assert_eq!(call(host, "AddWordToDictionary", json!({"session": session, "word": "ful"}))["type"], "Done");
        assert_eq!(wrong(), Some(0));
        let languages = asked(host, "Languages", json!({"session": session}));
        assert_eq!(languages.as_array().map(Vec::len), Some(1), "{languages}");
        // A place of a document in a presentation is refused, not taken for a slide.
        let wrong_place = json!({"type": "Document", "value": {"block": 1, "part": {"type": "Body"}, "offset": 0}});
        assert_eq!(call(host, "Suggest", json!({"session": session, "at": wrong_place}))["type"], "Failed");
    });
}

/// A picture Typst reads.
const PICTURE: &str =
    "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'><rect width='9' height='9'/></svg>";

/// Asks something of the libraries, and gives the reply of the manager.
fn manager(host: &Host, kind: &str, value: Value) -> Value {
    asked(host, "Manager", json!({"type": kind, "value": value}))
}

#[test]
fn a_picture_goes_from_a_document_to_the_library_and_from_it_to_a_presentation() {
    at_home("a_picture_goes_from_a_document_to_the_library_and_from_it_to_a_presentation", |host, home| {
        let text = "+++\n[[pictures]]\nfile = \"figures/tank.svg\"\ncaption = \"The tank.\"\ncredit = \"Ana\"\n+++\n\nWords.\n";
        let paper = document(host, home, text);
        std::fs::create_dir_all(home.join("paper/figures")).expect("made");
        std::fs::write(home.join("paper/figures/tank.svg"), PICTURE).expect("written");
        let send = |file: &str| json!({"session": paper, "file": file, "texts": {"alt": "A tank.", "caption": []}, "clash": "Ask"});
        // Without a library, the window is told so and nothing is written.
        assert_eq!(manager(host, "SendPicture", send("figures/tank.svg"))["type"], "NoLibrary");

        let path = home.join("Pictures/pictures.toml");
        let library = json!({"kind": "Pictures", "path": path});
        assert_eq!(call(host, "Manager", json!({"type": "Create", "value": library}))["type"], "Done");
        assert_eq!(call(host, "Manager", json!({"type": "Choose", "value": library}))["type"], "Done");
        let kept = manager(host, "SendPicture", send("figures/tank.svg"));
        assert_eq!(kept["value"], json!({"file": "tank.svg", "how": "New", "differ": []}));
        let refused = call(host, "Manager", json!({"type": "SendPicture", "value": send("../../secret.svg")}));
        assert_eq!(refused["type"], "Failed");

        let opened = manager(host, "Open", json!({"kind": "Pictures", "path": null}));
        let session = opened["value"]["session"].clone();
        let seen = manager(host, "Pictures", json!({"session": session}));
        let first = &seen["value"]["pictures"][0];
        assert_eq!(
            (&first["caption"], &first["credit"], &first["alt"]),
            (&json!("The tank."), &json!("Ana"), &json!("A tank."))
        );
        let small = manager(host, "SmallPicture", json!({"session": session, "file": "tank.svg"}));
        assert!(small["value"].as_str().expect("drawn").starts_with("iVBOR"), "a PNG in base64");
        assert!(manager(host, "SmallPicture", json!({"session": session, "file": "gone.svg"}))["value"].is_null());

        let talk = home.join("talk");
        asked(host, "CreatePresentation", json!({"path": talk, "title": "Waves", "theme": "Ocean", "author": "Ana"}));
        let shown = asked(host, "Open", json!({"path": talk, "author": "Ana"}))["session"].as_u64().expect("a session");
        let given = json!({"session": session, "names": ["tank.svg"], "place": talk, "clash": "Ask", "insert": true});
        assert_eq!(manager(host, "Use", given)["type"], "Used");
        let text = source(host, shown);
        assert!(text.contains("figures/tank.svg") && text.contains("credit = \"Ana\""), "{text}");
        assert!(talk.join("figures/tank.svg").is_file());

        // The library knows its picture among those of the presentation, whatever its name is there.
        let there =
            |place: &Path| manager(host, "PicturesIn", json!({"session": session, "place": place}))["value"].clone();
        assert_eq!(there(&talk), json!(["tank.svg"]));

        // What the library says since is told to who asks, and changes nothing in the document.
        let there = |file: &str| {
            manager(host, "PictureThere", json!({"session": shown, "file": file, "caption": []}))["value"].clone()
        };
        let same = there("figures/tank.svg");
        assert_eq!((&same["file"], &same["differs"]["credit"]["author"]), (&json!("tank.svg"), &json!("")));
        assert_eq!(same["differs"]["caption"], json!([]));
        let texts = json!({"caption": "The long tank.", "credit": "Ana"});
        let change = json!({"type": "Set", "value": {"file": "tank.svg", "texts": texts}});
        manager(host, "ChangePictures", json!({"session": session, "change": change}));
        let other = there("figures/tank.svg")["differs"].clone();
        assert!(other["caption"].to_string().contains("long tank"), "{other}");
        assert_eq!(other["credit"]["author"], "", "both say the same");
        assert!(!source(host, shown).contains("long"));
        assert!(there("figures/other.svg").is_null());
    });
}

#[test]
fn the_caption_under_a_figure_goes_to_the_library_and_a_credit_the_license_asks_for_is_printed() {
    at_home(
        "the_caption_under_a_figure_goes_to_the_library_and_a_credit_the_license_asks_for_is_printed",
        |host, home| {
            let text =
                "+++\n[[pictures]]\nfile = \"tank.svg\"\ncredit = \"Ana\"\nlicense = \"CC BY 4.0\"\n+++\n\nWords.\n";
            let paper = document(host, home, text);
            std::fs::write(home.join("paper/tank.svg"), PICTURE).expect("written");
            let library = json!({"kind": "Pictures", "path": home.join("Pictures/pictures.toml")});
            assert_eq!(call(host, "Manager", json!({"type": "Create", "value": library}))["type"], "Done");
            assert_eq!(call(host, "Manager", json!({"type": "Choose", "value": library}))["type"], "Done");
            let caption = json!(decker_text::Text::plain("The tank."));
            let send =
                json!({"session": paper, "file": "tank.svg", "texts": {"alt": "", "caption": caption}, "clash": "Ask"});
            assert_eq!(manager(host, "SendPicture", send)["value"]["how"], "New");
            let kept = std::fs::read_to_string(home.join("Pictures/pictures.toml")).expect("read");
            assert!(kept.contains("caption = \"The tank.\""), "{kept}");
            // The caption under the figure is that of the library: nothing is offered.
            let there = json!({"session": paper, "file": "tank.svg", "caption": caption});
            assert_eq!(manager(host, "PictureThere", there)["value"]["differs"]["caption"], json!([]));

            let session = manager(host, "Open", json!({"kind": "Pictures", "path": null}))["value"]["session"].clone();
            let place = home.join("paper");
            asked(host, "Input", json!({"session": paper, "input": {"type": "SelectAll"}}));
            let given =
                json!({"session": session, "names": ["tank.svg"], "place": place, "clash": "Ask", "insert": true});
            assert_eq!(manager(host, "Use", given)["value"]["credited"], true);
            assert!(source(host, paper).contains("credit=\"under\""), "{}", source(host, paper));

            let slides = |name: &str| {
                let talk = home.join(name);
                asked(
                    host,
                    "CreatePresentation",
                    json!({"path": talk, "title": "Waves", "theme": "Ocean", "author": "Ana"}),
                );
                let shown =
                    asked(host, "Open", json!({"path": talk, "author": "Ana"}))["session"].as_u64().expect("a session");
                let given =
                    json!({"session": session, "names": ["tank.svg"], "place": talk, "clash": "Ask", "insert": true});
                let credited = manager(host, "Use", given)["value"]["credited"].clone();
                (credited, source(host, shown).contains("credit = \"under\""))
            };
            assert_eq!(slides("asked"), (json!(true), true));
            // Without such a license the credit waits for the person.
            let texts = json!({"credit": "Ana", "license": "CC0"});
            let change = json!({"type": "Set", "value": {"file": "tank.svg", "texts": texts}});
            manager(host, "ChangePictures", json!({"session": session, "change": change}));
            assert_eq!(slides("free"), (json!(false), false));
        },
    );
}
