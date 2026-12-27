//! What a label may be made of in a file from elsewhere: whatever it is, the paragraph that
//! refers to it is printed, with the number.

use std::collections::BTreeSet;

use decker_typeset::{typeset, Changes, Engine, Files, Options};

#[test]
fn a_label_typst_could_not_read_between_angle_brackets_is_referred_to_all_the_same() {
    let text =
        "# One {#s/one}\n\n$$ E = m c^2 $$ {#e/q+a}\n\n```c\nx\n```\n\n: C. {#l/a}\n\n| a |\n|---|\n| b |\n\n: T. {#t/a}\n\n\
                Look at @{s/one}, @{e/q+a}, @{l/a} and @{t/a}.\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let labels: Vec<String> = document.labels().into_iter().collect();
    assert_eq!(labels, ["e/q+a", "l/a", "s/one", "t/a"]);
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
}

#[test]
fn a_reference_to_a_replaced_figure_finds_the_one_that_is_printed() {
    let mark = |change: &str, block: &str| {
        format!("::: {{.{change} author=\"Ben\" date=\"2026-12-01T10:00:00Z\"}}\n{block}\n:::\n\n")
    };
    let table = |word: &str| format!("| {word} |\n|---|\n| b |\n\n: {word}. {{#tab:a}}");
    let text = mark("deletion", &table("Old")) + &mark("insertion", &table("New")) + "Look at @tab:a.\n";
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
    for (changes, number) in [(Changes::Marked, "2"), (Changes::Final, "1"), (Changes::Original, "1")] {
        let options = Options { changes, ..Options::default() };
        let done = typeset(&Engine::new(), &document, &Files::none(), &options).expect("typeset");
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        let page = done.compiled.page_text(0).unwrap_or_default().replace('\u{a0}', " ");
        assert!(page.contains(&format!("Look at Table {number}.")), "{changes:?}: {page}");
    }
}
