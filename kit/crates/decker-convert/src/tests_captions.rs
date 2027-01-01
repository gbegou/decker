//! Captions and references in the files of Word and of pandoc: what they carry of the layout, and what comes back.

use decker_doc::{Document, Printed};

use crate::docx::tests::PICTURE;

/// A figure, a table and an equation, with a reference to each.
const PAPER: &str = "See @fig:a, @tab:a and @eq:a, also -@fig:a.\n\n![The tank.](a.png){#fig:a}\n\n\
    | a |\n|---|\n| b |\n\n: Depths. {#tab:a}\n\n$$ a = b $$ {#eq:a}\n";

fn document(head: &str) -> Document {
    decker_doc::format::read(&format!("+++\n{head}\n+++\n\n{PAPER}"), &[].into()).expect("a document")
}

/// The file of Word, its text and what an import finds in it.
fn word(head: &str) -> (String, Document) {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("a.png"), PICTURE).expect("written");
    let bytes = crate::docx::write(&Printed::of(&document(head)), folder.path()).expect("written").bytes;
    let back = crate::from_docx::read(&bytes).expect("read").document;
    let parts = crate::docx::tests::parts(&bytes);
    (crate::docx::tests::part(&parts, "word/document.xml"), back)
}

/// What a person reads in the file: its letters, without its marks and the instructions of its fields.
fn read(xml: &str) -> String {
    let runs = xml.replace("<w:br/>", "<w:t>|</w:t>");
    let runs = runs.split("<w:t").skip(1).filter_map(|rest| {
        let (head, rest) = rest.split_once('>')?;
        (head.is_empty() || head.starts_with(' ')).then(|| rest.split("</w:t>").next().unwrap_or_default())
    });
    runs.collect::<String>().replace('\u{a0}', " ")
}

#[test]
fn word_has_the_captions_and_the_references_of_the_layout() {
    for (head, expected) in [
        ("", "See Figure 1, Table 1 and Equation (1), also 1.;Figure 1. The tank.;Table 1. Depths."),
        ("language = \"fr\"", "See figure 1, tableau 1 and équation (1), also;Figure 1 – The tank."),
        ("[layout.captions]\nlabel = \"short\"\nseparator = \"line-break\"", "See Figure 1;Fig. 1|The tank."),
        ("[layout.captions]\nlabel = \"number\"", "See Figure 1;1. The tank."),
        ("[layout.references]\nform = \"short\"", "See Fig. 1, Table 1 and Eq. (1), also;Figure 1. The tank."),
        ("[layout.captions.kinds.equation]\nlabel = \"short\"", "Equation (1);Eq. (1)"),
    ] {
        let (xml, _) = word(head);
        let text = read(&xml);
        for words in expected.split(';') {
            assert!(text.contains(words), "{head}: no {words:?} in {text}");
        }
    }
    let (xml, _) = word("[layout.captions]\nlabel = \"none\"");
    assert!(read(&xml).contains("The tank.") && !read(&xml).contains("1. The tank."), "{}", read(&xml));
}

#[test]
fn word_computes_a_number_with_another_word_before_it() {
    let (xml, _) = word("[layout.references]\nform = \"short\"");
    assert!(xml.contains(" REF _RefN2_fig_a \\h \\* CHARFORMAT "), "{xml}");
    assert!(xml.contains("w:name=\"_RefN2_fig_a\""), "the number has a bookmark of its own: {xml}");
    let (xml, _) = word("[layout.references]\nlinks = false");
    assert!(xml.contains(" REF _Ref2_fig_a \\* CHARFORMAT "), "no link: {xml}");
}

#[test]
fn references_come_back_from_word() {
    let said = |document: &Document| decker_doc::format::write_block(&document.blocks()[0]);
    let (_, back) = word("");
    assert_eq!(said(&back), "See @fig:a, @tab:a and @eq:a, also -@fig:a.");
    let (_, back) = word("[layout.references]\nform = \"short\"");
    assert_eq!(said(&back), "See [@fig:a]{.short}, @tab:a and [@eq:a]{.short}, also -@fig:a.");
}

#[test]
fn a_kind_with_a_size_of_its_own_has_a_style_of_word() {
    let (xml, _) = word("[layout.captions.kinds.table]\nsize = 0.8\nalign = \"left\"\nposition = \"below\"");
    assert!(xml.contains("<w:pStyle w:val=\"TableCaption\"/><w:jc w:val=\"left\"/>"), "{xml}");
    assert!(xml.find("</w:tbl>") < xml.find("Depths."), "{xml}");
}

#[test]
fn pandoc_is_told_the_words_and_says_what_it_cannot_have() {
    let written = |head: &str| crate::pandoc::write(&Printed::of(&document(head)));
    let usual = written("");
    assert!(usual.markdown.contains("See @fig:a, @tbl:a and @eq:a, also [-@fig:a]."), "{}", usual.markdown);
    assert!(usual.markdown.contains("titleDelim: \".\"\n"), "{}", usual.markdown);
    assert!(usual.diagnostics.is_empty(), "{:?}", usual.diagnostics);
    let other = written("[layout.captions]\nstyle = \"bold\"\n[layout.captions.kinds.figure]\nlabel = \"short\"\n[layout.references]\nform = \"short\"");
    for line in ["figureTitle: \"Fig.\"\n", "figPrefix: \"Fig.\"\n", "eqnPrefix: \"Eq.\"\n"] {
        assert!(other.markdown.contains(line), "{line}: {}", other.markdown);
    }
    assert!(other.diagnostics.iter().any(|one| one.code == "pandoc.captions"), "{:?}", other.diagnostics);
}
