//! A notation's symbol and an acronym's forms follow the language of the passage where
//! they are printed, in a document and on a slide.
//!
//! Each case is typeset twice: once with the notation, once with the symbol it should
//! print written by hand. The two pictures of the page must be the same, pixel for pixel.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_science::NotationSet;
use decker_typeset::slides;
use decker_typeset::{typeset, Engine, Files, Options};

/// Notations in English and French: the Mach number differs, the velocity does not, and
/// the acronym of computational fluid dynamics has French forms.
fn set() -> NotationSet {
    NotationSet::from_toml(
        "languages = ['en', 'fr']\n\
         [notations.mach]\nsymbol = { en = 'upright(\"Ma\")', fr = 'upright(\"M\")' }\n\
         [notations.velocity]\nsymbol = 'u'\n\
         [acronyms.cfd]\nshort = { en = 'CFD', fr = 'MFN' }\nlong = { en = 'fluid dynamics', fr = 'fluides numériques' }\n",
    )
    .expect("a valid set")
}

/// The first page of a document, as a picture.
fn document_page(text: &str, options: &Options) -> Vec<u8> {
    let acronyms: BTreeSet<String> = ["cfd".to_string()].into();
    let document = decker_doc::format::read(text, &acronyms).expect("a document");
    let typeset = typeset(&Engine::new(), &document, &Files::none(), options).expect("it is typeset");
    assert!(typeset.failed.is_empty(), "{:?}\n{}", typeset.failed, typeset.written.source);
    typeset.compiled.png(0, 1.0).expect("a picture")
}

#[test]
fn a_french_passage_of_an_english_document_prints_the_french_symbol() {
    let with = Options::default().with_notations(&set(), "en");
    let header = "+++\nlanguage = \"en-GB\"\n+++\n\n";
    let page = |body: &str, options: &Options| document_page(&format!("{header}{body}\n"), options);
    let french = page("Ratio $mach$ and [le rapport $mach$ du fluide]{lang=\"fr\"}.", &with);
    let by_hand = page("Ratio $upright(\"Ma\")$ and [le rapport $upright(\"M\")$ du fluide]{lang=\"fr\"}.", &with);
    assert!(french == by_hand, "the French passage prints M, the English one Ma");
    let wrong = page("Ratio $upright(\"Ma\")$ and [le rapport $upright(\"Ma\")$ du fluide]{lang=\"fr\"}.", &with);
    assert!(french != wrong, "the comparison sees the difference");

    // A block in French, and an acronym in it.
    let block = page("::: {lang=\"fr\"}\nLe rapport $mach$ en @cfd.\n:::", &with);
    let block_by_hand = page("::: {lang=\"fr\"}\nLe rapport $upright(\"M\")$ en fluides numériques (MFN).\n:::", &with);
    assert!(block == block_by_hand, "a French block prints the French symbol and acronym");
}

#[test]
fn a_symbol_the_same_in_every_language_is_written_plainly() {
    let options = Options::default().with_notations(&set(), "en");
    let module = options.notations.as_deref().expect("a module");
    assert!(module.contains("#let velocity = $u$"), "{module}");
    assert!(module.contains("#let mach = notation-in-language("), "{module}");
    let forms = &options.acronyms["cfd"];
    assert_eq!((forms.short.as_str(), forms.languages.len()), ("CFD", 1));
}

/// The page of a presentation of one slide whose text box holds `text`.
fn slide_page(text: &str, element_language: &str) -> Vec<u8> {
    let toml = format!(
        "width = 400.0\nheight = 120.0\nlanguage = \"en\"\n\n[[slides]]\n\n[[slides.elements]]\ntype = \"text\"\n\
         rect = [10.0, 10.0, 380.0, 100.0]\n{element_language}\n[[slides.elements.paragraphs]]\ntext = '{text}'\n"
    );
    let presentation = decker_slides::format::read(&toml, &BTreeSet::new()).expect("a presentation");
    let texts = Options::default().with_notations(&set(), "en");
    let options = slides::Options { texts, ..slides::Options::default() };
    let typeset = slides::typeset(&Engine::new(), &presentation, &Files::none(), &options).expect("it is typeset");
    assert!(typeset.failed.is_empty(), "{}", slides::write(&presentation, &options).source);
    typeset.compiled.png(0, 1.0).expect("a picture")
}

#[test]
fn on_a_slide_the_passage_or_the_text_box_decides() {
    let passage = slide_page("Ratio $mach$, [le rapport $mach$]{lang=\"fr\"}", "");
    let by_hand = slide_page("Ratio $upright(\"Ma\")$, [le rapport $upright(\"M\")$]{lang=\"fr\"}", "");
    assert!(passage == by_hand, "a French passage on a slide prints M");
    let element = slide_page("Le rapport $mach$", "language = \"fr\"");
    let element_by_hand = slide_page("Le rapport $upright(\"M\")$", "language = \"fr\"");
    assert!(element == element_by_hand, "a text box in French prints M");
}
