//! A chapter opened alone, through the host: from the folder of its document and from a `.dkw`
//! file, whose windows share one working folder; what is made of the whole document from there; and
//! what is refused.

use crate::place;
use std::path::{Path, PathBuf};

use decker_host::Host;
use serde_json::{json, Value};

use crate::place::{call, close, next, open, source, write, Place};

/// A document of two chapters in files, each on a page of its own after the title page.
const FILES: [(&str, &str); 3] = [
    (
        "document.md",
        "+++\ntitle = \"Tides\"\n[layout.headings]\nchapters = true\n+++\n\n\
         ::: {.chapter file=\"chapters/theory.md\"}\n:::\n\n::: {.chapter file=\"chapters/tank.md\"}\n:::\n",
    ),
    ("chapters/theory.md", "+++\nmain = \"../document.md\"\n+++\n\n# Theory\n\nLong waves.\n"),
    ("chapters/tank.md", "+++\nmain = \"../document.md\"\n+++\n\n# Tank\n\nDeep water.\n"),
];

/// Writes the document in a folder of the place.
fn thesis(place: &Place) -> PathBuf {
    let folder = place.path("thèse");
    std::fs::create_dir_all(folder.join("chapters")).expect("made");
    for (name, text) in FILES {
        std::fs::write(folder.join(name), text).expect("written");
    }
    folder
}

/// The same document as one file.
fn thesis_file(place: &Place, host: &Host) -> PathBuf {
    let (folder, file) = (thesis(place), place.path("thèse.dkw"));
    let session = open(host, &folder);
    let saved = call(host, json!({"type": "SaveAs", "value": {"session": session, "path": file}}));
    assert_eq!(saved, json!({"type": "Done"}));
    close(host, session);
    file
}

/// Opens a chapter, and gives the whole reply.
fn opened(host: &Host, path: &Path) -> Value {
    let opened = call(host, json!({"type": "Open", "value": {"path": path, "author": "Ana"}}));
    assert_eq!(opened["type"], "Opened", "{opened}");
    opened["value"].clone()
}

/// The number of a session just opened.
fn number(opened: &Value) -> u64 {
    opened["session"].as_u64().expect("a number")
}

/// The sentence of a call that is refused.
fn refused(reply: &Value) -> String {
    assert_eq!(reply["type"], "Failed", "{reply}");
    reply["value"].as_str().expect("a sentence").to_string()
}

/// How many pages a PDF has.
fn pages(path: &Path) -> usize {
    let bytes = std::fs::read(path).expect("the PDF");
    let text = String::from_utf8_lossy(&bytes);
    let count = text.split("<xmpTPg:NPages>").nth(1).and_then(|rest| rest.split('<').next());
    count.and_then(|count| count.parse().ok()).expect("a number of pages")
}

#[test]
fn the_reply_names_the_chapter_and_where_the_whole_document_is() {
    let place = Place::new();
    let (host, _received) = place.host();
    let folder = thesis(&place);
    let tank = opened(&host, &folder.join("chapters/tank.md"));
    assert_eq!(tank["chapter"]["file"], "chapters/tank.md");
    assert_eq!(tank["chapter"]["main"].as_str(), folder.join("document.md").to_str());
    assert_eq!(tank["folder"].as_str(), folder.to_str(), "the pictures are found from the main folder");
    assert_eq!(opened(&host, &folder)["chapter"], Value::Null);
}

#[test]
fn a_chapter_alone_and_its_document_are_two_places() {
    let place = Place::new();
    let (host, _received) = place.host();
    for whole in [thesis(&place), thesis_file(&place, &host)] {
        let asked = json!({"type": "ChapterPath", "value": {"path": whole, "chapter": "tank"}});
        let answer = call(&host, asked);
        assert_eq!(answer["type"], "Path", "{answer}");
        let tank = PathBuf::from(answer["value"].as_str().expect("a path"));
        let sessions = [open(&host, &whole), open(&host, &tank)];
        let places = host.opened_places();
        let whole = decker_session::full_path(&whole);
        assert_eq!(places[0].place, whole);
        assert_eq!(places[1].place, whole.join("chapters").join("tank.md"));
        sessions.into_iter().for_each(|session| close(&host, session));
    }
    let missing = json!({"type": "ChapterPath", "value": {"path": thesis(&place), "chapter": "sea"}});
    assert!(refused(&call(&host, missing)).contains("chapters/tank.md"));
}

#[test]
fn a_chapter_of_a_file_is_saved_in_the_file_beside_the_window_of_the_whole() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = thesis_file(&place, &host);
    let main = open(&host, &file);
    let tank = opened(&host, &file.join("chapters/tank.md"));
    assert_eq!(tank["chapter"]["main"].as_str(), file.to_str(), "what the person knows, not the working folder");
    assert_eq!(place.working_folders(), 1, "one folder for both windows");

    let tank = number(&tank);
    assert_eq!(write(&host, tank, "# Tank\n\nShallow water.\n"), json!({"type": "Done"}));
    close(&host, main);
    assert_eq!(place.working_folders(), 1, "the chapter still has it");
    assert_eq!(write(&host, tank, "# Tank\n\nShallow water, and salt.\n"), json!({"type": "Done"}));
    close(&host, tank);
    assert_eq!(place.working_folders(), 0);

    let again = open(&host, &file);
    let text = source(&host, again);
    assert!(text.contains("Long waves.") && text.contains("and salt."), "{text}");
}

#[test]
fn the_whole_of_a_file_can_be_opened_after_one_of_its_chapters() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = thesis_file(&place, &host);
    let tank = open(&host, &file.join("chapters/tank.md"));
    let main = open(&host, &file);
    close(&host, tank);
    assert_eq!(place.working_folders(), 1, "the whole still has it");
    let text = source(&host, main).replace("Long waves.", "Short waves.");
    assert_eq!(write(&host, main, &text), json!({"type": "Done"}));
    close(&host, main);
    assert_eq!(place.working_folders(), 0);
}

#[test]
fn unsaved_work_of_a_chapter_of_a_file_is_offered_with_that_chapter_and_not_with_the_whole() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = thesis_file(&place, &host);
    let path = file.join("chapters/tank.md");
    let tank = open(&host, &path);
    call(&host, json!({"type": "SetSource", "value": {"session": tank, "text": "# Tank\n\nNot saved.\n"}}));
    close(&host, tank);
    assert_eq!(place.working_folders(), 1, "it holds that work");

    let main = opened(&host, &file);
    assert_eq!(main["recovery"], false);
    let text = source(&host, number(&main)).replace("Long waves.", "Short waves.");
    write(&host, number(&main), &text);
    close(&host, number(&main));

    let tank = opened(&host, &path);
    assert_eq!(tank["recovery"], true);
    call(&host, json!({"type": "Recover", "value": {"session": number(&tank), "take": true}}));
    assert!(source(&host, number(&tank)).contains("Not saved."));
    call(&host, json!({"type": "Save", "value": {"session": number(&tank)}}));
    close(&host, number(&tank));
    assert_eq!(place.working_folders(), 0);
    let main = open(&host, &file);
    let text = source(&host, main);
    assert!(text.contains("Not saved.") && text.contains("Short waves."), "{text}");
}

#[test]
fn a_text_of_a_file_that_is_no_chapter_is_refused_and_nothing_stays_open() {
    let place = Place::new();
    let (host, _received) = place.host();
    let file = thesis_file(&place, &host);
    for name in ["chapters/none.md", "document.md"] {
        let reply = call(&host, json!({"type": "Open", "value": {"path": file.join(name), "author": "Ana"}}));
        refused(&reply);
        assert_eq!(place.working_folders(), 0, "{name}");
    }
}

#[test]
fn what_changes_every_chapter_is_refused_in_the_window_of_one() {
    let place = Place::new();
    let (host, _received) = place.host();
    let tank = open(&host, &thesis(&place).join("chapters/tank.md"));
    let (word, copy) = (place.path("back.docx"), place.path("copy.dkw"));
    let calls = [
        json!({"type": "MergeWord", "value": {"session": tank, "path": word, "signer": {"name": "Ana", "email": ""}}}),
        json!({"type": "SaveAs", "value": {"session": tank, "path": copy}}),
        json!({"type": "Receive", "value": {"session": tank, "key": {"name": "", "secret": ""}, "signer": {"name": "Ana", "email": ""}}}),
    ];
    for asked in calls {
        let why = refused(&call(&host, asked));
        assert!(why.ends_with("only a chapter is open. Do it in the main document."), "{why}");
    }
    assert!(!copy.exists());
}

#[test]
fn a_version_brought_back_in_a_chapter_is_that_of_its_file_alone() {
    let place = Place::new();
    let (host, _received) = place.host();
    let folder = thesis(&place);
    let signer = json!({"name": "Ana", "email": ""});
    let tank = open(&host, &folder.join("chapters/tank.md"));
    let saved =
        call(&host, json!({"type": "SaveVersion", "value": {"session": tank, "note": "Sent", "signer": signer}}));
    let first = saved["value"]["versions"][0]["id"].clone();
    write(&host, tank, "# Tank\n\nShallow water.\n");
    // The other chapter goes on too: it is not to go back.
    let theory = folder.join("chapters/theory.md");
    let later = std::fs::read_to_string(&theory).expect("a text").replace("Long", "Short");
    std::fs::write(&theory, &later).expect("written");

    let restored =
        call(&host, json!({"type": "RestoreVersion", "value": {"session": tank, "version": first, "signer": signer}}));
    assert_eq!(restored["type"], "Versions", "{restored}");
    let notes: Vec<_> =
        restored["value"]["versions"].as_array().expect("a list").iter().map(|one| &one["note"]).collect();
    assert_eq!(notes.len(), 3, "what there was is kept first: {notes:?}");
    assert!(source(&host, tank).contains("Deep water."));
    assert!(std::fs::read_to_string(folder.join("chapters/tank.md")).expect("a text").contains("Deep water."));
    assert_eq!(std::fs::read_to_string(&theory).expect("a text"), later);
}

#[test]
fn a_chapter_that_a_version_does_not_have_stays_as_it_is() {
    let place = Place::new();
    let (host, _received) = place.host();
    let folder = place.path("neuve");
    place::create(&host, &folder);
    let signer = json!({"name": "Ana", "email": ""});
    let main = open(&host, &folder);
    let saved = call(&host, json!({"type": "SaveVersion", "value": {"session": main, "note": "", "signer": signer}}));
    let first = saved["value"]["versions"][0]["id"].clone();
    close(&host, main);
    let folder_now = thesis(&place);
    for (name, _) in FILES {
        std::fs::create_dir_all(folder.join("chapters")).expect("made");
        std::fs::copy(folder_now.join(name), folder.join(name)).expect("copied");
    }
    let tank = open(&host, &folder.join("chapters/tank.md"));
    let reply =
        call(&host, json!({"type": "RestoreVersion", "value": {"session": tank, "version": first, "signer": signer}}));
    assert_eq!(refused(&reply), "This version has no chapters/tank.md.");
    assert!(source(&host, tank).contains("Deep water."));
}

#[test]
fn a_chapter_gives_the_pdf_of_the_whole_or_its_own_pages_and_the_other_files_of_the_whole() {
    let place = Place::new();
    let (host, _received) = place.host();
    let folder = thesis(&place);
    let tank = open(&host, &folder.join("chapters/tank.md"));
    // Not saved: what is exported is what the person sees.
    call(&host, json!({"type": "SetSource", "value": {"session": tank, "text": "# Tank\n\nShallow water.\n"}}));
    let pdf = |name: &str, chapter: Value| {
        let (path, choices) = (place.path(name), json!({"chapter": chapter}));
        let done =
            call(&host, json!({"type": "ExportPdf", "value": {"session": tank, "path": path, "choices": choices}}));
        assert_eq!(done["type"], "Exported", "{done}");
        pages(&path)
    };
    let whole = pdf("whole.pdf", Value::Null);
    assert!(whole >= 3, "the title and two chapters: {whole}");
    assert_eq!(pdf("tank.pdf", json!("chapters/tank.md")), 1);
    let refused_pdf = call(
        &host,
        json!({"type": "ExportPdf", "value": {"session": tank, "path": place.path("no.pdf"),
               "choices": {"chapter": "chapters/none.md"}}}),
    );
    assert_eq!(refused(&refused_pdf), "chapters/none.md is not a chapter of this document.");

    let typst = place.path("typst");
    let done =
        call(&host, json!({"type": "Export", "value": {"session": tank, "format": "TypstProject", "path": typst}}));
    assert_eq!(done["type"], "Exported", "{done}");
    let written = |name: &str| std::fs::read_to_string(typst.join(name)).expect("a text");
    assert!(written("main.typ").contains("#include \"chapters/tank.typ\""), "{}", written("main.typ"));
    assert!(written("chapters/tank.typ").contains("Shallow water."), "{}", written("chapters/tank.typ"));
    let whole: String = std::fs::read_dir(typst.join("chapters"))
        .expect("a folder")
        .flatten()
        .map(|entry| std::fs::read_to_string(entry.path()).expect("a text"))
        .collect();
    assert!(whole.contains("Long waves."), "{whole}");
    let on_disk = std::fs::read_to_string(folder.join("chapters/tank.md")).expect("a text");
    assert!(on_disk.contains("Deep water."), "nothing was saved");
}

#[test]
fn the_latex_of_a_document_says_where_each_chapter_is_and_that_of_a_chapter_is_its_own() {
    let place = Place::new();
    let (host, _pushes) = place.host();
    let folder = thesis(&place);
    let latex = |session: u64| {
        let asked = json!({"type": "SourceView", "value": {"session": session, "form": "Latex"}});
        let reply = call(&host, asked);
        assert_eq!(reply["type"], "SourceView", "{reply}");
        reply["value"].clone()
    };
    // The text here is all in ASCII: a place is one of bytes.
    let cut = |view: &Value, of: &Value| {
        let at = |end: &str| of[end].as_u64().expect("a number") as usize;
        view["text"].as_str().expect("a text")[at("start")..at("end")].to_string()
    };
    let whole = open(&host, &folder);
    let view = latex(whole);
    let kept: Vec<_> = view["files"].as_array().expect("files")[1..].iter().map(|file| cut(&view, file)).collect();
    assert_eq!(kept, ["\\chapter{Theory}\n\nLong waves.", "\\chapter{Tank}\n\nDeep water."]);
    close(&host, whole);

    let view = latex(number(&opened(&host, &folder.join("chapters/tank.md"))));
    let places: Vec<_> = view["places"].as_array().expect("places").iter().map(|place| cut(&view, place)).collect();
    assert_eq!(places, ["\\chapter{Tank}", "Deep water."]);
    assert_eq!(view["files"][0]["file"], "chapters/tank.md");
}

#[test]
fn a_chapter_read_again_is_named_unless_it_was_saved_in_a_window_of_its_own() {
    let place = Place::new();
    let (host, received) = place.host();
    let folder = thesis(&place);
    let whole = open(&host, &folder);
    let alone = open(&host, &folder.join("chapters/tank.md"));
    let deeper = source(&host, alone).replace("Deep", "Deeper");
    assert_eq!(write(&host, alone, &deeper), json!({"type": "Done"}));
    assert_eq!(next(&received, "ChaptersRead"), json!([]), "the person saved it");
    assert!(source(&host, whole).contains("Deeper"));
    std::fs::write(folder.join("chapters/theory.md"), FILES[1].1.replace("Long", "Longer")).expect("written");
    assert_eq!(next(&received, "ChaptersRead"), json!(["chapters/theory.md"]));
    close(&host, alone);
    std::fs::write(folder.join("chapters/tank.md"), FILES[2].1.replace("Deep", "Very deep")).expect("written");
    assert_eq!(next(&received, "ChaptersRead"), json!(["chapters/tank.md"]));
}

#[test]
fn a_chapter_is_exported_alone_in_every_format_when_it_is_asked_for() {
    let place = Place::new();
    let (host, _pushes) = place.host();
    let tank = open(&host, &thesis(&place).join("chapters/tank.md"));
    let export = |format: &str, name: &str, chapter_only: bool| {
        let path = place.path(name);
        let asked = json!({"type": "Export", "value":
            {"session": tank, "format": format, "path": path, "chapter_only": chapter_only}});
        let done = call(&host, asked);
        assert_eq!(done["type"], "Exported", "{done}");
        path
    };
    // The words of a Word file.
    let words = |path: &Path| {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path).expect("a file")).expect("a Word file");
        std::io::read_to_string(archive.by_name("word/document.xml").expect("the text")).expect("letters")
    };
    let (alone, whole) = (words(&export("Word", "tank.docx", true)), words(&export("Word", "all.docx", false)));
    assert!(alone.contains("Deep water.") && !alone.contains("Long waves.") && !alone.contains("Tides"), "{alone}");
    assert!(whole.contains("Deep water.") && whole.contains("Long waves."), "{whole}");

    let typst = export("TypstProject", "typst", true);
    let main = std::fs::read_to_string(typst.join("main.typ")).expect("a text");
    assert!(!main.contains("theory") && !typst.join("chapters/theory.typ").exists(), "{main}");
}
