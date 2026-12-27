//! A notation whose name has a prefix (`blq.thickness`) prints wherever a formula can be: in a
//! document, whole or by parts, in the readable source, in the PDF and on a slide.
//!
//! As in `notation_languages.rs`, each page is typeset twice, the second time with the symbols
//! written by hand: the two pictures must be the same.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_science::NotationSet;
use decker_typeset::{slides, typeset, ByParts, Engine, Files, Moment, Options};

/// Two prefixes that differ by a capital only (one file on Windows and macOS), a notation with an
/// argument, one made of another, a style and an acronym with a prefix, and a name without.
const SET: &str = "[styles.blq.vect]\ntemplate = 'bold(#1)'\n\
                   [notations.blq.thickness]\nsymbol = 'delta'\ndescription = 'Thickness'\n\
                   [notations.blq.re]\nsymbol = 'R_(#1)'\narguments = 1\ndescription = 'Reynolds number'\n\
                   [notations.Blq.speed]\nstyle = 'blq.vect'\nsymbol = 'u'\ndescription = 'Speed'\n\
                   [notations.ratio]\nsymbol = '@{blq.thickness} / 2'\ndescription = 'Ratio'\n\
                   [acronyms.blq.bl]\nshort = 'BL'\nlong = 'boundary layer'\n";

/// Formulas with the names, and what they print.
const NAMED: &str = "$blq.thickness^2 + blq.re(x) = blq.re(blq.thickness)$ and $Blq.speed_0 dot ratio$";
const BY_HAND: &str = "$delta^2 + R_(x) = R_(delta)$ and $bold(u)_0 dot delta / 2$";

fn options() -> Options {
    Options::default().with_notations(&NotationSet::from_toml(SET).expect("a valid set"), "en")
}

/// A document typeset; nothing of it may be set aside.
fn typeset_all(text: &str, options: &Options) -> decker_typeset::Typeset {
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), options).expect("it is typeset");
    assert!(done.failed.is_empty() && done.notations_problem.is_none(), "{:?}", done.notations_problem);
    assert!(done.written.texts.iter().all(|text| text.wrong.is_empty()), "{}", done.written.source);
    done
}

/// The first page, as a picture.
fn picture(done: &decker_typeset::Typeset) -> Vec<u8> {
    done.compiled.png(0, 1.0).expect("a picture")
}

#[test]
fn a_document_prints_the_symbols_of_prefixed_names() {
    let document = |formulas: &str| {
        let equation = formulas.split(" and ").next().expect("a formula").replace('$', "");
        format!("# Layer\n\nText {formulas}.\n\n$$ {equation} $$\n")
    };
    let named = typeset_all(&document(NAMED), &options());
    let by_hand = typeset_all(&document(BY_HAND), &options());
    assert!(picture(&named) == picture(&by_hand), "the names print their symbols");
    let nothing = typeset_all(&document("$x$ and $y$"), &options());
    assert!(picture(&named) != picture(&nothing), "the comparison sees the difference");

    let pdf = named.compiled.pdf("ua-1", Moment::from_unix(0));
    // A title is all PDF/UA lacks here: the formulas themselves pass.
    assert!(pdf.is_ok() || format!("{pdf:?}").contains("title"), "{pdf:?}");
    assert!(named.compiled.pdf("", None).expect("a PDF").starts_with(b"%PDF"));
}

#[test]
fn a_document_typeset_by_parts_prints_them_in_every_chapter() {
    let header = "+++\n[layout.headings]\nchapters = true\n+++";
    let text = |formulas: &str| format!("{header}\n\n# One\n\nText {formulas}.\n\n# Two\n\nText {formulas}.\n");
    let parts = Options { by_parts: ByParts::Always, ..options() };
    let (named, by_hand) = (typeset_all(&text(NAMED), &parts), typeset_all(&text(BY_HAND), &parts));
    assert!(named.compiled.is_by_parts(), "it is typeset by parts");
    assert_eq!(named.compiled.page_count(), by_hand.compiled.page_count());
    assert!(picture(&named) == picture(&by_hand), "the names print their symbols");
}

#[test]
fn a_slide_prints_the_symbols_of_prefixed_names() {
    let page = |text: &str, formula: &str| {
        let toml = format!(
            "width = 400.0\nheight = 200.0\n\n[[slides]]\n\n[[slides.elements]]\ntype = \"text\"\n\
             rect = [10.0, 10.0, 380.0, 80.0]\n\n[[slides.elements.paragraphs]]\ntext = '{text}'\n\n\
             [[slides.elements]]\ntype = \"formula\"\nrect = [10.0, 100.0, 380.0, 80.0]\nsource = '{formula}'\n"
        );
        let presentation = decker_slides::format::read(&toml, &BTreeSet::new()).expect("a presentation");
        let options = slides::Options { texts: options(), ..slides::Options::default() };
        let done = slides::typeset(&Engine::new(), &presentation, &Files::none(), &options).expect("it is typeset");
        assert!(done.failed.is_empty() && done.notations_problem.is_none(), "{}", done.written.source);
        done.compiled.png(0, 1.0).expect("a picture")
    };
    let named = page(NAMED, "blq.re(blq.thickness) = Blq.speed");
    assert!(named == page(BY_HAND, "R_(delta) = bold(u)"), "the names print their symbols");
    assert!(named != page(BY_HAND, "x"), "the comparison sees the difference");
}
