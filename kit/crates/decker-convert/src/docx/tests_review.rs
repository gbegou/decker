//! Tests of the Word export of what co-authors exchange: tracked changes, comments and
//! notes.

use super::tests::{exported, part};
use decker_doc::Printed;

#[test]
fn tracked_changes_are_word_s_with_their_author_and_date() {
    let text = "Deep [shallow]{.deletion author=\"Ana\" date=\"2026-12-07T10:00:00Z\"}\
                [wide]{.insertion author=\"Ben\"} water.\n";
    let (_, parts) = exported(text);
    let document = part(&parts, "word/document.xml");
    let deleted = "w:author=\"Ana\" w:date=\"2026-12-07T10:00:00Z\">\
                   <w:r><w:delText xml:space=\"preserve\">shallow</w:delText></w:r></w:del>";
    assert!(document.contains(deleted), "{document}");
    assert!(
        document.contains("w:author=\"Ben\"><w:r><w:t xml:space=\"preserve\">wide</w:t></w:r></w:ins>"),
        "{document}"
    );
}

#[test]
fn a_block_added_as_a_tracked_change_has_its_paragraph_mark_added() {
    let text = "+++\n+++\n\nOne.\n\nTwo.\n";
    let mut document = super::tests::read(text);
    let second = document.blocks()[1].id;
    let revision =
        decker_text::Revision { change: decker_text::Change::Inserted, author: "Ana".into(), date: String::new() };
    let mut attrs = document.block(second).map(|block| block.attrs.clone()).unwrap_or_default();
    attrs.revision = Some(revision);
    let kind = document.block(second).map(|block| block.kind.clone()).expect("a block");
    // A document is changed by operations; building a new one is simpler here.
    let mut rebuilt = decker_doc::Document::new();
    rebuilt.push(document.blocks()[0].kind.clone());
    rebuilt.insert(1, attrs, kind);
    document = rebuilt;
    let written = super::write(&Printed::of(&document), std::path::Path::new(".")).expect("written");
    let parts = super::tests::parts(&written.bytes);
    let body = part(&parts, "word/document.xml");
    assert!(body.contains("<w:pPr><w:rPr><w:ins w:id="), "{body}");
    assert!(body.contains("w:author=\"Ana\"><w:r><w:t xml:space=\"preserve\">Two.</w:t>"), "{body}");
}

#[test]
fn comments_are_word_comments_with_their_replies() {
    let text = "+++\n[[comments]]\nid = 3\ntext = \"Is this the right depth?\"\nauthor = \"Ben Ruiz\"\n\
                date = \"2026-12-07T14:30:00Z\"\nresolved = true\n\n\
                [[comments.replies]]\ntext = \"Yes.\"\nauthor = \"Ana\"\n\n\
                [[comments]]\nid = 4\ntext = \"Lost.\"\n+++\n\n\
                The [deep **water**]{.comment id=\"3\"} is cold.\n\nNext.\n";
    let (written, parts) = exported(text);
    let document = part(&parts, "word/document.xml");
    let start = document.find("<w:commentRangeStart w:id=\"0\"/>").expect("a start");
    let end = document.find("<w:commentRangeEnd w:id=\"0\"/>").expect("an end");
    assert!(start < document.find(">deep </w:t>").unwrap_or(0));
    assert!(end > document.find(">water</w:t>").unwrap_or(usize::MAX));
    assert!(end < document.find("> is cold.</w:t>").unwrap_or(0), "{document}");
    assert!(document.contains("<w:commentReference w:id=\"1\"/>"), "the reply has its mark: {document}");
    let comments = part(&parts, "word/comments.xml");
    assert!(comments
        .contains("<w:comment w:id=\"0\" w:author=\"Ben Ruiz\" w:date=\"2026-12-07T14:30:00Z\" w:initials=\"BR\">"));
    assert!(comments.contains(">Is this the right depth?</w:t>"), "{comments}");
    assert!(comments.contains("<w:comment w:id=\"1\" w:author=\"Ana\" w:initials=\"A\">"), "{comments}");
    let extended = part(&parts, "word/commentsExtended.xml");
    assert!(extended.contains("w15:paraIdParent=\"10000000\" w15:done=\"1\""), "{extended}");
    assert!(part(&parts, "[Content_Types].xml").contains("/word/comments.xml"));
    assert!(part(&parts, "word/_rels/document.xml.rels").contains("Target=\"comments.xml\""));
    // The comment whose words are gone is left out, and said so.
    assert_eq!(written.diagnostics.len(), 1, "{:?}", written.diagnostics);
    assert_eq!(written.diagnostics[0].code, "docx.comment");
}

#[test]
fn a_comment_across_paragraphs_is_one_passage() {
    let text =
        "+++\n[[comments]]\nid = 1\ntext = \"Both.\"\n+++\n\n[One]{.comment id=\"1\"}.\n\n[Two]{.comment id=\"1\"}.\n";
    let (_, parts) = exported(text);
    let document = part(&parts, "word/document.xml");
    assert_eq!(document.matches("<w:commentRangeStart").count(), 1, "{document}");
    assert_eq!(document.matches("<w:commentRangeEnd").count(), 1, "{document}");
    assert!(document.find("<w:commentRangeEnd").unwrap_or(0) > document.find(">Two</w:t>").unwrap_or(usize::MAX));
}

#[test]
fn notes_are_footnotes_or_endnotes_as_the_layout_says() {
    let (_, parts) = exported("Deep.^[A note with $x^2$ and **bold**.]\n");
    let document = part(&parts, "word/document.xml");
    assert!(document.contains("<w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteReference w:id=\"1\"/>"));
    let notes = part(&parts, "word/footnotes.xml");
    assert!(notes.contains("<w:footnote w:id=\"1\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/>"), "{notes}");
    assert!(notes.contains("<m:oMath>") && notes.contains(">bold</w:t>"), "{notes}");
    let (_, parts) = exported("+++\n[layout.notes]\nendnotes = true\nnumbering = \"i\"\n+++\n\nDeep.^[At the end.]\n");
    assert!(part(&parts, "word/document.xml").contains("<w:endnoteReference w:id=\"1\"/>"));
    assert!(part(&parts, "word/endnotes.xml").contains(">At the end.</w:t>"));
    assert!(part(&parts, "word/settings.xml")
        .contains("<w:endnotePr><w:pos w:val=\"sectEnd\"/><w:numFmt w:val=\"lowerRoman\"/>"));
}

#[test]
fn track_changes_go_on_in_word_when_the_document_tracks_them() {
    let (_, parts) = exported("+++\ntrack_changes = true\n+++\n\nText.\n");
    assert!(part(&parts, "word/settings.xml").contains("<w:trackRevisions/>"));
}
