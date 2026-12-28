//! Numberings with words in them ("Exercise 1"): what the pages print, and that the numbers decker counts
//! itself, for the window and the other formats, are the same.

use std::collections::BTreeSet;

use decker_doc::Document;
use decker_typeset::{typeset, Engine, Files, Held, Options};

/// A document whose headings and lists are numbered so.
fn document(headings: &str, own: bool, lists: &str) -> Document {
    let text = format!(
        "+++\n[layout]\nbase = \"A4 article\"\nbase_version = 1\n\n[layout.headings]\nnumbering = \"{headings}\"\n\
         own_number_only = {own}\n\n[layout.lists]\nnumbering = \"{lists}\"\n+++\n\n\
         # Waves {{#sec:one}}\n\n# Tides {{#sec:two}}\n\n## Moon {{#sec:moon}}\n\n\
         1. Alpha\n    1. Beta\n2. Gamma\n\nSee @sec:two, @sec:moon and [-@sec:two].\n"
    );
    decker_doc::format::read(&text, &BTreeSet::new()).expect("a document")
}

/// The text of the first page, its spaces and its line ends as single spaces.
fn page(document: &Document, options: &Options) -> String {
    let done = typeset(&Engine::new(), document, &Files::none(), options).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    let text = done.compiled.page_text(0).unwrap_or_default();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_heading_has_its_word_and_a_reference_to_it_says_the_same() {
    for (pattern, first, second, deep) in [
        ("Exercise 1", "Exercise 1", "Exercise 2", "Exercise 2.1"),
        ("Exercice 1", "Exercice 1", "Exercice 2", "Exercice 2.1"),
        ("Partie I", "Partie I", "Partie II", "Partie II.I"),
        ("Annexe A", "Annexe A", "Annexe B", "Annexe B.A"),
        ("(1)", "(1)", "(2)", "(2.1)"),
    ] {
        let document = document(pattern, false, "1.");
        // Counted by Typst, then written by decker.
        for options in [Options::default(), Options { held: Some(Held::updated(&document)), ..Options::default() }] {
            let page = page(&document, &options);
            for printed in [format!("{first} Waves"), format!("{second} Tides"), format!("{deep} Moon")] {
                assert!(page.contains(&printed), "{pattern}: {printed} in {page}");
            }
            let said = if pattern == "(1)" {
                "See Section 2, Section 2.1 and 2.".into()
            } else {
                let number = second.rsplit(' ').next().unwrap_or_default();
                format!("See {second}, {deep} and {number}.")
            };
            assert!(page.contains(&said), "{pattern}: {said} in {page}");
        }
    }
}

#[test]
fn a_heading_that_prints_its_own_number_only_keeps_the_word_to_the_first_level() {
    let page = page(&document("Exercise 1", true, "1."), &Options::default());
    assert!(page.contains("Exercise 2 Tides 1 Moon"), "{page}");
}

#[test]
fn a_list_can_say_a_word_too() {
    let page = page(&document("1.1", false, "Question 1.a"), &Options::default());
    for item in ["Question 1 Alpha", "Question a Beta", "Question 2 Gamma"] {
        assert!(page.contains(item), "{item} in {page}");
    }
}
