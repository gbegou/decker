//! What a label may be made of in a file from elsewhere: whatever it is, the paragraph that
//! refers to it is printed, with the number.

use std::collections::BTreeSet;

use decker_typeset::{typeset, Engine, Files, Options};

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
