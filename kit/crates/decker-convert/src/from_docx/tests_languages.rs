//! Tests of the languages of Word files: `w:lang` and `w:noProof` on runs and in the defaults,
//! stray words, and the round trip of what the Word export writes.

use std::collections::BTreeSet;

use decker_doc::{Document, Printed};

use super::read;
use super::tests::{import, p, r, styled, written};
use crate::docx::tests::{body, exported, part};

/// The text of a document as decker's file format writes it, body only.
fn body_of(document: &Document) -> String {
    let text = decker_doc::format::write(document).expect("a document");
    text.rsplit("+++\n").next().unwrap_or_default().to_string()
}

/// A document written as Word and read back.
fn round_trip(text: &str) -> (Document, Document) {
    let place = tempfile::tempdir().expect("a folder");
    let original = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let written = crate::docx::write(&Printed::of(&original), place.path()).expect("written");
    (original, read(&written.bytes).expect("read").document)
}

/// The export writes a language on the runs that are not in the document's, the block's
/// language on each run of the block, and "no proofing" as a switch.
#[test]
fn the_export_writes_languages_on_runs() {
    let text = "+++\nlanguage = \"en-GB\"\n+++\n\nA [phrase en français]{lang=\"fr\"} and [plain]{lang=\"en-GB\"}.\n\n\
                ::: {lang=\"de\"}\nEin **Satz** hier.\n:::\n\nA [name]{lang=\"zxx\"}.\n";
    let document = body(text);
    assert!(
        document.contains("<w:rPr><w:lang w:val=\"fr-FR\"/></w:rPr><w:t xml:space=\"preserve\">phrase en français"),
        "{document}"
    );
    assert!(
        document.contains("<w:rPr><w:lang w:val=\"de-DE\"/></w:rPr><w:t xml:space=\"preserve\">Ein "),
        "{document}"
    );
    assert!(document.contains("<w:rPr><w:b/><w:lang w:val=\"de-DE\"/></w:rPr>"), "{document}");
    assert!(document.contains("<w:rPr><w:noProof/></w:rPr><w:t xml:space=\"preserve\">name"), "{document}");
    // A run in the document's own language says nothing.
    assert!(!document.contains("en-GB"), "{document}");
    let (_, parts) = exported("+++\nlanguage = \"en-GB\"\n+++\n\nText.\n");
    assert!(part(&parts, "word/styles.xml").contains("<w:lang w:val=\"en-GB\"/>"));
}

/// A document in no language has Word skip its proofing.
#[test]
fn a_document_with_no_language_is_not_proofed() {
    let (_, parts) = exported("+++\nlanguage = \"zxx\"\n+++\n\nText.\n");
    let styles = part(&parts, "word/styles.xml");
    assert!(styles.contains("<w:noProof/>") && !styles.contains("<w:lang"), "{styles}");
}

/// What the export writes is read back as the same languages: the document's (with its
/// region), runs, a block (as the language of each of its runs) and "no proofing".
#[test]
fn the_languages_come_back() {
    let text =
        "+++\nlanguage = \"en-GB\"\n+++\n\nAs he wrote, [la pensée n'est qu'un éclair]{lang=\"fr-CA\"}, and so on.\n\n\
                ::: {lang=\"de\"}\nEin Satz in **deutscher** Sprache.\n:::\n\nA [mark]{lang=\"zxx\"} here.\n";
    let (original, back) = round_trip(text);
    assert_eq!(back.meta.language, "en-GB");
    let body = body_of(&back);
    // The apostrophes are those that decker prints, which the file has.
    assert!(body.contains("[la pensée n’est qu’un éclair]{lang=\"fr-CA\"}"), "{body}");
    assert!(body.contains("[Ein Satz in **deutscher** Sprache.]{lang=\"de\"}"), "{body}");
    assert!(body.contains("[mark]{lang=\"zxx\"}"), "{body}");
    assert_eq!(original.meta.language, back.meta.language);
}

/// The language of the defaults is read with its region when it is not the usual one.
#[test]
fn the_default_language_keeps_an_unusual_region() {
    for (written, read_as) in
        [("en-US", "en"), ("fr-FR", "fr"), ("fr-CA", "fr-CA"), ("pt-BR", "pt-BR"), ("en-AU", "en-AU")]
    {
        let (_, back) = round_trip(&format!("+++\nlanguage = \"{read_as}\"\n+++\n\nText.\n"));
        assert_eq!(back.meta.language, read_as, "{written}");
    }
}

/// A file from Word: the defaults say French; a run in English for a sentence is a passage,
/// a stray word Word tagged is not; a run with proofing off is "no proofing".
#[test]
fn stray_words_are_not_passages() {
    let english = |text: &str| styled("<w:lang w:val=\"en-GB\"/>", text);
    let body = p(
        "",
        &format!(
            "{}{}{}{}{}",
            r("Il écrit "),
            english("the waves are high today"),
            r(", puis "),
            english("tank"),
            styled("<w:noProof/>", " Ada"),
        ),
    );
    let imported = import(&body, &[]);
    assert_eq!(imported.document.meta.language, "fr");
    let text = written(&imported.document);
    assert!(text.contains("[the waves are high today]{lang=\"en-GB\"}"), "{text}");
    assert!(text.contains(", puis tank"), "{text}");
    assert!(text.contains("[ Ada]{lang=\"zxx\"}"), "{text}");
}

/// Two short runs of one language that follow each other are one passage.
#[test]
fn runs_of_a_language_are_counted_together() {
    let english = |text: &str| styled("<w:lang w:val=\"en-GB\"/>", text);
    let bold = styled("<w:b/><w:lang w:val=\"en-GB\"/>", "high");
    let body = p("", &format!("{}{}{}{}", r("Il écrit "), english("the waves are "), bold, english(" today")));
    let text = written(&import(&body, &[]).document);
    assert!(text.contains("{lang=\"en-GB\"}"), "{text}");
}
