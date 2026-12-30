//! Tables and listings longer than a page, and the short ones that no page cuts.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;
use std::fmt::Write as _;

use decker_typeset::{typeset, Engine, Files, Options};

/// The words of each page of a document whose table starts after so many lines.
fn pages(lines: usize, after: &str) -> Vec<String> {
    pages_of("", lines, after)
}

/// As [`pages`], with something more in the header of the document.
fn pages_of(header: &str, lines: usize, after: &str) -> Vec<String> {
    let text = format!("+++\ntitle = \"T\"\n{header}+++\n\n{}{after}", "Line.\n\n".repeat(lines));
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
fn a_wide_table_of_two_columns_floats_whole_while_a_page_can_hold_it() {
    let header = "\n[layout]\nbase = \"Two-column article\"\nbase_version = 1\n";
    let wide = CAPTION.replace("#tab:runs", "#tab:runs .wide");
    let pages = |rows: usize| pages_of(header, 5, &table(rows, &wide));
    // More than half a page, which would cut a table of one column.
    let whole = pages(28);
    assert!(whole.iter().any(|page| page.matches(';').count() == 28), "{whole:#?}");
    let cut = pages(130);
    assert!(cut.len() > 1 && cut.iter().all(|page| page.contains("Head")), "{cut:#?}");
    assert_eq!(cut.concat().matches(';').count(), 130);
}

#[test]
fn a_listing_longer_than_a_page_goes_on_the_next_one() {
    let code = format!("```python\n{}```\n\n: The program. {{#lst:a}}\n", "step;\n".repeat(120));
    let pages = pages(2, &code);
    assert!(pages.len() > 2 && pages.iter().all(|page| page.matches(';').count() < 75), "{pages:#?}");
    assert_eq!(pages.concat().matches(';').count(), 120);
}

/// A picture with its caption, and attributes for it.
fn picture(name: &str, attributes: &str) -> String {
    format!("![{name} caption.]({name}.svg){{{attributes}}}\n\n")
}

/// The pages of a text with the pictures `w` (across the columns) and `n`, by their captions.
fn pages_with_pictures(header: &str, text: &str) -> Vec<String> {
    let text = format!("+++\ntitle = \"T\"\n{header}+++\n\n{text}");
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
    let mut files = Files::none();
    for (name, height) in [("w", 60), ("n", 220)] {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"{height}\" viewBox=\"0 0 100 {height}\">\
             <rect width=\"100\" height=\"{height}\"/></svg>"
        );
        files = files.with(&format!("{name}.svg"), svg.into_bytes());
    }
    let done = typeset(&Engine::new(), &document, &files, &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).expect("a page")).collect()
}

#[test]
fn a_figure_too_high_for_a_column_under_a_spanning_one_goes_to_the_next_page() {
    let header = "[layout.page]\ncolumns = 2\n[layout.figures]\ntop = true\n";
    let text = picture("w", ".wide width=\"100%\"") + "Words.\n\n" + &picture("n", "width=\"100%\"") + "After.\n";
    let pages = pages_with_pictures(header, &text);
    assert!(pages[0].contains("w caption."), "{pages:#?}");
    // Printed over the foot, its caption would be on the first page, or on none.
    assert!(pages[1].contains("n caption."), "{pages:#?}");
}

#[test]
fn figures_go_to_the_top_of_a_page_when_the_layout_says_so() {
    let text = "First words.\n\n".to_string() + &picture("n", "width=\"30%\"") + "After.\n";
    let at = |header: &str| {
        let pages = pages_with_pictures(header, &text);
        (pages[0].find("n caption.").expect("the caption"), pages[0].find("First words.").expect("the words"))
    };
    let (caption, words) = at("");
    assert!(words < caption);
    let (caption, words) = at("[layout.figures]\ntop = true\n");
    assert!(caption < words);
}

#[test]
fn a_figure_goes_to_the_foot_of_the_page_or_on_one_of_its_own() {
    let place = |place: &str| {
        let text = "First words.\n\n".to_string()
            + &picture("w", &format!("width=\"30%\" place=\"{place}\""))
            + "Words after.\n";
        pages_with_pictures("", &text)
    };
    let before = |page: &str, one: &str, other: &str| page.find(one).expect(one) < page.find(other).expect(other);
    let here = place("here");
    assert!(before(&here[0], "w caption.", "Words after."), "{here:#?}");
    let foot = place("bottom");
    assert!(before(&foot[0], "Words after.", "w caption."), "{foot:#?}");
    // The text goes on before it: the page of the figure has nothing else.
    let own = place("page");
    assert_eq!(own.len(), 2, "{own:#?}");
    assert!(own[0].contains("Words after.") && own[1].contains("w caption."), "{own:#?}");
}

#[test]
fn panels_have_the_widths_they_ask_for_and_go_on_in_rows() {
    let panel = |width: &str| format!("![](w.svg){{width=\"{width}\"}}\n");
    let text = format!("::: {{#fig:a .subfigures}}\n{}{}{}\nAll.\n:::\n", panel("30%"), panel("70%"), panel("50%"));
    let text = format!("+++\n+++\n\n{text}\nSee @fig:a.\n");
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"60\"><rect width=\"100\" height=\"60\"/></svg>";
    let files = Files::none().with("w.svg", svg.as_bytes().to_vec());
    let done = typeset(&Engine::new(), &document, &files, &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert!(done.written.source.contains("widths: ((30%, 70%), (50%,))"), "{}", done.written.source);
}
