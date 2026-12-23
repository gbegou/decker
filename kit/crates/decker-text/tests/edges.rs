//! The edges of the rules: where a limit begins, a formula that ends in a backslash, the
//! language of a formula between two languages. Written from what changes to the code no test
//! noticed (mutation testing, December 2026).

use decker_text::markdown::{self, Names};
use decker_text::nesting::{formula_is_too_deep, DEEPEST_FORMULA};
use decker_text::{InlineKind, Text};

/// A text read from Markdown.
fn read(markdown: &str) -> Text {
    markdown::read(markdown, &Names::default())
}

#[test]
fn a_formula_is_refused_exactly_beyond_the_limit() {
    let brackets = |count: usize| format!("{}x{}", "(".repeat(count), ")".repeat(count));
    assert!(!formula_is_too_deep(&brackets(DEEPEST_FORMULA)));
    assert!(formula_is_too_deep(&brackets(DEEPEST_FORMULA + 1)));
    let powers = |count: usize| format!("x{}", "^x".repeat(count));
    assert!(!formula_is_too_deep(&powers(DEEPEST_FORMULA)));
    assert!(formula_is_too_deep(&powers(DEEPEST_FORMULA + 1)));
}

#[test]
fn a_long_formula_is_not_taken_for_a_deep_one() {
    // A thousand powers, fractions or factorials beside one another are no depth.
    for term in ["a^b ", "a/b + ", "n! ", "(a^2)/(b) ", "(a) ", "x_(i j) "] {
        assert!(!formula_is_too_deep(&term.repeat(1000)), "{term}");
    }
    // A backslash before a bracket makes it a character.
    assert!(!formula_is_too_deep(&"\\(".repeat(1000)));
    // Spaces around the signs change nothing to the depth.
    assert!(formula_is_too_deep(&"x ^ ".repeat(1000)));
}

#[test]
fn a_formula_takes_the_language_of_what_is_around_it() {
    let languages = |markdown: &str| -> Vec<Option<String>> {
        read(markdown).languages().iter().map(|one| one.map(str::to_string)).collect()
    };
    let (french, none) = (Some("fr".to_string()), None);
    assert_eq!(languages("[la vitesse $u$ du fluide]{lang=fr}"), [french.clone(), french.clone(), french.clone()]);
    // At the end of the text, that of the one run beside it.
    assert_eq!(languages("[la vitesse]{lang=fr}$u$"), [french.clone(), french.clone()]);
    // Between two languages: neither.
    assert_eq!(languages("[la vitesse]{lang=fr}$u$ of the fluid"), [french, none.clone(), none]);
}

#[test]
fn the_link_the_caret_is_in_is_found_whole_and_not_its_neighbour() {
    let text = read("see [the *data* here](https://a.org)[there](https://b.org) or not");
    assert_eq!(text.link_around(6), Some(4..17), "through a change of style");
    assert_eq!(text.link_around(19), Some(17..22));
    assert_eq!(text.link_around(1), None);
    // The same address twice, with words between: only the one the caret is in.
    let twice = read("[one](https://a.org) and [two](https://a.org)");
    assert_eq!(twice.link_around(1), Some(0..3));
    assert_eq!(twice.link_around(9), Some(8..11));
}

#[test]
fn a_formula_that_ends_in_a_backslash_and_a_space_keeps_its_dollar() {
    for source in ["a\\ ", "a", "a\\\\ ", "  a  "] {
        let text = read("before $x$ after");
        let mut changed = text.clone();
        if let Some(InlineKind::Math(formula)) = changed.atom_at_mut(7) {
            formula.source = source.to_string();
        } else {
            panic!("the formula is at 7");
        }
        let written = markdown::write(&changed);
        assert_eq!(read(&written).to_plain(), text.to_plain(), "{source:?} in {written}");
    }
}

#[test]
fn what_a_text_says_of_itself_is_true() {
    assert!(Text::default().is_empty());
    assert!(!read("a").is_empty());
    assert!(!read("a").has_revisions());
    assert_eq!(read("a *b*").inlines().len(), 2);
    let inlines = Vec::from(read("a *b*"));
    assert_eq!(Text::from(inlines), read("a *b*"));
}
