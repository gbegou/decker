//! Tests of the writer: documents are written, and what is written compiles.

use decker_doc::{BlockAttrs, BlockKind, Document, Heading, Paragraph};
use decker_text::{CharStyle, Inline, Text};

use super::{write, Options};
use crate::{Engine, Files};

#[test]
fn an_empty_document_compiles() {
    let written = write(&Document::new(), &Options::default());
    Engine::new().compile(&written.source, &Files::none()).unwrap();
}

#[test]
fn headings_and_paragraphs_are_blocks_with_their_texts() {
    let mut document = Document::new();
    let heading = document.push(BlockKind::Heading(Heading { text: Text::plain("Waves"), ..Heading::default() }));
    let paragraph = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep *water*.") }));
    let written = write(&document, &Options::default());
    let ids: Vec<_> = written.blocks.iter().map(|(_, id)| *id).collect();
    assert_eq!(ids, [heading, paragraph]);
    let (range, _) = &written.blocks[1];
    assert_eq!(&written.source[range.clone()], "Deep \\*water\\*.");
    Engine::new().compile(&written.source, &Files::none()).unwrap();
}

#[test]
fn a_tag_is_cut_into_language_and_region() {
    use super::setup::split_tag;
    assert_eq!(split_tag("en-GB"), Some(("en".into(), Some("GB".into()))));
    assert_eq!(split_tag("pt_br"), Some(("pt".into(), Some("BR".into()))));
    assert_eq!(split_tag("sr-Latn-RS"), Some(("sr".into(), Some("RS".into()))));
    assert_eq!(split_tag("fr"), Some(("fr".into(), None)));
    assert_eq!(split_tag("zxx"), Some(("zxx".into(), None)));
    assert_eq!(split_tag("Klingon!"), None);
}

#[test]
fn the_region_of_the_document_and_the_languages_of_passages_reach_typst() {
    let mut document = Document::new();
    document.meta.language = "en-GB".into();
    let french = CharStyle { language: Some("fr-CA".into()), ..CharStyle::default() };
    let text = Text::from_inlines(vec![Inline::run("As said, ", CharStyle::default()), Inline::run("la vie", french)]);
    document.push(BlockKind::Paragraph(Paragraph { text }));
    let attrs = BlockAttrs { language: Some("de".into()), ..BlockAttrs::default() };
    document.insert(1, attrs, BlockKind::Paragraph(Paragraph { text: Text::plain("Wellen.") }));
    let written = write(&document, &Options::default());
    assert!(written.source.contains("\"region\": \"GB\""), "{}", written.source);
    assert!(written.source.contains("lang: \"fr\", region: \"CA\""), "{}", written.source);
    assert!(written.source.contains("lang: \"de\", region: none"), "{}", written.source);
    Engine::new().compile(&written.source, &Files::none()).unwrap();
}

#[test]
fn the_word_between_the_last_two_authors_is_the_documents_language() {
    use decker_doc::Author;
    let author = |name: &str| Author { name: name.into(), ..Author::default() };
    for (language, word) in [("en", "and"), ("fr", "et"), ("de", "und")] {
        let mut document = Document::new();
        document.meta.language = language.into();
        document.meta.authors = vec![author("A"), author("B"), author("C")];
        let written = write(&document, &Options::default());
        assert!(written.source.contains(&format!("\"and\": \"{word}\"")), "{language}: {}", written.source);
        Engine::new().compile(&written.source, &Files::none()).unwrap();
    }
}

#[test]
fn an_author_without_a_name_yet_is_not_printed() {
    use decker_doc::Author;
    let mut document = Document::new();
    document.meta.authors = vec![Author { name: "Ana Lopes".into(), ..Author::default() }];
    let alone = write(&document, &Options::default()).source;
    document.meta.authors.push(Author::default());
    assert_eq!(write(&document, &Options::default()).source, alone, "no comma after Ana Lopes");
}

#[test]
fn a_heading_without_a_number_does_not_start_the_numbers_of_the_formulas_again() {
    let text = "+++\n[layout.numbering]\nequations_by_section = true\n+++\n\n# One\n\n$$ a $$\n\n# Aside {.unnumbered}\n\n$$ b $$\n";
    let document = decker_doc::format::read(text, &std::collections::BTreeSet::new()).expect("a document");
    let layout = decker_layout::resolve(&document.layout, "en");
    let numbers = decker_doc::numbers(&document, &layout);
    let markup = |end| super::alone::Counted::default().and(&document.blocks()[..end], &numbers, &layout);
    assert_ne!(markup(2), markup(1), "the formula counts");
    assert_eq!(markup(3), markup(2), "the heading changes nothing");
}

#[test]
fn a_resolved_comment_leaves_no_mark_on_the_page() {
    let of = |resolved: &str| {
        let text = format!(
            "+++\n[[comments]]\nid = 1\nauthor = \"Ben\"\ntext = \"How cold?\"\n{resolved}+++\n\nIt is [cold]{{.comment id=\"1\"}}.\n"
        );
        let document = decker_doc::format::read(&text, &std::collections::BTreeSet::new()).unwrap();
        assert_eq!(decker_doc::review(&document).comments[0].quoted, "cold");
        let written = write(&document, &Options::default()).source;
        Engine::new().compile(&written, &Files::none()).unwrap();
        written.contains("decker.commented")
    };
    assert!(of(""));
    assert!(!of("resolved = true\n"));
}

#[test]
fn the_name_of_a_theorem_has_the_marks_of_its_language() {
    let text = "+++\nlanguage = \"de\"\n+++\n\n::: {.theorem name=\"Der 'Satz'\"}\nA.\n:::\n\n\
                ::: {.lemma lang=\"en\" name=\"Stokes' law\"}\nB.\n:::\n";
    let document = decker_doc::format::read(text, &std::collections::BTreeSet::new()).unwrap();
    let written = write(&document, &Options::default()).source;
    assert!(written.contains("Der ‚Satz‘") && written.contains("Stokes’ law"), "{written}");
}
