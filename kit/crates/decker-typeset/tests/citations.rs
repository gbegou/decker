//! What a citation prints in the pages, in each of its forms and in styles of each kind: Typst alone
//! drops the words before a citation and, in many numbered styles, the place in the work.

use std::collections::BTreeSet;

use decker_typeset::{Engine, Files, Options};

/// The entries: four authors, one, two.
const ENTRIES: &str = "@article{four, author={Smith, John and Jones, Mary and Doe, Jane and Roe, R}, title={A}, \
    date={2022}, journal={J}}\n@article{one, author={Knuth, Donald}, title={B}, date={1984}, journal={J}}\n\
    @article{two, author={Taylor, G. and Green, A.}, title={C}, date={1937}, journal={J}}\n";

/// The forms, one a line.
const TEXT: &str = "+++\ntitle = \"T\"\nbibliography = [\"r.bib\"]\n+++\n\n\
    Alone [@four].\n\nPlace [@four, p. 3].\n\nWords [see @four, p. 3; also @one].\n\nPair [@four; @one].\n\n\
    Said @four and @two [p. 3].\n\nYear [-@four, p. 3].\n";

/// The words of the page of a text in a style.
fn page(text: &str, style: &str) -> String {
    let mut document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    document.layout.citations.style = style.to_string();
    let files = Files::none().with("r.bib", ENTRIES.as_bytes().to_vec());
    let options = Options::default().with_bibliography(ENTRIES);
    let done = decker_typeset::typeset(&Engine::new(), &document, &files, &options).expect("typeset");
    let page = done.compiled.page_text(0).expect("a page");
    page.split_whitespace().collect::<Vec<_>>().join(" ").replace('\u{2060}', "")
}

/// The lines a style prints, without the list of entries.
fn printed(style: &str) -> Vec<String> {
    let whole = page(TEXT, style);
    // One line for each paragraph: each starts with a word that is nowhere else.
    let starts = ["Alone", "Place", "Words", "Pair", "Said", "Year"].map(|word| whole.find(word).expect("the line"));
    let line = |rank: usize| {
        let end = starts.get(rank + 1).copied().unwrap_or(whole.len());
        whole[starts[rank]..end].trim().to_string()
    };
    (0..starts.len()).map(line).collect()
}

/// Checks the start of each line: the last one is followed by the list.
fn check(style: &str, expected: [&str; 6]) {
    let lines = printed(style);
    for (line, expected) in lines.iter().zip(expected) {
        assert!(line.starts_with(expected), "{style}: {line:?} is not {expected:?}\n{lines:#?}");
    }
}

#[test]
fn a_numbered_style_with_places() {
    check(
        "ieee",
        [
            "Alone [1].",
            "Place [1, p. 3].",
            "Words see [1, p. 3], also [2].",
            "Pair [1], [2].",
            "Said Smith et al. [1] and Taylor and Green [3, p. 3].",
            "Year [1, p. 3].",
        ],
    );
}

#[test]
fn a_numbered_style_without_places_prints_them_after() {
    check(
        "american-physics-society",
        [
            "Alone [1].",
            "Place [1] (p. 3).",
            "Words [see 1, p. 3, also 2].",
            "Pair [1,2].",
            "Said Smith et al. [1] and Taylor and Green [3] (p. 3).",
            "Year [1] (p. 3).",
        ],
    );
}

#[test]
fn a_style_of_authors_and_years() {
    check(
        "apa",
        [
            "Alone (Smith et al., 2022).",
            "Place (Smith et al., 2022, p. 3).",
            "Words (see Smith et al., 2022, p. 3; also Knuth, 1984).",
            "Pair (Knuth, 1984; Smith et al., 2022).",
            "Said Smith et al. (2022) and Taylor and Green (1937, p. 3).",
            "Year (2022, p. 3).",
        ],
    );
}

#[test]
fn two_authors_in_the_sentence_are_joined_by_the_word_of_the_language() {
    let text = "+++\ntitle = \"T\"\nlanguage = \"fr\"\nbibliography = [\"r.bib\"]\n+++\n\nSelon @two, vu [@two].\n";
    let page = page(text, "apa");
    assert!(page.contains("Selon Taylor et Green (1937), vu (Taylor & Green, 1937)."), "{page}");
}

#[test]
fn a_style_of_notes_names_the_authors_in_the_sentence() {
    let lines = printed("chicago-notes");
    assert!(lines[4].starts_with("Said Smith et al. 6 and Taylor and Green 7."), "{lines:#?}");
}

#[test]
fn words_go_inside_the_brackets_a_style_puts_around_the_whole() {
    for (cited, style, expected) in [
        ("[@two; see @four; @one]", "vancouver", "(1, see 2,3)"),
        ("[see @two; @four; @one]", "vancouver", "(see 1–3)"),
        ("[see @two; @four; @one]", "ieee", "see [1], [2], [3]"),
        ("[see -@four, p. 3; -@one]", "apa", "(see 2022, p. 3; 1984)"),
        ("[see @four, p. 3 (top)]", "apa", "(see Smith et al., 2022, p. 3 (top))"),
        ("[see @four, (top) p. 3; also @one]", "apa", "(see Smith et al., 2022, (top) p. 3; also Knuth, 1984)"),
        ("[see @four; also @none]", "apa", "(see Smith et al., 2022; also [none?])"),
        ("[see @four]", "chicago-author-date", "(see Smith et al. 2022)"),
    ] {
        let text = format!("+++\ntitle = \"T\"\nbibliography = [\"r.bib\"]\n+++\n\nSays {cited}.\n");
        let page = page(&text, style);
        assert!(page.contains(&format!("Says {expected}.")), "{style} {cited}: {page}");
    }
}

/// The list of a thesis, a book and a report in a style, as the PDF prints it.
fn list(style: &str) -> String {
    let entries = "@phdthesis{a, author = {van Lind, Tora}, title = {Beds}, school = {Nowhere}, year = {2018}}\n\
        @book{b, author = {Sorrel, Ruth}, title = {Heat}, publisher = {Imaginary}, edition = {2}, year = {2005}}\n\
        @techreport{c, author = {Pett, O.}, title = {Losses}, institution = {Somewhere}, year = {2001}}\n";
    let mut source = decker_science::bib::BibSource::parse(entries);
    source.for_typst(&mut BTreeSet::new());
    // What decker does for the styles that need it.
    if decker_science::bib::style_needs_words(style) {
        source = source.in_words().unwrap_or(source);
    }
    let text = format!(
        "+++\nbibliography = [\"r.bib\"]\n[layout.citations]\nstyle = \"{style}\"\n+++\n\nSee @a, @b and @c.\n"
    );
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
    let files = Files::none().with("r.bib", source.text().into_bytes());
    let done = decker_typeset::typeset(
        &Engine::new(),
        &document,
        &files,
        &Options::default().with_bibliography(&source.text()),
    );
    let page = done.expect("typeset").compiled.page_text(0).unwrap_or_default();
    page.replace(['\u{a0}', '\n'], " ").replace("  ", " ")
}

/// Every style that a layout of decker names, and the others people choose most.
#[test]
fn a_thesis_has_its_school_and_a_book_its_edition_in_every_style() {
    let styles = [
        "ieee",
        "apa",
        "chicago-author-date",
        "vancouver",
        "harvard-cite-them-right",
        "elsevier-with-titles",
        "springer-lecture-notes-in-computer-science",
        "springer-mathphys",
        "annual-reviews-author-date",
        "association-for-computing-machinery",
        "american-physics-society",
    ];
    let mut missing = Vec::new();
    for style in styles {
        let page = list(style);
        for word in ["Nowhere", "issertation", "2nd ed", "Somewhere", "van Lind"] {
            if !page.contains(word) {
                missing.push(format!("{style}: {word}: {page}"));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
