//! Tables and listings longer than a page, and the short ones that no page cuts.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;
use std::fmt::Write as _;

use decker_typeset::{typeset, Engine, Files, Options};

/// The words of each page of a document whose table starts after so many lines.
fn pages(lines: usize, after: &str) -> Vec<String> {
    let text = format!("+++\ntitle = \"T\"\n+++\n\n{}{after}", "Line.\n\n".repeat(lines));
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).expect("a page")).collect()
}

/// A table of so many rows, with a caption or without.
fn table(rows: usize, caption: &str) -> String {
    let mut text = String::from("| Head | B |\n| --- | --- |\n");
    for row in 0..rows {
        let _ = writeln!(text, "| row{row}; | v |");
    }
    text + caption + "\n"
}

const CAPTION: &str = "\n: The runs. {#tab:runs}\n";

#[test]
fn a_table_longer_than_a_page_goes_on_the_next_one_under_its_header() {
    for caption in [CAPTION, ""] {
        let pages = pages(5, &table(90, caption));
        assert_eq!(pages.len(), 3, "{pages:#?}");
        // On the page and not under its foot: each has fewer rows than a page has room for.
        assert!(pages.iter().all(|page| page.contains("Head") && page.matches(';').count() < 45), "{pages:#?}");
        assert_eq!(pages.concat().matches(';').count(), 90);
    }
}

#[test]
fn a_short_table_is_not_cut_and_a_caption_stays_with_its_first_rows() {
    for lines in 24..36 {
        for caption in [CAPTION, ""] {
            let short = pages(lines, &table(4, caption));
            let on = |words: &str| short.iter().position(|page| page.contains(words));
            assert_eq!(on("Head"), on("row3;"), "{lines} lines: {short:#?}");
        }
        let long = pages(lines, &table(60, CAPTION));
        let on = |words: &str| long.iter().position(|page| page.contains(words));
        assert_eq!(on("The runs."), on("row0;"), "{lines} lines: {long:#?}");
    }
}

#[test]
fn a_listing_longer_than_a_page_goes_on_the_next_one() {
    let code = format!("```python\n{}```\n\n: The program. {{#lst:a}}\n", "step;\n".repeat(120));
    let pages = pages(2, &code);
    assert!(pages.len() > 2 && pages.iter().all(|page| page.matches(';').count() < 75), "{pages:#?}");
    assert_eq!(pages.concat().matches(';').count(), 120);
}
