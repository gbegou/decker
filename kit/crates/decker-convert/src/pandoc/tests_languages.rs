//! Tests of the languages in the pandoc export: `lang:` in the header, spans and divs in the
//! body, and the way back through the pandoc importer.

use std::collections::BTreeSet;

use super::write;
use decker_doc::Printed;

/// A document with a language of its own, a passage, a block and a heading in others.
const SOURCE: &str = "+++\nlanguage = \"en-GB\"\n+++\n\n\
    As [la pensée]{lang=\"fr-CA\"} said, and [a name]{lang=\"zxx\"}.\n\n\
    ::: {lang=\"fr\"}\nNous étudions les vagues.\n:::\n\n## Résumé {.unnumbered lang=\"fr\"}\n";

/// The header names the language with its region; the body keeps pandoc's own syntax.
#[test]
fn the_markdown_says_its_languages() {
    let document = decker_doc::format::read(SOURCE, &BTreeSet::new()).expect("a document");
    let markdown = write(&Printed::of(&document)).markdown;
    assert!(markdown.contains("lang: \"en-GB\"\n"), "{markdown}");
    assert!(markdown.contains("[la pensée]{lang=\"fr-CA\"}"), "{markdown}");
    assert!(markdown.contains("[a name]{lang=\"zxx\"}"), "{markdown}");
    assert!(markdown.contains("::: {lang=\"fr\"}\nNous étudions les vagues.\n:::"), "{markdown}");
    assert!(markdown.contains("## Résumé {.unnumbered lang=\"fr\"}"), "{markdown}");
}

/// What is written is read back as the same languages, by the importer of pandoc Markdown.
#[test]
fn the_languages_come_back() {
    let document = decker_doc::format::read(SOURCE, &BTreeSet::new()).expect("a document");
    let markdown = write(&Printed::of(&document)).markdown;
    let back = crate::from_pandoc::read(&markdown, "main.md").document;
    assert_eq!(back.meta.language, "en-GB");
    let body = |document: &decker_doc::Document| {
        let text = decker_doc::format::write(document).expect("a document");
        text.rsplit("+++\n").next().unwrap_or_default().to_string()
    };
    assert_eq!(body(&back), body(&document));
}

/// What pandoc writes itself (`lang=fr` without quotes, a language in the header) is read too.
#[test]
fn pandocs_own_spelling_is_read() {
    let source =
        "---\nlang: fr-CA\n---\n\nAs [words]{lang=fr} said.\n\n::: {lang=de}\nEin Satz.\n:::\n\n# Titre {lang=en-GB}\n";
    let document = crate::from_pandoc::read(source, "main.md").document;
    assert_eq!(document.meta.language, "fr-CA");
    let text = decker_doc::format::write(&document).expect("a document");
    assert!(text.contains("[words]{lang=\"fr\"}"), "{text}");
    assert!(text.contains("::: {lang=\"de\"}\nEin Satz.\n:::"), "{text}");
    assert!(text.contains("# Titre {lang=\"en-GB\"}"), "{text}");
}

/// The items of a list in a chapter of another language stay one list, and its paragraphs one block.
#[test]
fn a_chapter_in_another_language_keeps_its_lists() {
    let source = "# Two {section-lang=\"en\"}\n\nFirst.\n\n1. One\n2. Two\n\nLast.\n\n# Trois\n\nFin.\n";
    let document = decker_doc::format::read(&format!("+++\nlanguage = \"fr\"\n+++\n\n{source}"), &BTreeSet::new());
    let markdown = write(&Printed::of(&document.expect("a document"))).markdown;
    let expected = "::: {lang=\"en\"}\nFirst.\n\n1. One\n2. Two\n\nLast.\n:::\n\n# Trois\n\nFin.\n";
    assert!(markdown.ends_with(expected), "{markdown}");
}
