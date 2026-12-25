//! Typesetting that starts from the pages of a moment ago gives the pages, and the PDF, that
//! typesetting from nothing gives.

use std::collections::BTreeSet;

use decker_corpus::long::{Filling, Long};
use decker_doc::Document;
use decker_typeset::{typeset, typeset_after, Engine, Files, Moment, Options, Typeset};

/// A document from its text.
fn read(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// Compares two runs, page by page, then as PDF.
fn same(after: &Typeset, fresh: &Typeset, what: &str) {
    assert_eq!(after.compiled.page_count(), fresh.compiled.page_count(), "{what}: the pages");
    for page in 0..after.compiled.page_count() {
        assert!(after.compiled.svg(page) == fresh.compiled.svg(page), "{what}: page {page} differs");
        assert_eq!(after.compiled.page_label(page), fresh.compiled.page_label(page));
    }
    let made = Moment::from_unix(1_700_000_000);
    let pdf = |one: &Typeset| one.compiled.pdf("", made).expect("a PDF");
    assert!(pdf(after) == pdf(fresh), "{what}: the PDF differs");
}

/// The documents tried: without optimization Typst is some ten times slower, and only the one that
/// has a little of everything is, on fewer pages. With `--release`, all of them.
fn tried() -> (Vec<(&'static str, Filling)>, usize) {
    if cfg!(debug_assertions) {
        (vec![("thesis", Filling::Thesis)], 2)
    } else {
        (Filling::ALL.to_vec(), 8)
    }
}

#[test]
fn pages_and_pdf_do_not_depend_on_what_was_typeset_before() {
    let (documents, pages) = tried();
    for (name, filling) in documents {
        let long = Long { filling, pages };
        let (mut files, mut options) = (Files::none(), Options::default());
        for (file, content) in long.files() {
            if file.ends_with(".bib") {
                options = options.with_bibliography(&content);
            }
            files = files.with(&file, content.into_bytes());
        }
        let engine = Engine::new();
        let start = long.document();
        let mut last = typeset(&engine, &read(&start), &files, &options).expect("pages");
        // One edit after the other, each starting from the pages of the one before.
        let middle = start.len() / 2 + start[start.len() / 2..].find("\n\n").expect("a paragraph");
        let edits = [
            ("a word", format!("{}\n\nWords.{}", &start[..middle], &start[middle..])),
            (
                "a formula",
                format!("{}\n\n$$ z = 1 $$ {{#eq:new}}\n\nBy @eq:new.{}", &start[..middle], &start[middle..]),
            ),
            ("a section", format!("{}\n\n# New\n\nWords.{}", &start[..middle], &start[middle..])),
            ("a page", format!("{}\n\n\\newpage{}", &start[..middle], &start[middle..])),
            ("undone", start.clone()),
            ("a mistake", format!("{}\n\nWords $a + nothing$.{}", &start[..middle], &start[middle..])),
        ];
        for (what, text) in edits {
            let document = read(&text);
            let after = typeset_after(&engine, &document, &files, &options, Some(&last)).expect("pages");
            let fresh = typeset(&engine, &document, &files, &options).expect("pages");
            same(&after, &fresh, &format!("{name}, {what}"));
            last = after;
        }
    }
}
