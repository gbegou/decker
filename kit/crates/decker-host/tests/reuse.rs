//! Slides and layouts of another presentation through the host, in JSON: from a file that is
//! open elsewhere, through a file of layouts, into a file.

use std::path::{Path, PathBuf};

use decker_host::{Area, Call, Host};
use serde_json::{json, Value};

/// A host that keeps its working folders in a temporary folder.
fn host(home: &Path) -> Host {
    Host::new(|_| {}).with_area(Area::at(&home.join("area")))
}

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, kind: &str, value: Value) -> Value {
    let call: Call = serde_json::from_value(json!({"type": kind, "value": value})).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Makes a presentation file and opens it.
fn talk(host: &Host, home: &Path, name: &str, theme: &str) -> (PathBuf, u64) {
    let path = home.join(name);
    let made = call(host, "CreatePresentation", json!({"path": path, "title": name, "theme": theme}));
    assert_eq!(made["type"], "Done", "{made}");
    (path.clone(), open(host, &path))
}

/// Opens a file and gives the number of its session.
fn open(host: &Host, path: &Path) -> u64 {
    let opened = call(host, "Open", json!({"path": path, "author": "Ana"}));
    opened["value"]["session"].as_u64().unwrap_or_else(|| panic!("{opened}"))
}

/// The source of an open presentation.
fn source(host: &Host, session: u64) -> String {
    call(host, "Source", json!({"session": session}))["value"].as_str().expect("text").to_string()
}

#[test]
fn slides_come_from_a_file_open_elsewhere_and_are_saved_with_it() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (theirs, from) = talk(&host, home.path(), "Théorie.dks", "Desert");
    let picture = home.path().join("tank.svg");
    std::fs::write(&picture, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>").expect("written");
    let added = call(&host, "AddPicture", json!({"session": from, "path": picture}));
    let text = source(&host, from)
        + &format!("\n[[slides.elements]]\ntype = \"picture\"\nrect = [0, 0, 90, 90]\nsource = {}\n", added["value"]);
    call(&host, "SetSource", json!({"session": from, "text": text}));
    let saved = call(&host, "Save", json!({"session": from}));
    assert_eq!(saved["type"], "Done", "{saved}");

    let seen = call(&host, "SlidesOverview", json!({"path": theirs}));
    assert_eq!(seen["value"]["slides"][0]["title"], "Théorie.dks", "{}", seen["type"]);

    let (ours, session) = talk(&host, home.path(), "Exposé.dks", "Ocean");
    let bring = json!({"session": session, "path": theirs, "slides": [0], "formatting": "Theirs"});
    let brought = call(&host, "SlidesBring", bring);
    assert_eq!(brought["type"], "SlidesBrought", "{brought}");
    assert_eq!(brought["value"]["missing"], json!([]));
    call(&host, "Save", json!({"session": session}));
    call(&host, "Close", json!({"session": session}));
    let again = open(&host, &ours);
    let text = source(&host, again);
    assert!(text.contains("Desert") && text.contains("figures/tank.svg"), "{text}");
    let folder = home.path().join("unpacked");
    decker_container::unpack(&ours, &folder).expect("unpacked");
    assert!(folder.join("figures/tank.svg").is_file(), "the picture is in the file");
}

#[test]
fn layouts_are_saved_applied_and_started_from() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (_, from) = talk(&host, home.path(), "theirs.dks", "Desert");
    let layouts = home.path().join("Laboratoire.dkl");
    for _ in 0..2 {
        // The second time replaces the first.
        let saved = call(&host, "LayoutsSave", json!({"session": from, "path": layouts}));
        assert_eq!(saved["type"], "Done", "{saved}");
    }
    let refused = call(&host, "LayoutsSave", json!({"session": from, "path": home.path().join("theirs.dks")}));
    assert_eq!(refused["type"], "Failed", "a presentation is not replaced by layouts");

    let (_, session) = talk(&host, home.path(), "ours.dks", "Ocean");
    let applied = call(&host, "LayoutsApply", json!({"session": session, "path": layouts}));
    assert_eq!(applied["type"], "SlidesBrought", "{applied}");
    let text = source(&host, session);
    assert!(text.contains("Desert") && !text.contains("Ocean"), "{text}");

    let new = home.path().join("new.dks");
    let made = call(&host, "CreateWithLayouts", json!({"path": new, "title": "Tides", "layouts": layouts}));
    assert_eq!(made["type"], "Done", "{made}");
    let text = source(&host, open(&host, &new));
    assert!(text.contains("Desert") && text.contains("Tides"), "{text}");

    let opened = call(&host, "Open", json!({"path": layouts, "author": "Ana"}));
    assert!(opened["value"].as_str().is_some_and(|why| why.contains("holds layouts")), "{opened}");
    let nothing = call(&host, "SlidesOverview", json!({"path": home.path().join("lost.dks")}));
    assert_eq!(nothing["type"], "Failed");
}

#[test]
fn a_picture_is_measured_as_typst_does() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (_, session) = talk(&host, home.path(), "talk.dks", "Ocean");
    let svg = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI0MCIgaGVpZ2h0PSIyMCIvPg==";
    let path = call(&host, "PutPicture", json!({"session": session, "name": "wave.svg", "data": svg}));
    let size = call(&host, "SlidesPictureSize", json!({"session": session, "source": path["value"]}));
    let (width, height) = (size["value"]["width"].as_f64(), size["value"]["height"].as_f64());
    assert_eq!(width.zip(height).map(|(width, height)| width / height), Some(2.0), "{size}");
    let none = call(&host, "SlidesPictureSize", json!({"session": session, "source": "lost.png"}));
    assert_eq!(none["value"], json!(null));
}

/// Each change told as `before>after`, from ranks and what happened.
fn told(compared: &Value) -> Vec<String> {
    let rank = |slide: &Value| slide["rank"].as_u64().map_or("-".to_string(), |rank| rank.to_string());
    let told = |change: &Value| {
        let word = |name: &str| if change[name] == true { format!(" {name}") } else { String::new() };
        format!("{}>{}{}{}", rank(&change["before"]), rank(&change["after"]), word("changed"), word("moved"))
    };
    let changes = compared["value"]["changes"].as_array().unwrap_or_else(|| panic!("{compared}"));
    changes.iter().map(told).collect()
}

/// A slide with a title, and a picture when one is given.
fn slide(title: &str, picture: Option<&Value>) -> String {
    let text = format!(
        "\n[[slides]]\n[[slides.elements]]\ntype = \"text\"\nrect = [40, 40, 600, 80]\n\
         [[slides.elements.paragraphs]]\ntext = \"{title}\"\n"
    );
    let picture = picture
        .map(|name| format!("[[slides.elements]]\ntype = \"picture\"\nrect = [40, 200, 90, 90]\nsource = {name}\n"));
    text + &picture.unwrap_or_default()
}

#[test]
fn the_slides_changed_since_a_version_are_told_with_their_pages() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (_, talk) = talk(&host, home.path(), "Tides.dks", "Desert");
    let picture = home.path().join("tank.svg");
    let square = |side: u32| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"9\"/>");
    std::fs::write(&picture, square(9)).expect("written");
    let added = call(&host, "AddPicture", json!({"session": talk, "path": picture}));
    let first = source(&host, talk);
    let set = |text: String| {
        call(&host, "SetSource", json!({"session": talk, "text": text}));
    };
    let version = |note: &str| {
        let signer = json!({"name": "Ana", "email": ""});
        let saved = call(&host, "SaveVersion", json!({"session": talk, "note": note, "signer": signer}));
        saved["value"]["versions"][0]["id"].clone()
    };
    let compare = |from: &Value, to: &Value| {
        let compared = call(&host, "CompareSlides", json!({"session": talk, "version": from, "later": to}));
        assert_eq!(compared["type"], "SlidesCompared", "{compared}");
        compared
    };
    set(first.clone() + &slide("The moon pulls", None) + &slide("The tank", Some(&added["value"])));
    let one = version("As sent");
    assert_eq!(told(&compare(&one, &Value::Null)), Vec::<String>::new());

    // A slide is added in the present state, which is not saved: it counts too.
    set(first.clone()
        + &slide("The sun pulls", None)
        + &slide("Winds blow over all of this", None)
        + &slide("The tank", Some(&added["value"])));
    let compared = compare(&one, &Value::Null);
    assert_eq!(told(&compared), ["1>1 changed", "->2"]);
    assert_eq!(compared["value"]["design"], false, "{compared}");
    let change = &compared["value"]["changes"][0];
    assert_eq!(
        (&change["before"]["title"], &change["after"]["title"]),
        (&json!("The moon pulls"), &json!("The sun pulls"))
    );
    let svg = |side: &str| change[side]["page"]["svg"].as_str().expect("a page").to_string();
    assert!(svg("before").contains("<svg") && svg("before") != svg("after"));

    // Two versions, either way.
    let two = version("After the meeting");
    assert_eq!(told(&compare(&one, &two)), ["1>1 changed", "->2"]);
    assert_eq!(told(&compare(&two, &one)), ["1>1 changed", "2>-"]);

    let unknown = call(&host, "CompareSlides", json!({"session": talk, "version": "0000", "later": null}));
    assert_eq!(unknown["type"], "Failed", "{unknown}");
    // Nothing is left of the folders the versions were read in.
    let left = std::fs::read_dir(home.path().join("area")).expect("the area").flatten();
    let left = left.filter(|entry| entry.file_name().to_string_lossy().starts_with("scratch"));
    assert_eq!(left.count(), 0);
}

#[test]
fn a_layout_has_a_picture_with_words_in_its_places() {
    let home = tempfile::tempdir().expect("a folder");
    let host = host(home.path());
    let (_, session) = talk(&host, home.path(), "Talk.dks", "Ocean");
    let words = json!({"title": "Title", "subtitle": "Subtitle", "heading": "Heading", "points": ["First", "Second"]});
    let asked = call(&host, "LayoutPictures", json!({"session": session, "words": words}));
    let pictures = asked["value"].as_array().unwrap_or_else(|| panic!("{asked}")).clone();
    let names: Vec<_> = pictures.iter().map(|one| one["name"].as_str().expect("a name").to_string()).collect();
    let layouts = ["Title slide", "Title and content", "Section", "Two content", "Comparison", "Title only", "Blank"];
    assert_eq!(names, [&layouts[..], &["Ocean"]].concat());
    // More words, more letters drawn: the pictures of the layouts are not the same.
    let letters = |rank: usize| pictures[rank]["page"]["svg"].as_str().expect("a page").matches("<use").count();
    assert!(letters(1) > letters(5) && letters(5) > letters(6), "{} {} {}", letters(1), letters(5), letters(6));
    let closed = call(&host, "LayoutPictures", json!({"session": 99, "words": words}));
    assert_eq!(closed["type"], "Failed");
}
