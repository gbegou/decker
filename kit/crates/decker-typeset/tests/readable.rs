//! The source that is exported reads as if a person wrote it, and gives the same pages.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_doc::Document;
use decker_science::NotationSet;
use decker_typeset::{slides, slides_for_export, typeset_for_export, Engine, Exported, Files, Options};

/// A folder of samples, from the one of the kit.
fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(name)
}

fn document(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// The options of what is in a folder: its notations and its entries.
fn options(folder: &Path, language: &str) -> Options {
    let mut options = Options::default();
    if let Ok(text) = std::fs::read_to_string(folder.join("notations.toml")) {
        options = options.with_notations(&NotationSet::from_toml(&text).expect("notations"), language);
    }
    if let Ok(text) = std::fs::read_to_string(folder.join("references.bib")) {
        options = options.with_bibliography(&text);
    }
    options
}

/// The words of a document exported, those of decker's own pages checked to be the same.
fn exported(document: &Document, folder: &Path) -> String {
    let options = options(folder, &document.meta.language);
    let done = typeset_for_export(&Engine::new(), document, &Files::folder(folder), &options).expect("typeset");
    keep(folder, &done);
    assert!(done.readable, "{}", done.source);
    done.source
}

/// Leaves what is exported in the build folder, to be looked at.
fn keep(folder: &Path, exported: &Exported) {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/samples");
    std::fs::create_dir_all(&out).expect("the build folder can be written");
    let name = folder.file_name().and_then(|name| name.to_str()).unwrap_or("sample");
    std::fs::write(out.join(format!("{name}.typ")), &exported.source).expect("saved");
}

/// What comes after the rules of the start.
fn body(source: &str) -> &str {
    let start = source.rfind("\n)\n").map_or(0, |at| at + 3);
    source[start..].trim_start_matches("// A reference is not cut at the end of a line.\n#show ref: box\n").trim()
}

#[test]
fn the_samples_are_exported_readable_with_the_pages_of_decker() {
    for (name, file) in [
        ("crates/decker-typeset/tests/samples", "everything.md"),
        ("crates/decker-typeset/tests/samples/science", "document.md"),
        ("tests/outside/paper", "document.md"),
    ] {
        let folder = folder(name);
        let text = std::fs::read_to_string(folder.join(file)).expect("the sample");
        let source = exported(&document(&text), &folder);
        for own in ["decker-a-", "decker-t-", "decker-b-"] {
            assert!(!source.contains(own), "{name}: {own}");
        }
    }
}

#[test]
fn the_presentations_are_exported_readable_with_the_pages_of_decker() {
    for name in ["crates/decker-typeset/tests/samples/talk", "tests/outside/talk"] {
        let folder = folder(name);
        let text = std::fs::read_to_string(folder.join("presentation.toml")).expect("the sample");
        let presentation = decker_slides::format::read(&text, &BTreeSet::new()).expect("a presentation");
        let texts = options(&folder, &presentation.meta.language);
        let paper = slides::Pages::Sheets(decker_slides::Sheets { per_page: 4, lines: true });
        for pages in [slides::Pages::Slides, slides::Pages::Clicks, slides::Pages::Notes, paper] {
            let options = slides::Options { pages, texts: texts.clone(), ..Default::default() };
            let done = slides_for_export(&Engine::new(), &presentation, &Files::folder(&folder), &options);
            let done = done.expect("typeset");
            keep(&folder, &done);
            assert!(done.readable, "{name} {pages:?}");
            assert!(!done.source.contains("decker-e-"), "{name}");
        }
    }
}

/// What a document without files is exported as, after the rules of the start.
fn written(text: &str) -> String {
    let source = exported(&document(text), Path::new("nowhere"));
    body(&source).to_string()
}

#[test]
fn words_are_marked_as_a_person_would_and_kept_apart_where_marks_would_join() {
    for (text, wanted) in [
        ("A **bold**, *slanted* and ***both***.", "A *bold*, _slanted_ and _*both*_."),
        // A mark between two letters is a character for Typst, one beside a slash a comment.
        ("un**believ**able and/**or**", "un#strong[believ]able and/#strong[or]"),
        ("**one**/two and **a/**", "*one*\\/two and #strong[a/]"),
        ("**(a)**(b) and ~~old~~(new)", "*(a)*(b) and #strike[old];(new)"),
        ("~~old~~.txt; ~~a~~. b", "#strike[old];.txt; #strike[a]. b"),
        ("1\\. is 1.5 and 3.", "1\\. is 1.5 and 3."),
        ("5 \\* \\# \\$ \\@ \\_ [a]", "5 \\* \\# \\$ \\@ \\_ \\[a\\]"),
        ("one -- two --- three ...", "one \\-\\- two \\-\\-\\- three \\.\\.\\."),
    ] {
        assert_eq!(written(&format!("{text}\n")), wanted.replace("\\\\", "\\"), "{text}");
    }
}

#[test]
fn a_reference_is_its_name_except_where_the_next_letters_would_be_read_with_it() {
    let start = "$$ a $$ {#eq:energy}\n\n";
    for (text, wanted) in [
        ("See @eq:energy.", "See @eq:energy."),
        ("See @eq:energy, (@eq:energy) or @eq:energy: this", "See @eq:energy, (@eq:energy) or @eq:energy: this"),
        ("See @eq:energy**bold**", "See @eq:energy#strong[bold]"),
        ("See @eq:energy*slanted*", "See @eq:energy#emph[slanted]"),
    ] {
        let source = written(&format!("{start}{text}\n"));
        assert_eq!(source.trim_start_matches("$ a $ <eq:energy>").trim(), wanted, "{text}");
    }
}

#[test]
fn lists_are_lines_and_two_that_would_join_stay_two() {
    let lines = "- One\n- Two\n    1. Inside\n    2. Again\n- Three\n\nWords.\n\n4. Four\n5. Five\n";
    assert_eq!(written(lines), "- One\n- Two\n  + Inside\n  + Again\n- Three\n\nWords.\n\n4. Four\n+ Five");
}

#[test]
fn letters_of_a_font_of_the_computer_name_it_and_the_pages_are_the_same() {
    let text = "# \u{645}\u{631}\u{62d}\u{628}\u{627} waves\n\nHello \u{645}\u{64e}\u{631}\u{62d}\u{628}\u{627} \
                **\u{628}\u{627}** and `\u{628}`, \u{6c34}\u{306e}\u{6ce2}.\n";
    let done =
        typeset_for_export(&Engine::new(), &document(text), &Files::none(), &Options::default()).expect("typeset");
    assert!(done.readable, "{}", done.source);
    // decker has a font for Arabic; a computer without any font for Japanese prints boxes.
    assert!(done.source.contains("text(font: \"Noto Naskh Arabic\""), "{}", done.source);
    assert!(!done.borrowed.contains(&"Noto Naskh Arabic".to_string()));
    assert!(!done.borrowed.contains(&"DejaVu Sans Mono".to_string()));
    for family in &done.borrowed {
        assert!(done.source.contains(&format!("text(font: \"{family}\"")), "{}", done.source);
    }
}

#[test]
fn lengths_are_written_in_the_unit_of_the_person() {
    let source = exported(&document("Words.\n"), Path::new("nowhere"));
    assert!(source.contains("width: 210mm") && source.contains("height: 297mm"), "{source}");
    assert!(!source.contains(".27559"), "{source}");
}

#[test]
fn every_block_and_every_element_of_the_samples_has_a_place_of_its_own() {
    for (name, file) in [
        ("crates/decker-typeset/tests/samples", "everything.md"),
        ("crates/decker-typeset/tests/samples/science", "document.md"),
        ("tests/outside/paper", "document.md"),
    ] {
        let folder = folder(name);
        let document = document(&std::fs::read_to_string(folder.join(file)).expect("the sample"));
        let options = options(&folder, &document.meta.language);
        let (source, places) = decker_typeset::write_readable_placed(&document, &options);
        let mut seen = BTreeSet::new();
        for (_, place) in places {
            assert!(seen.insert((place.start, place.end)), "{name}: two blocks at {}", &source[place]);
        }
    }
    for name in ["crates/decker-typeset/tests/samples/talk", "tests/outside/talk"] {
        let folder = folder(name);
        let text = std::fs::read_to_string(folder.join("presentation.toml")).expect("the sample");
        let presentation = decker_slides::format::read(&text, &BTreeSet::new()).expect("a presentation");
        let options = slides::Options { texts: options(&folder, &presentation.meta.language), ..Default::default() };
        let (source, places) = slides::write_readable_placed(&presentation, &options);
        for (_, element, place) in places {
            let start = if element.is_some() { "#slides.element(" } else { "#slides.slide" };
            assert!(source[place.clone()].starts_with(start), "{name}: {}", &source[place]);
        }
    }
}
