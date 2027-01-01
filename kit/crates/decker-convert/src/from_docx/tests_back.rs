//! Tests of a Word file that comes back: a document is written as a Word file, the file
//! is changed as a co-author would in Word, and read for a merge.

use std::collections::BTreeSet;
use std::io::{Read, Write};

use decker_doc::{Document, Printed};

use super::back;

/// A document with things a Word file does not keep: the language of the code, and a
/// page layout.
const TEXT: &str = "+++\nlanguage = \"en\"\n\n[layout]\nbase = \"A4 article\"\nbase_version = 1\n\n[layout.page]\ncolumns = 2\n+++\n\n\
    # Waves {#sec:waves}\n\nThe first paragraph.\n\n```python\nprint(\"tide\")\n```\n\nThe last paragraph.\n";

/// Reads a document from its file format.
fn document(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// Ours with the changes of a co-author, all accepted.
fn accepted(base: &Document, ours: &Document, theirs: &Document) -> decker_doc::Merged {
    use decker_doc::edit::{Decision, Editor, Scope, Stamp};
    let mut merged = decker_doc::merge(base, ours, theirs, &Stamp { author: "Ben".into(), date: String::new() });
    Editor::new(&mut merged.document, Stamp::default()).decide(&Scope::All, Decision::Accept).expect("accepted");
    merged
}

/// A Word file with some words of its text replaced, and its last author named: what a
/// co-author's Word does, in small.
fn edited(file: &[u8], from: &str, to: &str, by: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(file)).expect("an archive");
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut part = archive.by_index(index).expect("a part");
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).expect("read");
        let name = part.name().to_string();
        if name == "word/document.xml" {
            bytes = String::from_utf8_lossy(&bytes).replace(from, to).into_bytes();
        }
        if name == "docProps/core.xml" {
            let named = format!("<cp:lastModifiedBy>{by}</cp:lastModifiedBy></cp:coreProperties>");
            bytes = String::from_utf8_lossy(&bytes).replace("</cp:coreProperties>", &named).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("a part");
        out.write_all(&bytes).expect("written");
    }
    out.finish().expect("an archive").into_inner()
}

#[test]
fn only_what_the_co_author_changed_differs_from_the_base() {
    let place = tempfile::tempdir().expect("a folder");
    let ours = document(TEXT);
    let file = crate::docx::write(&Printed::of(&ours), place.path()).expect("written").bytes;
    let file = edited(&file, "The last paragraph.", "The last paragraph, made longer.", "Ben");

    let back = back(&file, None, place.path()).expect("read");
    assert_eq!(back.from, "Ben");
    let (base, theirs) = (document(&back.base.expect("a base")), document(&back.theirs));
    // The base is the document seen through Word: the language of the code is lost in
    // it as it is in theirs, so the two differ by the co-author's words alone.
    let differing: Vec<usize> =
        (0..base.blocks().len()).filter(|rank| base.blocks()[*rank].kind != theirs.blocks()[*rank].kind).collect();
    assert_eq!(differing, vec![3]);

    // Merged into ours, their paragraph is taken and everything else is ours, whole:
    // the code keeps its language and the layout its page.
    let merged = accepted(&base, &ours, &theirs);
    assert_eq!(merged.conflicts, 0);
    let text = decker_doc::format::write(&merged.document).expect("written");
    assert_eq!(text, TEXT.replace("The last paragraph.", "The last paragraph, made longer."));
}

#[test]
fn a_file_decker_did_not_write_has_no_base() {
    let body = super::tests::p("", &super::tests::r("Words typed in Word."));
    let file = super::tests::docx(&body, &[]);
    let back = back(&file, None, std::path::Path::new(".")).expect("read");
    assert_eq!(back.base, None);
    assert_eq!(back.from, "Word");
    assert!(back.theirs.ends_with("Words typed in Word.\n"), "{}", back.theirs);
}

#[test]
fn changes_tracked_in_word_are_taken_as_made() {
    let place = tempfile::tempdir().expect("a folder");
    let ours = document("The first paragraph.\n");
    let file = crate::docx::write(&Printed::of(&ours), place.path()).expect("written").bytes;
    // A word the co-author added with Word's change tracking on.
    let tracked = "paragraph</w:t></w:r><w:ins w:id=\"90\" w:author=\"Ben\" w:date=\"2026-12-09T10:00:00Z\">\
                   <w:r><w:t xml:space=\"preserve\"> of all</w:t></w:r></w:ins><w:r><w:t>";
    let file = edited(&file, "paragraph", tracked, "Ben");
    let back = back(&file, None, place.path()).expect("read");
    assert_eq!(back.theirs, "The first paragraph of all.\n");
}

#[test]
fn chapters_stay_in_their_files_when_the_word_file_comes_back() {
    let place = tempfile::tempdir().expect("a folder");
    let text = "::: {.chapter file=\"chapters/waves.md\"}\n# Waves\n\nThey rise.\n:::\n\n\
                ::: {.chapter file=\"chapters/tides.md\"}\n# Tides\n\nThey fall.\n:::\n\n# Last\n\nWords.\n";
    let ours = document(text);
    let file = crate::docx::write(&Printed::of(&ours), place.path()).expect("written").bytes;
    // A title of a chapter, and a paragraph of the other.
    let file = edited(&edited(&file, "Tides", "Tides at sea", "Ben"), "They rise.", "They rise and break.", "Ben");
    let back = back(&file, None, place.path()).expect("read");
    let merged = accepted(&document(&back.base.expect("a base")), &ours, &document(&back.theirs));
    assert_eq!(merged.conflicts, 0);
    let wanted = text.replace("# Tides", "# Tides at sea").replace("They rise.", "They rise and break.");
    assert_eq!(decker_doc::format::write(&merged.document).expect("written"), wanted);
}

#[test]
fn a_notation_stays_one_in_a_sentence_the_co_author_changed() {
    let place = tempfile::tempdir().expect("a folder");
    let notations = "[notations.speed]\nsymbol = \"u\"\n";
    let notations = decker_science::NotationSet::from_toml(notations).expect("notations");
    let ours = document("The speed $speed$ is low.\n\n| Of | Value |\n| --- | --- |\n| $speed$ | 2 |\n");
    let file = crate::docx::write(&Printed::beside(&ours, &notations), place.path()).expect("written").bytes;
    let file = edited(&edited(&file, "is low", "is very low", "Ben"), ">2<", ">3<", "Ben");
    let back = back(&file, Some(&notations), place.path()).expect("read");
    let merged = accepted(&document(&back.base.expect("a base")), &ours, &document(&back.theirs));
    let wanted = "The speed $speed$ is very low.\n\n| Of | Value |\n| --- | --- |\n| $speed$ | 3 |\n";
    assert_eq!(decker_doc::format::write(&merged.document).expect("written"), wanted);
}

#[test]
fn a_change_tracked_in_word_is_signed_by_who_made_it() {
    let place = tempfile::tempdir().expect("a folder");
    let ours = document("The first paragraph.\n");
    let file = crate::docx::write(&Printed::of(&ours), place.path()).expect("written").bytes;
    let tracked = "paragraph</w:t></w:r><w:ins w:id=\"90\" w:author=\"Eve\" w:date=\"2026-12-09T10:00:00Z\">\
                   <w:r><w:t xml:space=\"preserve\"> of all</w:t></w:r></w:ins><w:r><w:t>";
    // The file does not say who saved it: who tracked the changes did.
    assert_eq!(back(&edited(&file, "paragraph", tracked, ""), None, place.path()).expect("read").from, "Eve");
    let back = back(&edited(&file, "paragraph", tracked, "Ben"), None, place.path()).expect("read");
    assert_eq!((back.from.as_str(), back.signed.len()), ("Ben", 1));
    assert_eq!((back.signed[0].author.as_str(), back.signed[0].words.trim()), ("Eve", "of all"));
}

#[test]
fn the_marks_typed_straight_come_back_straight() {
    let place = tempfile::tempdir().expect("a folder");
    let ours = document("It's a \"deep\" tank.\n\nAnother \"one\".\n");
    let file = crate::docx::write(&Printed::of(&ours), place.path()).expect("written").bytes;
    let file = edited(&file, " tank.", " tank of water.", "Ben");
    let back = back(&file, None, place.path()).expect("read");
    let merged = accepted(&document(&back.base.expect("a base")), &ours, &document(&back.theirs));
    let wanted = "It's a \"deep\" tank of water.\n\nAnother \"one\".\n";
    assert_eq!(decker_doc::format::write(&merged.document).expect("written"), wanted);
}
