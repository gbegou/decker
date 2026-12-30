//! Tests of the languages read from Typst: `#set text`, `#text(lang:)` around words and around
//! blocks, and the way back from the project the Typst export writes.

use std::collections::BTreeSet;

use decker_doc::Printed;
use decker_typeset::{Engine, Files, Options};

use super::read;

/// Reads Typst and gives the document as its file.
fn imported(source: &str) -> String {
    let imported = read(source, "main.typ");
    decker_doc::format::write(&imported.document).expect("written")
}

/// The document's language takes its region, from `lang` and `region` in one rule or two.
#[test]
fn the_document_language_has_its_region() {
    assert!(imported("#set text(lang: \"en\", region: \"GB\")\n\nText.\n").contains("language = \"en-GB\""));
    assert!(imported("#set text(lang: \"fr\")\n\nText.\n").contains("language = \"fr\""));
    assert!(imported("#set text(lang: \"pt\")\n#set text(region: \"BR\")\n\nText.\n").contains("language = \"pt-BR\""));
    // A region alone goes with English, Typst's own default.
    assert!(imported("#set text(region: \"GB\")\n\nText.\n").contains("language = \"en-GB\""));
}

/// A call of `text` around words is a run in its language, unless it is the language in force.
#[test]
fn text_calls_around_words_are_runs() {
    let text = imported(
        "#set text(lang: \"en\")\nAs #text(lang: \"fr\", region: \"CA\")[la pensée] said, #text(lang: \"en\")[plain], \
         and #text(lang: \"de\", size: 9pt)[ein Wort].\n",
    );
    assert!(text.contains("[la pensée]{lang=\"fr-CA\"}"), "{text}");
    assert!(text.contains("said, plain, and"), "{text}");
    assert!(text.contains("[ein Wort]{lang=\"de\"}"), "{text}");
}

/// A call of `text` around blocks, and a `#set text` in a content block, give them a language.
#[test]
fn text_around_blocks_is_a_block_language() {
    let text = imported(
        "#set text(lang: \"en\")\nFirst.\n\n#text(lang: \"fr\")[\n= Résumé\n\nNous étudions.\n\nEncore.\n]\n\nLast.\n\n\
         #[\n#set text(lang: \"de\")\nEin Satz.\n\nNoch einer.\n]\n\nEnd.\n",
    );
    assert!(text.contains("# Résumé {lang=\"fr\"}"), "{text}");
    assert!(text.contains("::: {lang=\"fr\"}\nNous étudions.\n:::"), "{text}");
    assert!(text.contains("::: {lang=\"de\"}\nEin Satz.\n:::"), "{text}");
    assert!(text.contains("\nLast.\n"), "{text}");
    assert!(text.contains("\nEnd.\n"), "{text}");
    assert!(!text.contains("Last.\n:::"), "{text}");
}

/// A document exported as a Typst project, then read back.
fn there_and_back(source: &str) -> (String, String) {
    let place = tempfile::tempdir().expect("a folder");
    let to = place.path().join("exported");
    let document = decker_doc::format::read(source, &BTreeSet::new()).expect("a document");
    let files = Files::folder(place.path());
    crate::typst_project::export(&Engine::new(), &Printed::of(&document), &files, &Options::default(), &to)
        .expect("exported");
    let main = std::fs::read_to_string(to.join("main.typ")).expect("read");
    let text = imported(&main);
    (main, text)
}

/// A number written with a comma is a call in the exported file, and comes back as it was typed.
#[test]
fn a_decimal_comma_comes_back_as_it_was_typed() {
    let source = "+++\nlanguage = \"fr\"\n+++\n\nIl faut $x = 0,25$ ou $1, 2$.\n\n$$ y = sqrt(1,5) $$\n";
    let (main, text) = there_and_back(source);
    assert!(main.contains("decimal(\"0,25\")"), "{main}");
    assert!(text.contains("$x = 0,25$ ou $1, 2$"), "{text}");
    assert!(text.contains("y = sqrt(1,5)"), "{text}");
}

/// What the Typst export writes is read back with the same languages: the document's with its
/// region, a passage, and a block (as the language of its words, or of each block it holds).
#[test]
fn the_exported_project_is_read_back() {
    let source = "+++\nlanguage = \"en-GB\"\n+++\n\nAs [la pensée]{lang=\"fr-CA\"} said.\n\n\
                  ::: {lang=\"fr\"}\nNous étudions.\n:::\n\n## Résumé {.unnumbered lang=\"fr\"}\n";
    let (_, text) = there_and_back(source);
    assert!(text.contains("language = \"en-GB\""), "{text}");
    assert!(text.contains("[la pensée]{lang=\"fr-CA\"}"), "{text}");
    assert!(text.contains("[Nous étudions.]{lang=\"fr\"}"), "{text}");
    assert!(text.contains("Résumé"), "{text}");
}
