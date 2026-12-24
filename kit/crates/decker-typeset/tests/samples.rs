//! Whole documents, from their file to pages.
//!
//! Each sample of `tests/samples/` is read, written as Typst and compiled. The PDF is
//! left in the build folder (`target/samples/`) to be looked at.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_doc::{BlockKind, Position};
use decker_typeset::{write, Engine, Files, Geometry, Options};

/// The folder of the samples.
fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples")
}

/// Reads a sample, typesets it and leaves its PDF in the build folder. Gives the source
/// that was compiled and the number of pages.
fn typeset(name: &str) -> (String, usize) {
    let text = std::fs::read_to_string(samples().join(name)).expect("the sample is there");
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("the sample is a document");
    let written = write(&document, &Options::default());
    let compiled = match Engine::new().compile(&written.source, &Files::folder(&samples())) {
        Ok(compiled) => compiled,
        Err(errors) => {
            let said: Vec<String> = errors
                .0
                .iter()
                .map(|error| {
                    let at = error.source.clone().map(|range| &written.source[range]);
                    format!("{} at {at:?}", error.message)
                })
                .collect();
            panic!("{name} does not compile:\n{}\n\n{}", said.join("\n"), written.source);
        }
    };
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/samples");
    std::fs::create_dir_all(&out).expect("the build folder can be written");
    let pdf = compiled.pdf("", None).expect("the PDF is written");
    std::fs::write(out.join(name).with_extension("pdf"), pdf).expect("the PDF is saved");
    (written.source, compiled.page_count())
}

#[test]
fn a_document_with_every_kind_of_block_is_typeset() {
    let (source, pages) = typeset("everything.md");
    assert!(pages >= 2, "{pages} pages");
    assert!(source.contains("decker.missing(\"nowhere\")"), "an unknown name is printed as missing");
    assert!(source.contains("decker.broken-math(\"sqrt(a\")"), "an unsound formula is printed as its source");
}

#[test]
fn every_place_of_the_sample_is_found_again_by_a_click_on_it() {
    let text = std::fs::read_to_string(samples().join("everything.md")).expect("the sample is there");
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("the sample is a document");
    let typeset = decker_typeset::typeset(&Engine::new(), &document, &Files::folder(&samples()), &Options::default())
        .expect("the sample is typeset");
    assert!(typeset.failed.is_empty(), "{:?}", typeset.failed);
    let geometry = Geometry::read(&typeset.compiled, &typeset.written);
    let mut places = 0;
    for text in geometry.texts() {
        for (offset, spot) in text.spots.iter().enumerate() {
            let Some(spot) = spot else { continue };
            // A click in the left half of what is drawn at a place is at that place.
            let x = spot.left + 0.25 * (spot.right - spot.left);
            let found = geometry.hit(spot.page, x, f64::midpoint(spot.top, spot.bottom));
            let expected = Position { block: text.block, part: text.part.clone(), offset };
            assert_eq!(found, Some(expected), "at {spot:?}");
            places += 1;
        }
    }
    assert!(places > 600, "{places} places were found");
    // Every block that prints something has its box; the title of a section is where the
    // section is, not where the table of contents copies it.
    let contents = document.blocks().iter().find(|block| matches!(block.kind, BlockKind::Listing(_))).expect("a toc");
    let heading =
        document.blocks().iter().find(|block| matches!(block.kind, BlockKind::Heading(_))).expect("a heading");
    let title = geometry.caret(&Position::body(heading.id, 0)).expect("the heading has a caret");
    let listed = geometry.block(contents.id).expect("the contents have a box").boxes[0];
    assert!(title.top > listed.top, "{title:?} is below {listed:?}");
    for block in document.blocks() {
        let printed = !matches!(block.kind, BlockKind::PageBreak);
        assert_eq!(geometry.block(block.id).is_some(), printed, "block {:?}", block.kind);
    }
}

#[test]
fn notations_acronyms_and_the_bibliography_are_typeset() {
    let folder = samples().join("science");
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).expect("the sample is there");
    let set = decker_science::NotationSet::load(&folder).expect("the notations are read").expect("there are some");
    let acronyms: BTreeSet<String> = set.acronym_names().into_iter().collect();
    let document = decker_doc::format::read(&read("document.md"), &acronyms).expect("the sample is a document");
    let options = Options::default().with_notations(&set, "en").with_bibliography(&read("references.bib"));
    let typeset =
        decker_typeset::typeset(&Engine::new(), &document, &Files::folder(&folder), &options).expect("it is typeset");
    assert!(typeset.failed.is_empty(), "{:?}", typeset.failed);
    assert_eq!(typeset.notations_problem, None);
    let source = &typeset.written.source;
    assert!(source.contains("#decker.acronym(\"cfd\", form: \"auto\")"), "{source}");
    assert!(source.contains("#cite(<knuth1984>, form: \"prose\")"), "{source}");
    assert!(source.contains("#cite(<lamport1994>, supplement: [p. 3])"), "{source}");
    assert!(source.contains("decker.missing(\"nobody2000\")"), "an entry that is not in the file");
    assert!(source.contains("bibliography((\"references.bib\",), title: [References], style: \"apa\")"), "{source}");
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/samples");
    std::fs::create_dir_all(&out).expect("the build folder can be written");
    std::fs::write(out.join("science.pdf"), typeset.compiled.pdf("", None).expect("a PDF")).expect("saved");
}

#[test]
fn front_matter_is_numbered_in_roman_and_the_first_section_starts_at_one() {
    let text = "+++\ntitle = \"T\"\n\n[layout.numbering]\nroman_front_matter = true\n+++\n\n\
                # Preface {.unnumbered}\n\nBefore.\n\n# First\n\nText.\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let written = write(&document, &Options::default());
    let compiled = Engine::new().compile(&written.source, &Files::none()).expect("it compiles");
    let labels: Vec<Option<String>> = (0..compiled.page_count()).map(|page| compiled.page_label(page)).collect();
    assert_eq!(labels, [Some("i".to_string()), Some("1".to_string())]);

    // Without a numbered section, there is no front matter: plain numbers.
    let text = "+++\n[layout.numbering]\nroman_front_matter = true\n+++\n\nText.\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let compiled = Engine::new().compile(&write(&document, &Options::default()).source, &Files::none());
    assert_eq!(compiled.expect("it compiles").page_label(0).as_deref(), Some("1"));
}
