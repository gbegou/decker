//! Tests of the languages read from LaTeX: `babel`, `polyglossia`, passages and blocks, and the
//! way back from what the LaTeX export writes.

use std::collections::BTreeSet;

use decker_doc::{BlockKind, Document, Printed};

use super::read;

/// The document of a LaTeX source, whose body is `body`.
fn document(preamble: &str, body: &str) -> Document {
    read(&format!("\\documentclass{{article}}\n{preamble}\n\\begin{{document}}\n{body}\n\\end{{document}}\n"), "a.tex")
        .document
}

/// The text of a document as decker's file format writes it.
fn written(document: &Document) -> String {
    decker_doc::format::write(document).expect("a document")
}

/// The main language is the last option of `babel`, or the one `main=` names; the class's
/// options count; a regional name gives a region.
#[test]
fn the_document_language_is_the_main_option() {
    assert_eq!(document("\\usepackage[french,english]{babel}", "Text.").meta.language, "en");
    assert_eq!(document("\\usepackage[english,french]{babel}", "Text.").meta.language, "fr");
    assert_eq!(document("\\usepackage[main=english,french]{babel}", "Text.").meta.language, "en");
    assert_eq!(document("\\usepackage[french,british]{babel}", "Text.").meta.language, "en-GB");
    assert_eq!(document("\\usepackage[canadien]{babel}", "Text.").meta.language, "fr-CA");
    assert_eq!(document("\\usepackage[brazilian,shorthands=off]{babel}", "Text.").meta.language, "pt-BR");
    let class = read(
        "\\documentclass[german,a4paper]{article}\n\\usepackage{babel}\n\\begin{document}\nText.\n\\end{document}\n",
        "a.tex",
    );
    assert_eq!(class.document.meta.language, "de");
}

/// `polyglossia` names the main language with `\setmainlanguage` and a variant.
#[test]
fn polyglossia_names_the_main_language() {
    let preamble = "\\usepackage{polyglossia}\n\\setmainlanguage[variant=british]{english}\n\\setotherlanguage{french}";
    assert_eq!(document(preamble, "Text.").meta.language, "en-GB");
    let preamble = "\\usepackage{polyglossia}\n\\setdefaultlanguage{german}";
    assert_eq!(document(preamble, "Text.").meta.language, "de");
}

/// A name no table has is said once, and the language stays empty.
#[test]
fn an_unknown_language_is_reported() {
    let imported = read(
        "\\documentclass{article}\n\\usepackage[klingon]{babel}\n\\begin{document}\n\\foreignlanguage{klingon}{a} \\foreignlanguage{klingon}{b}\n\\end{document}\n",
        "a.tex",
    );
    assert_eq!(imported.document.meta.language, "");
    let said: Vec<_> = imported.diagnostics.iter().filter(|diagnostic| diagnostic.code == "latex.language").collect();
    assert_eq!(said.len(), 1, "{:?}", imported.diagnostics);
}

/// A passage is a run in its language; `\selectlanguage` holds to the end of its group.
#[test]
fn passages_are_runs() {
    let text = written(&document(
        "\\usepackage[french,english]{babel}",
        "As he wrote, \\foreignlanguage{french}{la pensée}, then \\textfrench{encore}, {\\selectlanguage{german} drei Worte} and \\foreignlanguage{english}{plain}.",
    ));
    assert!(text.contains("[la pensée]{lang=\"fr\"}"), "{text}");
    assert!(text.contains("[encore]{lang=\"fr\"}"), "{text}");
    assert!(text.contains("[drei Worte]{lang=\"de\"}"), "{text}");
    assert!(text.contains("and plain."), "{text}");
}

/// Environments and `\selectlanguage` between paragraphs give their blocks a language.
#[test]
fn environments_and_selections_are_blocks() {
    let body = "English first.\n\n\\begin{otherlanguage}{french}\nNous étudions.\n\n\\section{Résumé}\n\\end{otherlanguage}\n\n\
                \\selectlanguage{german}\nDeutsch.\n\n\\selectlanguage{english}\nEnglish again.";
    let document = document("\\usepackage[french,english]{babel}", body);
    let languages: Vec<Option<&str>> = document.blocks().iter().map(|block| block.attrs.language.as_deref()).collect();
    assert_eq!(languages, [None, Some("fr"), Some("fr"), Some("de"), None]);
    assert!(matches!(document.blocks()[2].kind, BlockKind::Heading(_)));
}

/// The environment of a language of `polyglossia` is a block's language.
#[test]
fn a_polyglossia_environment_is_a_block() {
    let preamble = "\\usepackage{polyglossia}\n\\setmainlanguage{english}\n\\setotherlanguage{french}";
    let document = document(preamble, "\\begin{french}\nBonjour tout le monde.\n\\end{french}");
    assert_eq!(document.blocks()[0].attrs.language.as_deref(), Some("fr"));
}

/// Inside a block of another language, a passage in the document's language is a run.
#[test]
fn a_run_in_the_documents_language_inside_a_block_of_another() {
    let body =
        "\\begin{otherlanguage}{french}\nUn mot \\foreignlanguage{english}{of English} ici.\n\\end{otherlanguage}";
    let document = document("\\usepackage[french,english]{babel}", body);
    let text = written(&document);
    assert!(text.contains("lang=\"fr\""), "{text}");
    assert!(text.contains("[of English]{lang=\"en\"}"), "{text}");
}

/// What the LaTeX export writes is read back as the same languages.
#[test]
fn the_export_is_read_back() {
    let source = "+++\nlanguage = \"en-GB\"\n+++\n\nAs [la pensée]{lang=\"fr\"} and [more]{lang=\"de-AT\"} said.\n\n\
                  ::: {lang=\"fr\"}\nNous étudions [the waves]{lang=\"en-GB\"} ici.\n:::\n\nEnd.\n";
    let original = decker_doc::format::read(source, &BTreeSet::new()).expect("a document");
    let latex = crate::latex::write(&Printed::of(&original)).tex;
    let back = read(&latex, "main.tex").document;
    assert_eq!(back.meta.language, "en-GB", "{latex}");
    // The words are the same, with the same languages around them.
    let body = |document: &Document| written(document).rsplit("+++\n").next().unwrap_or_default().to_string();
    assert_eq!(body(&back), body(&original), "{latex}");
}
