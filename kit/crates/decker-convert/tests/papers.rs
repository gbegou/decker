//! The LaTeX papers of `kit/tests/outside/papers/`, imported and typeset: each has one shape that
//! stopped decker in a real paper. The real ones belong to their authors and are run by hand
//! (`docs/dev/building.md`); `kit/tests/outside/run.sh papers` gives the exports of these to LaTeX.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::path::{Path, PathBuf};

use decker_typeset::{typeset, Engine, Files, Options};

/// The folder of the papers.
fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/outside/papers")
}

/// The words of each page of a paper, once imported. What decker cannot typeset fails the test.
fn pages(name: &str) -> Vec<String> {
    let place = tempfile::tempdir().expect("a folder");
    let out = place.path().join("out");
    let (document, _) =
        decker_convert::import(&folder().join(name), &out).unwrap_or_else(|error| panic!("{name}: {error}"));
    let notations = std::fs::read_to_string(out.join("notations.toml")).ok();
    let notations = notations.map(|text| decker_science::NotationSet::from_toml(&text).expect("a notation file"));
    let options = Options { notations: notations.map(|set| set.to_typst("en")), ..Options::default() };
    let done = typeset(&Engine::new(), &document, &Files::folder(&out), &options)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(done.failed.is_empty(), "{name}: {:?}", done.failed);
    (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).expect("a page")).collect()
}

/// The first page with these words.
fn page_of(pages: &[String], words: &str) -> usize {
    pages.iter().position(|page| page.contains(words)).unwrap_or_else(|| panic!("no page has {words:?}: {pages:#?}"))
}

#[test]
fn every_paper_is_typeset() {
    let mut names: Vec<String> = std::fs::read_dir(folder())
        .expect("the folder of the papers")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .filter(|name| Path::new(name).extension().is_some_and(|ending| ending == "tex"))
        .collect();
    names.sort();
    assert!(names.len() >= 8, "{names:?}");
    for name in names {
        assert!(!pages(&name).concat().trim().is_empty(), "{name}: nothing is printed");
    }
}

#[test]
fn a_table_across_two_columns_is_whole_on_one_page() {
    let pages = pages("wide-long-table.tex");
    let page = page_of(&pages, "The thirty runs.");
    assert!((1..=30).all(|run| pages[page].contains(&format!("Run {run} {run}.5"))), "{pages:#?}");
}

#[test]
fn a_figure_with_no_room_under_a_spanning_one_is_on_the_next_page() {
    let pages = pages("spanning-figure.tex");
    assert_eq!(page_of(&pages, "The wide one."), 0, "{pages:#?}");
    assert_eq!(page_of(&pages, "The tall one."), 1, "{pages:#?}");
}
