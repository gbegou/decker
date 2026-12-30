//! Tests of the lists a document prints of itself, in a Word file: figures, tables, listings,
//! index, notations, acronyms.

use std::path::Path;

use decker_doc::Printed;
use decker_science::notations::NotationSet;

use super::tests::{body, folder, part, parts, read, PAPER};
use super::write;

/// The notations of the tests: one with an argument, one in two languages, one acronym.
const NOTATIONS: &str = r##"version = 1
languages = ["en", "fr"]

[notations.velocity]
symbol = "u"
description = { en = "Velocity", fr = "Vitesse" }
units = "m/s"

[notations.norm]
symbol = "lr(|| #1 ||)"
description = "Norm"

[acronyms.cfd]
short = "CFD"
long = "computational fluid dynamics"
"##;

/// A list, as the file format says it.
fn list(name: &str) -> String {
    format!("\n::: {{.{name}}}\n:::\n")
}

/// The words of a body, tags left out, runs joined.
fn words(document: &str) -> String {
    let tree = roxmltree::Document::parse(document).expect("well formed");
    let paragraphs = tree.descendants().filter(|node| node.tag_name().name() == "p").map(|paragraph| {
        paragraph.descendants().filter(|node| node.tag_name().name() == "t").filter_map(|node| node.text()).collect()
    });
    paragraphs.collect::<Vec<String>>().join("\n")
}

#[test]
fn the_lists_of_figures_tables_and_listings_count_what_the_captions_count() {
    let document = body(&format!("{PAPER}{}{}{}", list("figures"), list("tables"), list("listings")));
    for kind in ["Figure", "Table", "Listing"] {
        assert!(document.contains(&format!(" TOC \\h \\z \\c &quot;{kind}&quot; ")), "the list of {kind}");
        assert!(document.contains(&format!(" SEQ {kind} ")), "the captions Word reads the list from: {kind}");
    }
    // What shows until Word updates its fields.
    let words = words(&document);
    for entry in
        ["Figure 1: The tank.", "Figure 2: Two views.", "Table 1: The runs.", "Listing 1: How the tide is printed."]
    {
        // Under the figure, and in the list.
        assert_eq!(words.matches(entry).count(), 2, "{entry} in {words}");
    }
    let begun = document.matches("w:fldCharType=\"begin\"").count();
    assert_eq!(begun, document.matches("w:fldCharType=\"end\"").count(), "each field is closed");
}

#[test]
fn a_list_of_nothing_is_still_a_whole_field() {
    let document = body(&format!("Text.\n{}{}", list("figures"), list("index")));
    assert_eq!(document.matches("w:fldCharType=\"begin\"").count(), 2, "{document}");
    assert_eq!(document.matches("w:fldCharType=\"end\"").count(), 2, "{document}");
    assert!(document.contains(" INDEX "), "{document}");
}

#[test]
fn the_notations_and_acronyms_are_listed_in_the_language_of_the_document() {
    let set = NotationSet::from_toml(NOTATIONS).expect("notations");
    let place = folder();
    for (language, velocity) in [("en", "Velocity"), ("fr", "Vitesse")] {
        let text =
            format!("+++\nlanguage = \"{language}\"\n+++\n\nText $velocity$.\n{}{}", list("symbols"), list("acronyms"));
        let written = write(&Printed::beside(&read(&text), &set), place.path()).expect("written");
        assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
        let document = part(&parts(&written.bytes), "word/document.xml");
        let words = words(&document);
        for word in [velocity, "Norm", "m/s", "CFD", "computational fluid dynamics"] {
            assert!(words.contains(word), "{word} in {words}");
        }
        // The symbols are formulas, not their names.
        assert!(!words.contains("velocity") && document.matches("<m:oMath>").count() >= 3, "{document}");
    }
}

#[test]
fn a_symbol_made_of_others_is_a_formula_of_their_symbols() {
    let notations = "[notations.speed]\nsymbol = 'u'\n[notations.flow.depth]\nsymbol = 'h'\n\
                     [notations.ratio]\nsymbol = '2@{speed} / @{flow.depth}'\n";
    let set = NotationSet::from_toml(notations).expect("notations");
    let text = format!("$ratio$\n{}", list("symbols"));
    let written = write(&Printed::beside(&read(&text), &set), folder().path()).expect("written");
    let document = part(&parts(&written.bytes), "word/document.xml");
    assert_eq!(document.matches("<m:f>").count(), 2, "{document}");
    assert!(!document.contains('@') && written.diagnostics.is_empty(), "{document}");
}

#[test]
fn without_notations_their_list_is_left_out_and_said_so() {
    let written = write(&Printed::of(&read(&format!("Text.\n{}", list("symbols")))), Path::new(".")).expect("written");
    let codes: Vec<_> = written.diagnostics.iter().map(|one| one.code).collect();
    assert_eq!(codes, ["docx.notations"]);
}
