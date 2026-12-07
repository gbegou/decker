//! Whole documents, from their file to pages.
//!
//! Each sample of `tests/samples/` is read, written as Typst and compiled. The PDF is
//! left in the build folder (`target/samples/`) to be looked at.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_typeset::{write, Engine, Files, Options};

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
