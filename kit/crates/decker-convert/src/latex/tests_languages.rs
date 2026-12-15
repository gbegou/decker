//! Tests of the languages in the LaTeX export: `babel` options, passages and blocks, and what
//! is said when a language has no name.

use std::collections::BTreeSet;

use super::write;

/// Writes a document given in decker's file format.
fn tex(source: &str) -> super::Written {
    let document = decker_doc::format::read(source, &BTreeSet::new()).expect("a document");
    write(&document, None)
}

/// The main language is the last option of `babel`; the others come before it.
#[test]
fn the_main_language_is_last() {
    let written =
        tex("+++\nlanguage = \"en-GB\"\n+++\n\nA [phrase en français]{lang=\"fr\"} and [more]{lang=\"de\"}.\n");
    assert!(written.tex.contains("\\usepackage[french,ngerman,british]{babel}"), "{}", written.tex);
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
}

/// A run in another language is `\foreignlanguage`; one in the language around it is not.
#[test]
fn a_run_is_a_foreign_language() {
    let written =
        tex("+++\nlanguage = \"en\"\n+++\n\nAs he wrote, [la **pensée**]{lang=\"fr\"}, and [plain]{lang=\"en-US\"}.\n");
    assert!(
        written.tex.contains("\\foreignlanguage{french}{la }\\textbf{\\foreignlanguage{french}{pensée}}"),
        "{}",
        written.tex
    );
    assert!(written.tex.contains("and plain."), "{}", written.tex);
    assert!(written.tex.contains("\\usepackage[french,english]{babel}"), "{}", written.tex);
}

/// A block in another language is an `otherlanguage` environment; its runs are told from
/// the language of the block, not of the document.
#[test]
fn a_block_is_an_other_language_environment() {
    let source = "+++\nlanguage = \"en\"\n+++\n\n::: {lang=\"fr\"}\nNous [étudions]{lang=\"fr\"} les [waves]{lang=\"en\"}.\n:::\n\nEnglish again.\n";
    let written = tex(source);
    assert!(
        written.tex.contains("\\begin{otherlanguage}{french}\nNous étudions les \\foreignlanguage{english}{waves}.\n\\end{otherlanguage}"),
        "{}",
        written.tex
    );
    assert!(written.tex.contains("\\end{otherlanguage}\n\nEnglish again."), "{}", written.tex);
}

/// A heading and a list item carry their language too.
#[test]
fn headings_and_items_carry_their_language() {
    let source =
        "+++\nlanguage = \"en\"\n+++\n\n## Résumé {.unnumbered lang=\"fr\"}\n\n::: {lang=\"fr\"}\n- Un point\n:::\n\n- Another\n";
    let written = tex(source);
    assert!(written.tex.contains("\\begin{otherlanguage}{french}\n\\subsection*{Résumé}"), "{}", written.tex);
    assert!(written.tex.contains("\\item \\foreignlanguage{french}{Un point"), "{}", written.tex);
}

/// A language `babel` has no name for is said once, the text is written as it is, and the
/// document is set as English when it is the document's own.
#[test]
fn a_language_without_a_name_is_reported() {
    let written =
        tex("+++\nlanguage = \"en\"\n+++\n\n[one]{lang=\"ja\"} and [two]{lang=\"ja\"} and [three]{lang=\"zxx\"}.\n");
    assert!(written.tex.contains("one and two and three."), "{}", written.tex);
    let codes: Vec<&str> = written.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    assert_eq!(codes, ["latex.language", "latex.language"], "{:?}", written.diagnostics);
    assert!(written.diagnostics[0].message.contains("ja"), "{:?}", written.diagnostics);
    let whole = tex("+++\nlanguage = \"ja\"\n+++\n\nText.\n");
    assert!(whole.tex.contains("\\usepackage[english]{babel}"), "{}", whole.tex);
    assert_eq!(whole.diagnostics.len(), 1);
}
