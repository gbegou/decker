//! The Typst definitions and the fonts of a document's folder, seen from an open document.

use std::path::Path;

use decker_session::{OpenDocument, Outside, DOCUMENT_FILE};
use decker_typeset::Engine;

/// A folder with a document of one paragraph in a style of its own.
fn folder() -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder to write in");
    let text = "::: {custom-style=\"note\"}\nA remark.\n:::\n";
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("the document is written");
    place
}

/// Writes a file as another program would, a moment later.
fn write_outside(place: &Path, name: &str, text: &str) {
    let path = place.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("the folder is made");
    }
    std::fs::write(&path, text).expect("the file is written");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let file = std::fs::File::options().write(true).open(&path).expect("the file opens");
    file.set_modified(later).expect("its time is set");
}

#[test]
fn definitions_changed_outside_are_seen_and_their_mistakes_are_placed() {
    let place = folder();
    let engine = Engine::new();
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    let plain = open.refresh(&engine).pages[0].svg.clone();
    assert_eq!(open.look_outside(), Outside::Nothing);

    write_outside(place.path(), "definitions.typ", "#let note(body) = block(fill: red, inset: 20pt, body)\n");
    assert_eq!(open.look_outside(), Outside::Companions);
    let styled = open.refresh(&engine);
    assert_ne!(styled.pages[0].svg, plain);

    write_outside(place.path(), "definitions.typ", "#let ok = 1\n#let bad = missing\n");
    assert_eq!(open.look_outside(), Outside::Companions);
    let broken = open.refresh(&engine);
    let said = broken.diagnostics.iter().find(|one| one.code == "typeset.file").expect("a diagnostic");
    assert!(format!("{:?}", said.place).contains("definitions.typ"), "{said:?}");
    assert!(format!("{:?}", said.place).contains("Some(2)"), "{said:?}");
}

#[test]
fn a_font_file_is_watched_and_a_font_the_layout_names_that_is_missing_is_reported() {
    let place = folder();
    let text = "+++\n[layout.text]\nfont = \"Corporate Sans\"\n+++\n\nA remark.\n";
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("the document is written");
    let engine = Engine::new();
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("opens");
    let first = open.refresh(&engine);
    let said = first.diagnostics.iter().find(|one| one.code == "typeset.font-missing").expect("a warning");
    assert!(said.message.contains("Corporate Sans") && said.message.contains("is used instead"), "{said:?}");
    assert_eq!(open.look_outside(), Outside::Nothing);
    write_outside(place.path(), "fonts/one.ttf", "not really a font");
    assert_eq!(open.look_outside(), Outside::Companions);
    // A file that holds no font is ignored: the document is still typeset.
    assert_eq!(open.refresh(&engine).page_count, 1);
}
