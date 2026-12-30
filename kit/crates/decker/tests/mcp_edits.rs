//! `decker mcp`: every edit of slides it offers, and what a text refers to (entries, notations,
//! labels, pictures, layouts, macros), listed and changed through the real command.

mod assistant;

use assistant::{id_before, sample_talk, text_of, Server};
use serde_json::{json, Value};

/// The ids of the slides of `talk`, in order, from what the outline says.
fn slides(server: &mut Server) -> Vec<u64> {
    let outline = server.text("outline", json!({"document": "talk"}));
    let id = |line: &str| line.split_once('[')?.1.split_once(']')?.0.parse().ok();
    outline.lines().map(|line| id(line).unwrap_or_else(|| panic!("no id in {line}"))).collect()
}

/// Makes edits on `talk`, which must succeed.
fn edit(server: &mut Server, edits: Value) -> Value {
    let done = server.data("edit_presentation", json!({"document": "talk", "label": "Edit", "edits": edits}));
    assert_eq!(done["errors"], json!([]), "{done}");
    done
}

#[test]
fn slides_and_elements_are_copied_moved_grouped_and_removed_one_undo_each() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &["--allow", "export"]);
    let first = slides(&mut server);
    assert_eq!(first.len(), 3);
    let before = server.text("read", json!({"document": "talk"}));

    // Each kind of edit, then its undo: the talk is as it was.
    let moved = edit(&mut server, json!([{"op": "move_slides", "slides": [first[2]], "after": 0}]));
    assert_eq!(moved["errors"], json!([]));
    assert_eq!(slides(&mut server), [first[2], first[0], first[1]]);
    server.text("undo", json!({"document": "talk"}));
    edit(&mut server, json!([{"op": "duplicate_slide", "slide": first[0]}]));
    let copied = slides(&mut server);
    assert_eq!((copied.len(), copied[0], copied[2]), (4, first[0], first[1]), "the copy is after its slide");
    server.text("undo", json!({"document": "talk"}));
    edit(&mut server, json!([{"op": "remove_slides", "slides": [first[0], first[2]]}]));
    assert_eq!(slides(&mut server), [first[1]]);
    let why = server.refusal(
        "edit_presentation",
        json!({"document": "talk", "label": "x", "edits": [{"op": "remove_slides", "slides": [first[1]]}]}),
    );
    assert!(why.contains("at least one slide"), "{why}");
    server.text("undo", json!({"document": "talk"}));
    assert_eq!(server.text("read", json!({"document": "talk"})), before);

    // Elements: added behind, changed, grouped, moved to another slide, taken apart, removed.
    let added = edit(
        &mut server,
        json!([{"op": "add_elements", "slide": first[1], "elements": [
            {"type": "shape", "shape": "Rectangle", "rect": [100, 100, 50, 40]},
            {"type": "text", "rect": [200, 100, 300, 40], "text": "Beside it"},
        ]}]),
    );
    let ids: Vec<u64> =
        added["added"].as_array().expect("the new ones").iter().filter_map(|one| one["id"].as_u64()).collect();
    assert_eq!(ids.len(), 2, "{added}");
    edit(&mut server, json!([{"op": "change_element", "element": ids[1], "set": {"text": "Beside *it*"}}]));
    let grouped = edit(&mut server, json!([{"op": "group", "elements": ids}]));
    let group = grouped["added"][0]["id"].as_u64().unwrap_or_else(|| panic!("{grouped}"));
    edit(&mut server, json!([{"op": "move_elements", "elements": [group], "slide": first[0]}]));
    let there = server.text("read", json!({"document": "talk", "ids": [first[0]]}));
    assert!(there.contains("Beside *it*"), "{there}");
    edit(&mut server, json!([{"op": "ungroup", "element": group}]));
    let there = server.text("read", json!({"document": "talk", "ids": [ids[1]]}));
    assert!(there.contains("200") && there.contains("Beside *it*"), "it keeps its place: {there}");
    edit(&mut server, json!([{"op": "remove_elements", "elements": ids}]));
    for _ in 0..6 {
        server.text("undo", json!({"document": "talk"}));
    }
    assert_eq!(server.text("read", json!({"document": "talk"})), before);
    server.end();
}

#[test]
fn the_title_block_the_notes_and_the_design_are_changed_and_a_wrong_name_says_the_right_ones() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &[]);
    let slide = slides(&mut server)[1];
    edit(
        &mut server,
        json!([
            {"op": "change_presentation", "set": {"title": "Tides"}},
            {"op": "change_slide", "slide": slide, "set": {"notes": "Breathe.", "layout": "Title slide"}},
            {"op": "change_design", "name": "Ocean", "set": {"background": "#102030"}},
        ]),
    );
    server.text("save", json!({"document": "talk"}));
    let written = std::fs::read_to_string(home.path().join("talk/presentation.toml")).expect("the file");
    for kept in ["title = \"Tides\"", "notes = \"Breathe.\"", "background = \"#102030\""] {
        assert!(written.contains(kept), "{kept} is not in {written}");
    }
    for (edit, says) in [
        (json!({"op": "change_slide", "slide": slide, "set": {"layout": "Nope"}}), "Title and content"),
        (json!({"op": "change_presentation", "set": {"bibliography": []}}), "edit_references"),
        (json!({"op": "add_slide", "layout": "Title slide", "fill": {"boody": "x"}}), "subtitle"),
        (json!({"op": "add_elements", "slide": slide, "elements": [{"type": "text", "text": "x"}]}), "rect"),
        (json!({"op": "move_slides", "slides": [slide], "after": slide}), "themselves"),
        (json!({"op": "change_element", "element": 99999, "set": {}}), "99999"),
    ] {
        let why = server.refusal("edit_presentation", json!({"document": "talk", "label": "x", "edits": [edit]}));
        assert!(why.contains(says), "{edit}: {why}");
    }
    server.end();
}

#[test]
fn a_color_is_given_by_its_name_in_the_theme() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &[]);
    let slide = slides(&mut server)[1];
    let shape = |fill: &str| {
        let element = json!({"type": "shape", "shape": "Rectangle", "rect": [100, 100, 50, 40], "fill": fill});
        json!([{"op": "add_elements", "slide": slide, "elements": [element]}])
    };
    edit(&mut server, shape("accent"));
    server.text("save", json!({"document": "talk"}));
    let written = std::fs::read_to_string(home.path().join("talk/presentation.toml")).expect("the file");
    assert!(written.contains("fill = \"accent\""), "{written}");
    let why = server.refusal("edit_presentation", json!({"document": "talk", "label": "x", "edits": shape("teal")}));
    assert!(why.contains("accent"), "the names are said: {why}");
    server.end();
}

#[test]
fn what_a_document_can_refer_to_is_listed_and_a_notation_set_by_name_is_printed_and_exported() {
    let home = tempfile::tempdir().expect("a folder");
    let folder = home.path().join("paper");
    std::fs::create_dir(&folder).expect("made");
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/tank.png");
    std::fs::copy(sample, folder.join("tank.png")).expect("copied");
    std::fs::write(
        folder.join("document.md"),
        "+++\nbibliography = [\"r.bib\"]\n+++\n\n# One {#sec:one}\n\n![A tank.](tank.png){#fig:tank}\n",
    )
    .expect("written");
    std::fs::write(folder.join("r.bib"), "@book{lamb, title = {Hydrodynamics}, author = {Lamb}, year = 1932}\n")
        .expect("written");
    let mut server = Server::start(home.path(), &["--allow", "export"]);
    let list =
        |server: &mut Server, what: &str| server.text("list_references", json!({"document": "paper", "what": what}));
    assert!(list(&mut server, "entries").contains("@lamb — Lamb, Hydrodynamics 1932"));
    let labels = list(&mut server, "labels");
    assert!(labels.contains("@sec:one") && labels.contains("@fig:tank"), "{labels}");
    assert_eq!(list(&mut server, "pictures"), "tank.png");
    assert!(list(&mut server, "layouts").contains("IEEE"));
    assert!(list(&mut server, "layout").contains("page:"));
    assert!(list(&mut server, "notations").contains("none"));

    // A symbol without its LaTeX, as an assistant most often gives it.
    let change = |server: &mut Server, change: Value| {
        server.text("edit_references", json!({"document": "paper", "change": change}))
    };
    change(&mut server, json!({"op": "set_notation", "name": "vel", "symbol": "bold(u)", "description": "Velocity"}));
    change(
        &mut server,
        json!({"op": "set_notation", "name": "dns", "short": "DNS", "long": "direct numerical simulation"}),
    );
    let notations = list(&mut server, "notations");
    assert!(notations.contains("#vel — bold(u) — Velocity") && notations.contains("@dns — DNS"), "{notations}");
    let edited = server.data(
        "edit_document",
        json!({"document": "paper", "label": "Use", "edits": [
            {"op": "insert", "markdown": "The speed $#vel = 0$ of a @dns."}]}),
    );
    assert_eq!(edited["errors"], json!([]), "{edited}");
    let checked = server.data("check", json!({"document": "paper"}));
    assert!(checked["problems"].as_array().is_some_and(Vec::is_empty), "{checked}");
    server.text("export", json!({"document": "paper", "format": "latex", "to": "tex"}));
    let commands = std::fs::read_dir(home.path().join("tex")).expect("exported").flatten();
    let all: String = commands
        .filter(|one| one.path().extension().is_some_and(|end| end == "tex"))
        .map(|one| std::fs::read_to_string(one.path()).expect("text"))
        .collect();
    assert!(all.contains("\\vel") && all.contains("\\boldsymbol{u}") || all.contains("\\bm{u}"), "{all}");

    // One with an argument needs both its forms.
    let norm = json!({"op": "set_notation", "name": "norm", "symbol": "lr(|| #1 ||)"});
    let why = server.refusal("edit_references", json!({"document": "paper", "change": norm}));
    assert!(why.contains("LaTeX"), "{why}");
    change(&mut server, json!({"op": "set_notation", "name": "norm", "symbol": "lr(|| #1 ||)", "latex": "\\|#1\\|"}));

    change(&mut server, json!({"op": "remove_notation", "name": "vel"}));
    assert!(!list(&mut server, "notations").contains("#vel"));
    change(&mut server, json!({"op": "remove_entry", "key": "lamb"}));
    assert!(list(&mut server, "entries").contains("none"));
    let not_bibtex = json!({"op": "add_entries", "bibtex": "Lamb 1932"});
    let why = server.refusal("edit_references", json!({"document": "paper", "change": not_bibtex}));
    assert!(why.contains("BibTeX"), "{why}");
    server.end();
}

#[test]
fn a_field_the_list_of_the_tools_only_names_is_described_when_asked() {
    let home = tempfile::tempdir().expect("a folder");
    let mut server = Server::start(home.path(), &[]);
    let said = server.text("describe_fields", json!({"of": "element"}));
    let schema: serde_json::Value = serde_json::from_str(&said).expect("a schema");
    assert_eq!(schema["properties"]["reveal"]["description"], "That it comes part by part.");
    assert_eq!(schema["properties"]["steps"]["items"]["properties"]["at"]["type"], "integer");
    assert!(server.text("describe_fields", json!({"of": "slide"})).contains("transition"));
    assert!(server.text("describe_fields", json!({"of": "presentation"})).contains("anonymous"));
    server.end();
}

#[test]
fn a_talk_gets_its_entries_its_pictures_and_lists_its_layouts() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &[]);
    let list =
        |server: &mut Server, what: &str| server.text("list_references", json!({"document": "talk", "what": what}));
    let entries = "@book{lamb, title = {Hydrodynamics}, author = {Lamb}, year = 1932}";
    let said =
        server.text("edit_references", json!({"document": "talk", "change": {"op": "add_entries", "bibtex": entries}}));
    assert!(said.contains("[@lamb]"), "{said}");
    assert!(list(&mut server, "entries").contains("@lamb"));
    let why =
        server.refusal("edit_references", json!({"document": "talk", "change": {"op": "remove_entry", "key": "lamb"}}));
    assert!(why.contains("in the app"), "{why}");
    assert!(list(&mut server, "layouts").contains("\"Title and content\""));
    assert!(!list(&mut server, "notations").is_empty());
    let result = server.call("list_references", json!({"document": "talk", "what": "labels"}));
    assert!(text_of(&result).contains("no labels"), "{result}");

    let svg =
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><rect width=\"9\" height=\"9\"/></svg>";
    let said = server.text("add_picture", json!({"document": "talk", "svg": svg, "name": "../../cell.svg"}));
    assert!(!said.contains(".."), "a name never leads out of the folder: {said}");
    assert!(!home.path().join("cell.svg").exists() && !home.path().parent().expect("above").join("cell.svg").exists());
    assert!(list(&mut server, "pictures").contains("cell.svg"));
    let outline = server.text("outline", json!({"document": "talk"}));
    assert!(id_before(&outline, "The moon") > 0);
    server.end();
}

#[test]
fn a_notation_changed_by_an_assistant_keeps_what_the_other_language_says() {
    let home = tempfile::tempdir().expect("a folder");
    let folder = home.path().join("paper");
    std::fs::create_dir(&folder).expect("made");
    std::fs::write(folder.join("document.md"), "The depth $depth$.\n").expect("written");
    let file = folder.join("notations.toml");
    std::fs::write(
        &file,
        "languages = [\"en\", \"fr\"]\n\n[notations.depth]\nsymbol = { latex = 'h', typst = 'h' }\n\
         description = { en = \"Depth\", fr = \"Profondeur\" }\n",
    )
    .expect("written");
    let mut server = Server::start(home.path(), &[]);
    let change = json!({"op": "set_notation", "name": "depth", "symbol": "H", "description": "Depth at rest"});
    server.text("edit_references", json!({"document": "paper", "change": change}));
    let written = std::fs::read_to_string(&file).expect("the notations");
    for kept in ["Depth at rest", "Profondeur", "symbol = \"H\""] {
        assert!(written.contains(kept), "{kept} is not in {written}");
    }
    server.end();
}

#[test]
fn an_edition_of_a_talk_is_exported_with_its_slides_alone() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    let mut server = Server::start(home.path(), &["--allow", "export"]);
    let first = slides(&mut server)[0];
    edit(&mut server, json!([{"op": "change_slide", "slide": first, "set": {"only": ["draft"]}}]));
    let written = |server: &mut Server, to: &str, edition: &str| {
        server.text("export", json!({"document": "talk", "format": "svg", "to": to, "edition": edition}));
        std::fs::read_dir(home.path().join(to)).expect("a folder").count()
    };
    assert_eq!(written(&mut server, "all", "all") - written(&mut server, "handout", "handout"), 1);
    let short = json!({"document": "talk", "format": "svg", "to": "short", "edition": "short"});
    assert!(server.refusal("export", short).contains("no edition \"short\""));
    server.end();
}

#[test]
fn every_format_offered_is_written_where_it_was_asked() {
    let home = tempfile::tempdir().expect("a folder");
    sample_talk(&home.path().join("talk"));
    std::fs::create_dir(home.path().join("paper")).expect("made");
    std::fs::write(home.path().join("paper/document.md"), "# One\n\nWords, $a^2$.\n").expect("written");
    let mut server = Server::start(home.path(), &["--allow", "export"]);
    // What each format writes: a file, or a folder and a file that must be in it.
    for (document, format, to, holds) in [
        ("paper", "pdf", "one.pdf", ""),
        ("paper", "word", "one.docx", ""),
        ("paper", "latex", "one-latex", "main.tex"),
        ("paper", "pandoc", "one-pandoc", "main.md"),
        ("paper", "typst_project", "one-typst", "main.typ"),
        ("talk", "pdf", "two.pdf", ""),
        ("talk", "powerpoint", "two.pptx", ""),
        ("talk", "layouts", "two.dkl", ""),
        ("talk", "typst_project", "two-typst", "main.typ"),
        ("talk", "png", "two-png", "slide-01.png"),
        ("talk", "svg", "two-svg", "slide-01.svg"),
    ] {
        server.text("export", json!({"document": document, "format": format, "to": to}));
        let written = if holds.is_empty() { home.path().join(to) } else { home.path().join(to).join(holds) };
        let size = std::fs::metadata(&written).unwrap_or_else(|_| {
            let there = std::fs::read_dir(home.path().join(to))
                .map(|all| all.flatten().map(|one| one.file_name()).collect::<Vec<_>>());
            panic!("{format}: no {}; there is {there:?}", written.display())
        });
        assert!(size.is_file() && size.len() > 10, "{format}: {} is empty", written.display());
    }
    let paper = |asked: Value| json!({"document": "talk", "format": "pdf", "to": "paper.pdf", "pdf": asked});
    server.text("export", paper(json!({"slides_per_page": 6, "lines": true})));
    server.text("export", paper(json!({"per_click": true})));
    assert!(server.refusal("export", paper(json!({"per_click": true, "with_notes": true}))).contains("Choose one"));
    assert!(server.refusal("export", paper(json!({"slides_per_page": 3}))).contains("2, 4 or 6"));
    // The options of a PDF, for this file only.
    let pdf = |options: Value| json!({"document": "paper", "format": "pdf", "to": "two.pdf", "pdf": options});
    server.text("export", pdf(json!({"metadata": {"title": "Zebulon", "date": "2026-03-14"}, "pages": "1"})));
    let written = String::from_utf8_lossy(&std::fs::read(home.path().join("two.pdf")).expect("a PDF")).into_owned();
    assert!(written.contains("Zebulon") && written.contains("2026-03-14"));
    server.text("export", pdf(json!({"anonymous": true, "hide_authors": true})));
    let written = String::from_utf8_lossy(&std::fs::read(home.path().join("two.pdf")).expect("a PDF")).into_owned();
    assert!(!written.contains("Zebulon") && !written.contains("CreationDate"));
    assert!(server.refusal("export", pdf(json!({"standard": "ua-1"}))).contains("needs a title"));
    let both = pdf(json!({"anonymous": true, "metadata": {"title": "Zebulon"}}));
    assert!(server.refusal("export", both).contains("not both"));
    let word = json!({"document": "paper", "format": "word", "to": "two.docx", "pdf": {"pages": "1"}});
    assert!(server.refusal("export", word).contains("for a PDF"));
    // What is kept in the document, and in the presentation.
    let head = json!({"op": "set_head", "hide_authors": true, "file": {"anonymous": true, "subject": "Tides"},
        "pictures": [{"file": "tank.png", "credit": "Ana"}]});
    server.text("edit_document", json!({"document": "paper", "label": "File", "edits": [head]}));
    server.text("save", json!({"document": "paper"}));
    let source = std::fs::read_to_string(home.path().join("paper/document.md")).expect("the document");
    assert!(source.contains("file = \"tank.png\"\ncredit = \"Ana\""), "{source}");
    assert!(source.contains("hide_authors = true") && source.contains("subject = \"Tides\""), "{source}");
    let set = json!({"pdf_standard": "a-2b", "pdf_slides": "clicks", "file": {"title": "Zebulon"}});
    let edits = json!([{"op": "change_presentation", "set": set}]);
    server.text("edit_presentation", json!({"document": "talk", "label": "File", "edits": edits}));
    server.text("save", json!({"document": "talk"}));
    let source = std::fs::read_to_string(home.path().join("talk/presentation.toml")).expect("the presentation");
    assert!(source.contains("pdf_slides = \"clicks\"") && source.contains("title = \"Zebulon\""), "{source}");
    let why = server.refusal("export", json!({"document": "paper", "format": "pdf", "to": "one.sh"}));
    assert!(why.contains(".pdf"), "{why}");
    server.end();
}
