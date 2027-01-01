//! Tests of the Word import on files built by hand. The helpers here, which build a Word
//! file from the XML of its body, are shared with `tests_word.rs`.

use std::io::Write as _;

use decker_doc::{BlockKind, Document};
use decker_text::{Change, InlineKind};

use super::{read, Imported};
use crate::ConvertError;

/// The namespaces a body uses, declared on its document.
pub(super) const NAMESPACES: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
     xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
     xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
     xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
     xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\" \
     xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\"";

/// The styles of the files built here: headings numbered by `numbering.xml`, a title, a
/// caption, list paragraphs; English with French as the language.
const STYLES: &str = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:lang w:val="fr-FR"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr><w:outlineLvl w:val="0"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Heading1"/><w:pPr><w:numPr><w:numId w:val="1"/><w:ilvl w:val="1"/></w:numPr><w:outlineLvl w:val="1"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/></w:style>
<w:style w:type="paragraph" w:styleId="Caption"><w:name w:val="caption"/></w:style>
<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/></w:style>
<w:style w:type="paragraph" w:customStyle="1" w:styleId="KeyPoint"><w:name w:val="Key point"/></w:style></w:styles>"#;

/// Numbering 1 numbers headings and lists, numbering 2 is bullets.
const NUMBERING: &str = r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#;

/// The relationships of the text: a picture, and two addresses.
const RELATIONSHIPS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/><Relationship Id="rId30" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://x.org/guide" TargetMode="External"/></Relationships>"#;

/// A Word file of a body, with the styles, numbering and relationships above, a picture,
/// and other parts that replace or add to them.
pub(super) fn docx(body: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document {NAMESPACES}><w:body>{body}\
         <w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1134\" w:bottom=\"1440\" \
         w:left=\"1134\"/></w:sectPr></w:body></w:document>"
    );
    let mut parts: Vec<(&str, String)> = vec![
        ("word/document.xml", document),
        ("word/styles.xml", STYLES.to_string()),
        ("word/numbering.xml", NUMBERING.to_string()),
        ("word/_rels/document.xml.rels", RELATIONSHIPS.to_string()),
    ];
    for (name, text) in extra {
        parts.retain(|(known, _)| known != name);
        parts.push((name, (*text).to_string()));
    }
    for (name, text) in parts {
        zip.start_file(name, options).expect("a part");
        zip.write_all(text.as_bytes()).expect("written");
    }
    zip.start_file("word/media/image1.png", options).expect("a part");
    zip.write_all(&super::tests_round_trip::PICTURE).expect("written");
    zip.finish().expect("an archive").into_inner()
}

/// A paragraph in a style (none when empty) around runs.
pub(super) fn p(style: &str, inner: &str) -> String {
    let style = if style.is_empty() { String::new() } else { format!("<w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>") };
    format!("<w:p>{style}{inner}</w:p>")
}

/// A run of words.
pub(super) fn r(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

/// A run of words with run properties.
pub(super) fn styled(properties: &str, text: &str) -> String {
    format!("<w:r><w:rPr>{properties}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

/// A field: its instruction, and the words it shows.
pub(super) fn field(instruction: &str, shown: &str) -> String {
    format!(
        "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> {instruction} \
         </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>{}\
         <w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
        r(shown)
    )
}

/// Reads a file built of a body.
pub(super) fn import(body: &str, extra: &[(&str, &str)]) -> Imported {
    read(&docx(body, extra)).expect("read")
}

/// The document of a file, in decker's file format.
pub(super) fn written(document: &Document) -> String {
    decker_doc::format::write(document).expect("written")
}

#[test]
fn what_is_not_a_word_file_is_an_error() {
    assert!(matches!(read(b"not a zip"), Err(ConvertError::Zip(_))));
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("hello.txt", zip::write::SimpleFileOptions::default()).expect("a part");
    let bytes = zip.finish().expect("an archive").into_inner();
    assert!(matches!(read(&bytes), Err(ConvertError::NotWord(_))));
}

#[test]
fn headings_lists_and_styles() {
    let numbered = |level: u8, id: u8, text: &str| {
        format!(
            "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"{level}\"/>\
             <w:numId w:val=\"{id}\"/></w:numPr></w:pPr>{}</w:p>",
            r(text)
        )
    };
    let body = [
        p("Title", &r("Waves")),
        p("Heading1", &r("2.1 Method")),
        p("", &(r("Deep ") + &styled("<w:b/><w:i/>", "water") + &styled("<w:vertAlign w:val=\"superscript\"/>", "2"))),
        numbered(0, 1, "First."),
        numbered(1, 2, "A point."),
        numbered(0, 1, "Second."),
        p("KeyPoint", &r("Remember.")),
        p("KeyPoint", &r("And this.")),
        p("", ""),
    ]
    .concat();
    let imported = import(&body, &[]);
    assert_eq!(imported.document.meta.language, "fr");
    assert_eq!(
        written(&imported.document),
        "+++\ntitle = \"Waves\"\nlanguage = \"fr\"\n+++\n\n# Method\n\nDeep ***water***^2^\n\n1. First.\n    - A point.\n\
         2. Second.\n\n::: {custom-style=\"Key point\"}\nRemember.\n\nAnd this.\n:::\n"
    );
}

#[test]
fn a_block_inside_another_turned_sideways_is_not_turned_again() {
    let section =
        "<w:p><w:pPr><w:sectPr><w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/></w:sectPr></w:pPr></w:p>";
    let body = [p("KeyPoint", &r("Remember.")), p("KeyPoint", &r("And this.")), section.to_string()].concat();
    let imported = import(&body, &[]);
    let turned: Vec<bool> = imported.document.blocks().iter().map(|block| block.attrs.landscape).collect();
    assert_eq!(turned, [true, false]);
}

#[test]
fn the_words_of_a_sideways_section_do_not_have_a_page_each() {
    let turned = "<w:pgSz w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"/>";
    let end = format!("<w:p><w:pPr><w:sectPr>{turned}</w:sectPr></w:pPr></w:p>");
    let table = format!("<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>", p("", &r("1")));
    let upright = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>".to_string();
    let words = || [p("", &r("One.")), p("", &r("Two."))].concat();
    let of = |body: String| {
        let imported = import(&body, &[]);
        let blocks: Vec<bool> = imported.document.blocks().iter().map(|block| block.attrs.landscape).collect();
        (blocks, imported.diagnostics.iter().any(|one| one.code == "docx.sideways"))
    };
    assert_eq!(of([words(), table, end.clone(), upright.clone()].concat()), (vec![false, false, true], true));
    assert_eq!(of([p("", &r("One.")), end, words(), upright].concat()), (vec![true, false, false], false));
}

#[test]
fn tracked_changes_of_words_and_of_paragraphs() {
    let body = [
        p(
            "",
            &format!(
                "{}<w:ins w:id=\"1\" w:author=\"Ana Ruiz\" w:date=\"2026-12-01T10:00:00Z\">{}</w:ins>\
                 <w:del w:id=\"2\" w:author=\"Bo\"><w:r><w:delText xml:space=\"preserve\">warm </w:delText></w:r>\
                 </w:del>{}",
                r("Deep "),
                r("cold "),
                r("water.")
            ),
        ),
        "<w:p><w:pPr><w:rPr><w:del w:id=\"3\" w:author=\"Bo\"/></w:rPr></w:pPr><w:del w:id=\"4\" w:author=\"Bo\">\
             <w:r><w:delText>Gone.</w:delText></w:r></w:del></w:p>"
            .to_string(),
    ]
    .concat();
    let document = import(&body, &[]).document;
    assert_eq!(
        written(&document),
        "+++\nlanguage = \"fr\"\n+++\n\nDeep [cold ]{.insertion author=\"Ana Ruiz\" date=\"2026-12-01T10:00:00Z\"}\
         [warm ]{.deletion author=\"Bo\"}water.\n\n::: {.deletion author=\"Bo\"}\nGone.\n:::\n"
    );
    let revision = document.blocks()[1].attrs.revision.as_ref().map(|revision| revision.change);
    assert_eq!(revision, Some(Change::Deleted));
}

#[test]
fn changes_without_an_author_or_a_date_are_counted() {
    let change = |signed: &str| p("", &format!("<w:ins w:id=\"1\"{signed}>{}</w:ins>", r("New.")));
    let said = |body: &str| import(body, &[]).diagnostics.into_iter().map(|one| one.message).collect::<Vec<_>>();
    let (author, date) = (" w:author=\"Ana\"", " w:date=\"2026-12-01T10:00:00Z\"");
    let whole = change(&format!("{author}{date}"));
    assert_eq!(said(&whole), Vec::<String>::new());
    assert_eq!(said(&change("")), ["The tracked change in the Word file has no author and no date."]);
    assert_eq!(said(&(whole.clone() + &change(author))), ["Tracked changes without a date in the Word file: 1 of 2."]);
    // LibreOffice writes this for no date.
    let zero = change(" w:author=\"\" w:date=\"0-00-00T00:00:00Z\"");
    assert_eq!(
        said(&(whole + &change(author) + &zero)),
        ["Tracked changes without an author in the Word file: 1 of 3. Without a date: 2."]
    );
}

#[test]
fn comments_of_word_and_libreoffice() {
    let comments = "<w:comments xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
        xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\">\
        <w:comment w:id=\"7\" w:author=\"Ana\" w:date=\"2026-12-01T10:00:00Z\"><w:p w14:paraId=\"0A\">\
        <w:r><w:annotationRef/></w:r><w:r><w:t>Why?</w:t></w:r></w:p></w:comment>\
        <w:comment w:id=\"8\" w:author=\"Bo\"><w:p w14:paraId=\"0B\"><w:r><w:t>Because.</w:t></w:r></w:p></w:comment>\
        <w:comment w:id=\"9\" w:author=\"Cy\" w:date=\"0-00-00T00:00:00Z\"><w:p><w:r><w:t>Alone</w:t></w:r></w:p>\
        <w:p><w:r><w:t>in two lines.</w:t></w:r></w:p></w:comment></w:comments>";
    let extended = "<w15:commentsEx xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\">\
        <w15:commentEx w15:paraId=\"0A\" w15:done=\"1\"/><w15:commentEx w15:paraId=\"0B\" w15:paraIdParent=\"0A\"/>\
        </w15:commentsEx>";
    let body = p(
        "",
        &format!(
            "{}<w:commentRangeStart w:id=\"7\"/><w:commentRangeStart w:id=\"8\"/>{}<w:commentRangeEnd w:id=\"7\"/>\
             <w:commentRangeEnd w:id=\"8\"/><w:r><w:commentReference w:id=\"7\"/></w:r>{}\
             <w:commentRangeStart w:id=\"9\"/>{}<w:commentRangeEnd w:id=\"9\"/>",
            r("The "),
            r("deep"),
            r(" sea "),
            r("is cold.")
        ),
    );
    let document = import(&body, &[("word/comments.xml", comments), ("word/commentsExtended.xml", extended)]).document;
    let comments = &document.comments;
    assert_eq!(comments.len(), 2);
    assert_eq!((comments[0].note.text.as_str(), comments[0].resolved), ("Why?", true));
    assert_eq!(comments[0].replies.len(), 1);
    assert_eq!(comments[0].replies[0].author, "Bo");
    assert_eq!(comments[1].note.text, "Alone\nin two lines.");
    assert_eq!(comments[1].note.date, "");
    let text = written(&document);
    assert!(text.ends_with("The [deep]{.comment id=\"1\"} sea [is cold.]{.comment id=\"2\"}\n"), "{text}");
}

#[test]
fn notes_pictures_and_captions() {
    let picture = "<w:r><w:drawing><wp:inline><wp:extent cx=\"2286000\" cy=\"1143000\"/>\
        <wp:docPr id=\"1\" name=\"Picture 1\" descr=\"A tank\"/><a:graphic><a:graphicData><pic:pic><pic:nvPicPr>\
        <pic:cNvPr id=\"1\" name=\"Picture 1\"/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rId9\"/></pic:blipFill>\
        </pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>";
    let footnotes = "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
        <w:footnote w:type=\"separator\" w:id=\"0\"><w:p/></w:footnote><w:footnote w:id=\"2\"><w:p>\
        <w:r><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> A note.</w:t></w:r></w:p></w:footnote>\
        </w:footnotes>";
    let body = [
        p("", &format!("{}<w:r><w:footnoteReference w:id=\"2\"/></w:r>", r("Deep."))),
        p("", picture),
        p("Caption", &format!("{}{}{}", r("Figure "), field("SEQ Figure \\* ARABIC", "1"), r(": The tank."))),
        p("Caption", &r("Table 1: Lost.")),
        p("", &r("After.")),
    ]
    .concat();
    let imported = import(&body, &[("word/footnotes.xml", footnotes)]);
    let text = written(&imported.document);
    assert_eq!(
        text,
        "+++\nlanguage = \"fr\"\n+++\n\nDeep.^[A note.]\n\n![The tank.](media/image1.png){width=\"37%\" alt=\"A tank\"}\n\n\
         Table 1: Lost.\n\nAfter.\n"
    );
    assert_eq!(imported.files[0].name, "media/image1.png");
    assert_eq!(imported.diagnostics.iter().map(|said| said.code).collect::<Vec<_>>(), ["docx.caption"]);
}

#[test]
fn references_and_formulas() {
    let formula = "<m:oMathPara><m:oMath><m:r><m:t>E=m</m:t></m:r><m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e>\
        <m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></m:oMathPara>";
    let body = [
        p(
            "Heading1",
            &format!("<w:bookmarkStart w:id=\"1\" w:name=\"_Ref100\"/>{}<w:bookmarkEnd w:id=\"1\"/>", r("Method")),
        ),
        p(
            "",
            &format!(
                "{}{}{}{}{}{}{}{}",
                r("As in Section "),
                field("REF _Ref100 \\r \\h", "1"),
                r(", Eq. ("),
                field("REF _Ref200 \\h", "1"),
                r("), page "),
                field("PAGEREF _Ref200 \\h", "3"),
                r(" and "),
                field("REF _Ref300 \\h", "nowhere"),
            ),
        ),
        format!(
            "<w:p><w:bookmarkStart w:id=\"2\" w:name=\"_Ref200\"/>{formula}<w:bookmarkEnd w:id=\"2\"/>\
             <w:r><w:tab/><w:t>(1)</w:t></w:r></w:p>"
        ),
    ]
    .concat();
    let imported = import(&body, &[]);
    assert_eq!(
        written(&imported.document),
        "+++\nlanguage = \"fr\"\n+++\n\n# Method {#sec:1}\n\nAs in @sec:1, [@eq:1]{.short}, page [@eq:1]{.page} and nowhere\n\n\
         $$ E = m c^2 $$ {#eq:1}\n"
    );
    assert_eq!(imported.diagnostics[0].code, "docx.reference");
}

#[test]
fn page_breaks_in_and_around_paragraphs() {
    let page = "<w:r><w:br w:type=\"page\"/></w:r>";
    let body = [
        p("", &format!("{}{page}", r("Ends a page."))),
        p("", &format!("{page}{}", r("Starts one."))),
        "<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>Set to start one.</w:t></w:r></w:p>".to_string(),
        p("", page),
        p("", &r("Last.")),
    ]
    .concat();
    let document = import(&body, &[]).document;
    let shown: Vec<String> = document
        .blocks()
        .iter()
        .map(|block| match &block.kind {
            BlockKind::Answer(_) => String::from("_"),
            BlockKind::PageBreak => String::from("|"),
            BlockKind::Paragraph(paragraph) => paragraph.text.to_plain(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(shown, ["Ends a page.", "|", "|", "Starts one.", "|", "Set to start one.", "|", "Last."]);
}

#[test]
fn links_become_links() {
    let body = p(
        "",
        &[
            r("Read "),
            format!("<w:hyperlink r:id=\"rId30\" w:history=\"1\">{}</w:hyperlink>", r("the guide")),
            r(", "),
            field("HYPERLINK \"https://z.org/b c\" \\o \"tip\"", "a field"),
            r(" and "),
            field("HYPERLINK \\l \"_Toc1\"", "a place"),
            r("."),
        ]
        .concat(),
    );
    let document = import(&body, &[]).document;
    let BlockKind::Paragraph(paragraph) = &document.blocks()[0].kind else { panic!("a paragraph") };
    let links: Vec<Option<String>> = paragraph
        .text
        .inlines()
        .iter()
        .map(|inline| match &inline.kind {
            InlineKind::Run(run) => run.style.link.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(paragraph.text.to_plain(), "Read the guide, a field and a place.");
    assert_eq!(
        links,
        [None, Some("https://x.org/guide".to_string()), None, Some("https://z.org/b c".to_string()), None]
    );
}
