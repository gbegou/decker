//! The bibliographies of a document, made ready for BibTeX, and the names its citations print.
//!
//! The copy that goes beside `main.tex` is not always the person's file letter for letter: BibTeX does not
//! read what is written for BibLaTeX, stops at a key given twice, and hands pdfLaTeX characters it has no
//! font for. [`BibSource::for_bibtex`] mends the first two; the signs of titles (`H₂O`, `α`) become commands
//! here.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use decker_doc::{Diagnostic, Document, Place};
use decker_science::bib::{BibEntry, BibSource};

use crate::anonymous::Cleaner;

use super::letters::{beyond_pdflatex, known};

/// The fields BibTeX prints as they are, or not at all: an address keeps its letters.
const AS_WRITTEN: [&str; 9] =
    ["url", "doi", "file", "eprint", "urldate", "abstract", "keywords", "crossref", "howpublished"];

/// What the files beside the document bring to its LaTeX.
#[derive(Default)]
pub(super) struct Beside {
    /// The authors of each entry as a sentence names them, by key: "Knuth and Lamport".
    pub names: HashMap<String, String>,
    /// The characters of the entries cited (and of the notations) that pdfLaTeX has no font for.
    pub beyond: BTreeSet<char>,
    /// The bibliographies as they are to be written, by the name the document gives them.
    pub files: Vec<(String, String)>,
    /// What was changed that the person should know.
    pub diagnostics: Vec<Diagnostic>,
}

impl Beside {
    /// Reads the bibliographies of a document in its folder. One that is not there, or is not a
    /// BibTeX file, is left to the copy of the files, which says it.
    pub(super) fn read(document: &Document, from: &Path, and: &str, cleaner: &Cleaner) -> Beside {
        let mut beside = Beside::default();
        let cited: BTreeSet<String> = document.citation_uses().into_iter().map(|used| used.key).collect();
        let mut seen = BTreeSet::new();
        for name in document.meta.bibliography.iter().filter(|name| name.to_lowercase().ends_with(".bib")) {
            let Ok(content) = std::fs::read(from.join(name)) else { continue };
            let mut source = BibSource::parse(&cleaner.bibliography(name, String::from_utf8_lossy(&content).into()));
            // Two pairs of braces: BibTeX puts titles in small letters, and would make `\Delta` a `\delta`.
            let tidy = |field: &str, value: &str| {
                let changes = !AS_WRITTEN.contains(&field) && !value.is_ascii();
                changes.then(|| known(value, |command| format!("{{{{{command}}}}}")))
            };
            let doubles = source.for_bibtex(&mut seen, &tidy);
            for key in doubles {
                let message = format!("The key {key} is given twice: only its first entry was exported.");
                let place = Place::File { name: name.clone(), line: None };
                beside.diagnostics.push(Diagnostic::warning("latex.double-key", place, message));
            }
            for entry in source.entries() {
                if cited.contains(&entry.key) {
                    beside.beyond.extend(printed(entry));
                }
                beside.names.entry(entry.key.clone()).or_insert_with(|| entry.named(and));
            }
            beside.files.push((name.clone(), source.text()));
        }
        beside
    }
}

/// The characters of the fields a list of entries prints that pdfLaTeX has no font for.
fn printed(entry: &BibEntry) -> BTreeSet<char> {
    let fields = entry.fields.iter().filter(|field| !AS_WRITTEN.contains(&field.name.as_str()));
    fields.flat_map(|field| beyond_pdflatex(&field.value)).collect()
}
