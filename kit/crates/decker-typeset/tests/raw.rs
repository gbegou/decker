//! Raw Typst: where its rules end.

use decker_doc::format::read;
use decker_doc::{Part, Position};
use decker_typeset::{typeset, Engine, Files, Geometry, Options, Typeset};

/// The document of some text, typeset.
fn printed(text: &str) -> Typeset {
    let document = read(text, &std::collections::BTreeSet::new()).expect("a document");
    typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset")
}

/// A document whose raw block prints small words, with a paragraph after it.
fn small(info: &str, after: &str) -> String {
    format!("Before it.\n\n```{{{info}}}\n#set text(size: 5pt)\n#let tide = [ebb]\nSmall print.\n```\n\n{after}\n")
}

/// The height of the caret in the last paragraph: that of its letters.
fn height_of_last(done: &Typeset) -> f64 {
    let block = done.written.texts.last().expect("a text").block;
    let geometry = Geometry::read(&done.compiled, &done.written);
    let caret = geometry.caret(&Position { block, part: Part::Body, offset: 3 }).expect("a caret");
    caret.bottom - caret.top
}

#[test]
fn the_rules_of_a_block_end_with_it() {
    let plain = height_of_last(&printed("Before it.\n\nThe paragraph after.\n"));
    let after = height_of_last(&printed(&small("=typst", "The paragraph after.")));
    assert!((plain - after).abs() < 0.01, "{plain} {after}");
    let on = height_of_last(&printed(&small("=typst .from-here", "The paragraph after.")));
    assert!(on < plain * 0.6, "{plain} {on}");
}

#[test]
fn a_name_is_known_after_its_block_when_it_is_asked() {
    let use_it = "```{=typst}\n#tide\n```";
    assert_eq!(printed(&small("=typst", use_it)).failed.len(), 1);
    assert!(printed(&small("=typst .from-here", use_it)).failed.is_empty());
}
