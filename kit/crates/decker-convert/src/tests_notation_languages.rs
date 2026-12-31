//! A notation's symbol and an acronym's forms follow the language of the passage where
//! they are used, in every output: LaTeX, Word, PowerPoint, pandoc Markdown and the
//! HTML of the clipboard. The lists of notations stay in the document's language.

use std::collections::BTreeSet;

use decker_doc::{Asked, Audience, Document, Printed};
use decker_science::NotationSet;
use decker_text::markdown::Names;
use decker_text::Text;

/// Notations in English and French: the symbol of `ratio` differs (α in English, β in
/// French), and so do the forms of the acronym `cfd`.
fn set() -> NotationSet {
    NotationSet::from_toml(
        "languages = ['en', 'fr']\n\
         [notations.ratio]\nsymbol = { en = { typst = 'alpha', latex = '\\alpha' }, fr = { typst = 'beta', latex = '\\beta' } }\n\
         description = { en = 'Ratio', fr = 'Rapport' }\n\
         [acronyms.cfd]\nshort = { en = 'CFD', fr = 'MFN' }\nlong = { en = 'fluid dynamics', fr = 'fluides numériques' }\n",
    )
    .expect("a valid set")
}

/// An English document with a French passage and a French block, each using both.
fn document() -> Document {
    let text = "+++\nlanguage = \"en-GB\"\n+++\n\n\
                English $ratio$ and [en français $ratio$ et @cfd ici]{lang=\"fr\"}.\n\n\
                ::: {lang=\"fr\"}\nUn bloc : $ratio$.\n:::\n";
    let acronyms: BTreeSet<String> = ["cfd".to_string()].into();
    decker_doc::format::read(text, &acronyms).expect("a document")
}

#[test]
fn latex_switches_by_babel_language() {
    let place = tempfile::tempdir().expect("a folder");
    let (written, _) =
        crate::latex::export(&Printed::beside(&document(), &set()), place.path(), place.path()).expect("exported");
    // The formula of the French passage is in French, so `\iflanguage` takes the French branch.
    assert!(written.tex.contains(r"\foreignlanguage{french}{$\ratio$}"), "{}", written.tex);
    assert!(written.tex.contains(r"English $\ratio$"), "{}", written.tex);
    let notations = std::fs::read_to_string(place.path().join(crate::latex::NOTATIONS_FILE)).expect("written");
    assert!(notations.contains(r"\newcommand{\ratio}{\ensuremath{\iflanguage{french}{\beta}{\alpha}}}"), "{notations}");
    assert!(notations.contains(r"short = {\iflanguage{french}{MFN}{CFD}}"), "{notations}");
}

#[test]
fn word_writes_each_formula_with_the_symbol_of_its_place() {
    let place = tempfile::tempdir().expect("a folder");
    let written = crate::docx::write(&Printed::beside(&document(), &set()), place.path()).expect("written");
    let body = crate::docx::tests::part(&crate::docx::tests::parts(&written.bytes), "word/document.xml");
    let symbols: Vec<&str> = body.match_indices(['α', 'β']).map(|(_, found)| found).collect();
    assert_eq!(symbols, ["α", "β", "β"], "English, the French passage, the French block");
    assert!(body.contains("fluides numériques (MFN)"), "the acronym in its French forms");
}

#[test]
fn powerpoint_follows_the_passage_and_the_text_box() {
    let toml =
        "language = \"en\"\n\n[[slides]]\n\n[[slides.elements]]\ntype = \"text\"\nrect = [10.0, 10.0, 300.0, 60.0]\n\n\
                [[slides.elements.paragraphs]]\ntext = '$ratio$ and [en $ratio$]{lang=\"fr\"}'\n\n\
                [[slides.elements]]\ntype = \"text\"\nrect = [10.0, 80.0, 300.0, 60.0]\nlanguage = \"fr\"\n\n\
                [[slides.elements.paragraphs]]\ntext = '$ratio$'\n";
    let presentation = decker_slides::format::read(toml, &BTreeSet::new()).expect("a presentation");
    let place = tempfile::tempdir().expect("a folder");
    let written = crate::pptx::write(
        &presentation
            .printed(Audience::Reads, Asked { edition: Some("all"), notations: Some(&set()), ..Default::default() })
            .expect("slides"),
        place.path(),
    )
    .expect("written");
    let xml = crate::pptx::tests::part(&crate::pptx::tests::parts(&written.bytes), "ppt/slides/slide1.xml");
    let symbols: Vec<&str> = xml.match_indices(['α', 'β']).map(|(_, found)| found).collect();
    // The formulas are Office math, each shape written again as a stand-in with sources.
    assert_eq!(symbols, ["α", "β", "β"], "English, the French passage, the French text box: {xml}");
    assert!(xml.contains("lang=\"fr-FR\""), "the text box's language is written on its runs");
}

#[test]
fn pandoc_writes_out_what_differs_in_another_language() {
    let written = crate::pandoc::write(&Printed::beside(&document(), &set()));
    let markdown = &written.markdown;
    assert!(markdown.contains(r"\newcommand{\ratio}{\ensuremath{\alpha}}"), "{markdown}");
    assert!(markdown.contains(r"English $\ratio$"), "{markdown}");
    assert!(markdown.contains(r"$\beta$"), "the French places print β: {markdown}");
    assert!(markdown.contains("MFN"), "{markdown}");
}

#[test]
fn the_clipboard_prints_the_symbols_of_each_place() {
    let set = set();
    let context = crate::html::Context { notations: Some(&set), values: None, by_exercise: None, language: "en" };
    let names = Names { acronyms: ["cfd".to_string()].into(), ..Names::default() };
    let text = decker_text::markdown::read("$ratio$ [et $ratio$ @cfd]{lang=\"fr\"}", &names);
    let html = crate::html::write_words(&text, None, &context);
    assert!(html.contains(r"$\alpha$") && html.contains(r"$\beta$"), "{html}");
    assert!(html.contains("fluides numériques (MFN)"), "{html}");
    let in_french_block = crate::html::write_words(
        &Text::from_inlines(vec![decker_text::Inline::math("ratio")]),
        Some((decker_doc::BlockId(1), Some("fr"))),
        &context,
    );
    assert!(in_french_block.contains(r"$\beta$"), "{in_french_block}");
    let blocks = crate::html::write_document_blocks(document().blocks(), &context);
    assert!(blocks.contains(r"$\beta$"), "{blocks}");
}
