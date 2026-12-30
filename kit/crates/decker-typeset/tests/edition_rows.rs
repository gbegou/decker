//! Rows of equations with letters (3a, 3b) that only some editions have: numbered apart, they move no other number.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_doc::{Asked, Printed};
use decker_typeset::{typeset, Engine, Files, Options};

/// The text of the pages of an edition, without the spaces.
fn printed(text: &str, edition: Option<&str>) -> String {
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("read");
    let printed = Printed::new(&document, Asked { edition, ..Asked::default() }).expect("an edition");
    let done = typeset(&Engine::new(), printed.with_names(), &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    let pages = (0..done.compiled.page_count()).filter_map(|page| done.compiled.page_text(page));
    pages.collect::<String>().split_whitespace().collect()
}

#[test]
fn a_row_with_letters_in_a_tagged_block_moves_no_other_number() {
    let text = "$$ a = b $$ {#eq:a}\n\n::: {only=\"internal\"}\n$$ c = d $$ {#eq:c .lettered}\n\n\
                $$ e = f $$ {#eq:e .aligned}\n\nBy @eq:c and @eq:e.\n\n$$ g = h $$ {#eq:g}\n:::\n\n\
                $$ i = j $$ {#eq:i .lettered}\n\n$$ k = l $$ {#eq:k .aligned}\n\nNow @eq:a, @eq:i and @eq:k.\n";
    let (all, without) = (printed(text, Some("all")), printed(text, None));
    for said in ["(1)", "(2a)", "(2b)", "NowEquation(1),Equation(2a)andEquation(2b)."] {
        assert!(all.contains(said) && without.contains(said), "{said}\n{all}\n{without}");
    }
    for said in ["ByEquation(I1a)andEquation(I1b).", "(I2)"] {
        assert!(all.contains(said) && !without.contains(said), "{said}\n{all}\n{without}");
    }
    assert_eq!(all.matches("(I1a)").count(), 2, "{all}");
    assert!(!without.contains("(I"), "{without}");
}

#[test]
fn a_tagged_block_does_not_cut_the_row_it_is_in() {
    let text =
        "$$ a = b $$ {#eq:a .lettered}\n\n::: {only=\"internal\"}\nWhy.\n\n$$ c = d $$ {#eq:c .aligned}\n:::\n\n\
                $$ e = f $$ {#eq:e .aligned}\n\n$$ g = h $$ {#eq:g}\n\nNow @eq:a, @eq:e, @eq:g.\n";
    for edition in [Some("all"), None] {
        let pages = printed(text, edition);
        assert!(pages.contains("NowEquation(1a),Equation(1b),Equation(2)."), "{pages}");
        assert_eq!(pages.matches("(I1)").count(), usize::from(edition.is_some()), "{pages}");
        assert_eq!([pages.matches("(1b)").count(), pages.matches("(2)").count()], [2, 2], "{pages}");
    }
}
