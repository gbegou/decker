//! The Word import, on decker's own Word export and on documents as Word
//! writes them.

use std::io::Write;

use deck_core::paper::markdown::to_markdown;

use super::*;
use crate::paper_docx::export_docx;
use crate::paper_latex::tests::{everything, folders};

/// decker's Word export of the document with everything, read back.
fn round_trip(name: &str) -> (DocxImport, String) {
    let (dir, out) = folders(&format!("docx-in-{name}"));
    let file = out.with_extension("docx");
    export_docx(&everything("article"), &dir, &file).unwrap();
    let import = read_docx(&file).unwrap();
    let markdown = to_markdown(&import.paper);
    std::fs::remove_dir_all(out.parent().unwrap()).unwrap();
    (import, markdown)
}

fn in_order(text: &str, parts: &[&str]) {
    let mut at = 0;
    for part in parts {
        match text[at..].find(part) {
            Some(i) => at += i + part.len(),
            None => panic!("{part:?} is missing, or out of order, in\n{text}"),
        }
    }
}

#[test]
fn decker_s_word_export_comes_back() {
    let (import, markdown) = round_trip("own");
    let meta = &import.paper.meta;
    assert_eq!(meta.title, "Costs & benefits of 100% wave_tanks");
    let names: Vec<&str> = meta.authors.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Jean-Pierre O'Neil", "Ada Lovelace", "Joseph Fourier"]);
    assert_eq!(meta.authors[0].affiliations, [0, 1]);
    assert!(meta.authors[0].corresponding);
    assert_eq!(meta.authors[0].email, "jp_oneil@example.org");
    assert_eq!(meta.affiliations[1], "Institute #2");
    assert_eq!(meta.date, "June 2026");
    assert_eq!(meta.keywords, ["waves", "R&D"]);
    assert!(meta.abstract_text.contains("@smith2020"), "{}", meta.abstract_text);
    in_order(
        &markdown,
        &[
            "# Introduction {#sec:intro}",
            // The citations keep their keys, which their fields hold.
            "See @sec:intro, @eq:energy, @fig:tank and @tab:data; cited in @smith2020 @doe:book-1.",
            "## Lists & more",
            "- first",
            "  1. sub one",
            "E = m c^2",
            "{#eq:energy}",
            "![The tank, 50% full.](assets/image1.png){#fig:tank fig-alt=\"A tank of water, 50% full & calm\" width=80%}",
            "::: {.subfigures #fig:panels}\n![Calm.](assets/image",
            // The SVG panel is written to Word when Typst draws it.
            "){#fig:calm}\n",
            "Two panels.\n:::\n",
            "Panel @fig:calm of @fig:panels.",
            "{#tab:data}",
            "# Acknowledgements",
            "Thanks.",
        ],
    );
    assert!(import.files.iter().any(|(f, _)| f.ends_with(".png")), "the picture is kept");
    let bib = import.files.iter().find(|(f, _)| f == "typst/references.bib").expect("a bibliography");
    let bib = String::from_utf8(bib.1.clone()).unwrap();
    let keys = deck_core::cite::bib_keys(&bib);
    assert!(keys.contains(&"smith2020".to_string()) && keys.contains(&"doe:book-1".to_string()), "{bib}");
    // The works are read from the fields, not from the printed list.
    assert!(!bib.contains("@misc"), "{bib}");
}

/// A Word package from the body of its document, with styles and
/// numbering as Word writes them.
fn docx(name: &str, body: &str, extra: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("decker-docx-in-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("in.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{NS_W}" xmlns:m="{NS_M}" xmlns:r="{NS_R}" xmlns:wp="{NS_WP}" xmlns:a="{NS_A}"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1134" w:bottom="1440" w:left="1134"/><w:cols w:num="2" w:space="567"/></w:sectPr></w:body></w:document>"#
    );
    let styles = format!(
        r#"<w:styles xmlns:w="{NS_W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Cambria"/><w:sz w:val="22"/><w:lang w:val="fr-FR"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr><w:outlineLvl w:val="0"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Heading1"/><w:pPr><w:numPr><w:numId w:val="1"/><w:ilvl w:val="1"/></w:numPr><w:outlineLvl w:val="1"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/></w:style>
<w:style w:type="paragraph" w:styleId="Caption"><w:name w:val="caption"/></w:style>
<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/></w:style></w:styles>"#
    );
    let numbering = format!(
        r#"<w:numbering xmlns:w="{NS_W}"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#;
    let mut parts = vec![
        ("word/document.xml", document),
        ("word/styles.xml", styles),
        ("word/numbering.xml", numbering),
        ("word/_rels/document.xml.rels", rels.to_string()),
    ];
    for (name, text) in extra {
        // An extra part replaces the default one of that name.
        parts.retain(|(n, _)| n != name);
        parts.push((name, text.to_string()));
    }
    for (name, text) in parts {
        zip.start_file(name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.start_file("word/media/image1.png", options).unwrap();
    zip.write_all(b"\x89PNG\r\n\x1a\n").unwrap();
    zip.finish().unwrap();
    path
}

fn p(style: &str, inner: &str) -> String {
    let style = if style.is_empty() { String::new() } else { format!(r#"<w:pPr><w:pStyle w:val="{style}"/></w:pPr>"#) };
    format!("<w:p>{style}{inner}</w:p>")
}

fn r(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

#[test]
fn a_document_as_word_writes_it() {
    let picture = r#"<w:r><w:drawing><wp:inline><wp:extent cx="2286000" cy="1143000"/><wp:docPr id="1" name="Picture 1"/><a:graphic><a:graphicData><a:blip r:embed="rId9"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#;
    let field = |instruction: &str, shown: &str| {
        format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {instruction} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r(shown)
        )
    };
    let zotero = r#"ADDIN ZOTERO_ITEM CSL_CITATION {&quot;citationItems&quot;:[{&quot;id&quot;:3,&quot;itemData&quot;:{&quot;id&quot;:3,&quot;type&quot;:&quot;book&quot;,&quot;title&quot;:&quot;Th&#233;orie&quot;,&quot;author&quot;:[{&quot;family&quot;:&quot;Fourier&quot;,&quot;given&quot;:&quot;Joseph&quot;}],&quot;issued&quot;:{&quot;date-parts&quot;:[[1822]]}}}]}"#;
    let formula = r#"<m:oMathPara><m:oMath><m:r><m:t>E=m</m:t></m:r><m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></m:oMathPara>"#;
    let body = [
        p("Title", &r("Waves in a tank")),
        p("", &r("Abstract. We measure waves.")),
        p("", &r("Keywords: waves; tanks")),
        p("Heading1", &format!(r#"<w:bookmarkStart w:id="1" w:name="_Ref100"/>{}<w:bookmarkEnd w:id="1"/>"#, r("Method"))),
        p(
            "",
            &format!(
                "{}{}{}{}{}{}<w:r><w:footnoteReference w:id=\"2\"/></w:r>{}",
                r("As in Section "),
                field("REF _Ref100 \\h", "1"),
                r(" and Figure "),
                field("REF _Ref200 \\h", "1"),
                r(", see "),
                field(zotero, "(Fourier, 1822)"),
                r(" at 5$ a litre."),
            ),
        ),
        format!(r#"<w:p>{formula}<w:r><w:tab/><w:t>(1)</w:t></w:r></w:p>"#),
        p("", picture),
        p("Caption", &format!(r#"<w:bookmarkStart w:id="2" w:name="_Ref200"/>{}<w:bookmarkEnd w:id="2"/>"#, r("Figure 1: The tank."))),
        format!(r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr>{}</w:p>"#, r("a point")),
        p("Heading2", &r("Results")),
        r#"<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>x</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>y</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#.to_string(),
        p("Heading1", &r("References")),
        p("", &r("[1] A. Smith, Waves, 2020.")),
    ]
    .concat();
    let footnotes = format!(
        r#"<w:footnotes xmlns:w="{NS_W}"><w:footnote w:type="separator" w:id="0"><w:p/></w:footnote><w:footnote w:id="2"><w:p><w:r><w:footnoteRef/></w:r>{}</w:p></w:footnote></w:footnotes>"#,
        r(" A note.")
    );
    let path = docx("word", &body, &[("word/footnotes.xml", &footnotes)]);
    let import = read_docx(&path).unwrap();
    let markdown = to_markdown(&import.paper);
    let paper = &import.paper;
    assert_eq!(paper.meta.title, "Waves in a tank");
    assert_eq!(paper.meta.abstract_text, "We measure waves.");
    assert_eq!(paper.meta.keywords, ["waves", "tanks"]);
    assert_eq!(paper.meta.language, "fr");
    assert_eq!(paper.layout.font.as_deref(), Some("Cambria"));
    assert_eq!(paper.layout.size, 11.0);
    assert_eq!(paper.layout.columns, 2);
    assert!((paper.layout.width - 595.3).abs() < 0.1);
    assert!(paper.layout.heading_numbers);
    in_order(
        &markdown,
        &[
            "# Method {#sec:1}",
            // "Section" and "Figure" are written by Typst.
            "As in @sec:1 and @fig:1, see @fourier1822^[A note.] at 5$dollar$ a litre.",
            "$$ E = m c^2 $$",
            "The tank.",
            "{#fig:1",
            "- a point",
            "## Results",
            "| x | y |",
        ],
    );
    assert!(!markdown.contains("References"), "{markdown}");
    let bib =
        String::from_utf8(import.files.iter().find(|(f, _)| f == "typst/references.bib").unwrap().1.clone()).unwrap();
    assert!(bib.contains("@book{fourier1822"), "{bib}");
    assert!(import.files.iter().any(|(f, _)| f == "assets/image1.png"));
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn typed_references_are_cited_by_their_numbers() {
    let body = [
        p("", &r("Waves [1, 2] and tanks [2–3].")),
        p("Heading1", &r("References")),
        p("", &r("[1] A. Smith, Waves, 2020.")),
        p("", &r("[2] B. Jones, Tanks, 2021.")),
        p("", &r("[3] C. Doe, More, 2022.")),
    ]
    .concat();
    let path = docx("typed", &body, &[]);
    let import = read_docx(&path).unwrap();
    let markdown = to_markdown(&import.paper);
    assert!(markdown.contains("Waves @ref1 @ref2 and tanks @ref2 @ref3."), "{markdown}");
    let bib =
        String::from_utf8(import.files.iter().find(|(f, _)| f == "typst/references.bib").unwrap().1.clone()).unwrap();
    assert!(bib.contains("@misc{ref2,\n  note = {B. Jones, Tanks, 2021.},"), "{bib}");
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn an_author_year_list_is_cited_by_names_and_years() {
    let body = [
        p("", &r("Waves (Smith, 2020; Jones et al., 2021a) and tanks (Jones et al. 2021b), as Doe (2019) says.")),
        p("", &[r("Internal waves "), r("(Smith, 2020)"), r(" "), r("carry")].concat()),
        p("Heading1", &r("References")),
        p("", &r("Doe, C. (2019). More.")),
        p("", &r("Jones, B., Li, X. (2021a). Tanks.")),
        p("", &r("Jones, B., Wu, Y. (2021b). Basins.")),
        p("", &r("Smith, A. (2020). Waves.")),
    ]
    .concat();
    let path = docx("author-year", &body, &[]);
    let import = read_docx(&path).unwrap();
    let markdown = to_markdown(&import.paper);
    assert!(markdown.contains("Waves @smith2020 @jones2021 and tanks @jones2021a, as Doe (2019) says."), "{markdown}");
    assert!(markdown.contains("Internal waves @smith2020 carry"), "{markdown}");
    assert_eq!(import.paper.bibliography.as_ref().unwrap().style, "apa");
    assert!(import.warnings.iter().any(|w| w.starts_with("1 of the 4 references")), "{:?}", import.warnings);
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn word_s_own_equation_numbers() {
    // Word 365 numbers an equation with `#(1)` at its end.
    let body = r#"<w:p><m:oMathPara><m:oMath><m:r><m:t>E=mc#(1)</m:t></m:r></m:oMath></m:oMathPara></w:p>"#;
    let path = docx("hash", body, &[]);
    let import = read_docx(&path).unwrap();
    let markdown = to_markdown(&import.paper);
    assert!(markdown.contains("$$ E = m c $$\n"), "{markdown}");
    assert!(!markdown.contains("{-}"), "{markdown}");
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn bold_numbered_paragraphs_are_headings() {
    let bold =
        |text: &str| format!(r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#);
    let body = [
        bold("Abstract"),
        p("", &r("We do it.")),
        bold("1. Introduction"),
        p("", &r("Text [1].")),
        bold("1.1 Scope"),
        bold("2021 was hot."),
        bold("References"),
        p("", &r("[1] A. Smith, Waves, 2020.")),
    ]
    .concat();
    let path = docx("bold", &body, &[]);
    let import = read_docx(&path).unwrap();
    let markdown = to_markdown(&import.paper);
    assert_eq!(import.paper.meta.abstract_text, "We do it.");
    in_order(&markdown, &["# Introduction", "Text @ref1.", "## Scope", "**2021 was hot.**"]);
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn endnote_and_word_s_own_citations() {
    let field = |instruction: &str, shown: &str| {
        format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">{instruction}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r(shown)
        )
    };
    let endnote = "ADDIN EN.CITE &lt;EndNote&gt;&lt;Cite&gt;&lt;RecNum&gt;7&lt;/RecNum&gt;&lt;record&gt;&lt;rec-number&gt;7&lt;/rec-number&gt;&lt;ref-type name=\"Book\"&gt;6&lt;/ref-type&gt;&lt;contributors&gt;&lt;authors&gt;&lt;author&gt;Lovelace, Ada&lt;/author&gt;&lt;/authors&gt;&lt;/contributors&gt;&lt;titles&gt;&lt;title&gt;Notes&lt;/title&gt;&lt;/titles&gt;&lt;dates&gt;&lt;year&gt;1843&lt;/year&gt;&lt;/dates&gt;&lt;/record&gt;&lt;/Cite&gt;&lt;/EndNote&gt;";
    let body = [
        p(
            "",
            &format!(
                "{}{}{}{}",
                r("Notes "),
                field(endnote, "[1]"),
                r(" and theory "),
                field(r" CITATION Fou22 \l 1033 ", "(Fourier, 1822)")
            ),
        ),
        // A citation whose data EndNote stores apart, in base64.
        p(
            "",
            &format!(
                r#"{}<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> ADDIN EN.CITE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="begin"><w:fldData xml:space="preserve">{}</w:fldData></w:fldChar></w:r><w:r><w:instrText xml:space="preserve"> ADDIN EN.CITE.DATA </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
                r("Radium "),
                {
                    use base64::Engine;
                    let data = r#"<EndNote><Cite><RecNum>9</RecNum><record><rec-number>9</rec-number><ref-type name="Journal Article">17</ref-type><contributors><authors><author>Curie, Marie</author></authors></contributors><titles><title>Radioactive substances</title></titles><dates><year>1903</year></dates></record></Cite></EndNote>"#;
                    let text = base64::engine::general_purpose::STANDARD.encode(data);
                    // EndNote breaks the text in lines.
                    format!("{}\n{}", &text[..40], &text[40..])
                },
                r("[2]")
            ),
        ),
        format!("<w:p>{}</w:p>", field("ADDIN EN.REFLIST", "1. Lovelace, A. Notes. 1843.")),
    ]
    .concat();
    let sources = r#"<b:Sources xmlns:b="http://schemas.openxmlformats.org/officeDocument/2006/bibliography"><b:Source><b:Tag>Fou22</b:Tag><b:SourceType>Book</b:SourceType><b:Author><b:Author><b:NameList><b:Person><b:Last>Fourier</b:Last><b:First>Joseph</b:First></b:Person></b:NameList></b:Author></b:Author><b:Title>Théorie</b:Title><b:Year>1822</b:Year></b:Source></b:Sources>"#;
    let path = docx("managers", &body, &[("customXml/item1.xml", sources)]);
    let import = read_docx(&path).unwrap();
    let markdown = to_markdown(&import.paper);
    assert!(markdown.contains("Notes @lovelace1843 and theory @fourier1822"), "{markdown}");
    assert!(markdown.contains("Radium @curie1903"), "{markdown}");
    assert!(!markdown.contains("1843."), "the list EndNote printed is left out: {markdown}");
    let bib =
        String::from_utf8(import.files.iter().find(|(f, _)| f == "typst/references.bib").unwrap().1.clone()).unwrap();
    assert!(bib.contains("@book{lovelace1843") && bib.contains("@book{fourier1822"), "{bib}");
    assert!(bib.contains("@article{curie1903"), "{bib}");
    assert!(!import.warnings.iter().any(|w| w.contains("EndNote")), "{:?}", import.warnings);
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn charts_and_smartart_are_typst_figures() {
    let chart = |id: &str| {
        format!(
            r#"<w:r><w:drawing><wp:inline><wp:extent cx="4572000" cy="2743200"/><wp:docPr id="1" name="Chart 1"/><a:graphic><a:graphicData><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{id}"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        )
    };
    let diagram = r#"<w:r><w:drawing><wp:inline><wp:extent cx="4572000" cy="2743200"/><wp:docPr id="3" name="Diagram 3"/><a:graphic><a:graphicData><dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" r:dm="rId22" r:lo="rId23"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#;
    let body =
        [p("", &chart("rId20")), p("Caption", &r("Figure 1: Sales.")), p("", &chart("rId21")), p("", diagram)].concat();
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId20" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/><Relationship Id="rId21" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart2.xml"/><Relationship Id="rId22" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData" Target="diagrams/data1.xml"/></Relationships>"#;
    let data = r#"<dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:ptLst><dgm:pt modelId="0" type="doc"><dgm:prSet loTypeId="urn:microsoft.com/office/officeart/2005/8/layout/cycle2"/></dgm:pt><dgm:pt modelId="1"><dgm:t><a:p><a:r><a:t>Measure</a:t></a:r></a:p></dgm:t></dgm:pt><dgm:pt modelId="2"><dgm:t><a:p><a:r><a:t>Model</a:t></a:r></a:p></dgm:t></dgm:pt></dgm:ptLst><dgm:cxnLst><dgm:cxn modelId="3" srcId="0" destId="2" srcOrd="1"/><dgm:cxn modelId="4" srcId="0" destId="1" srcOrd="0"/></dgm:cxnLst></dgm:dataModel>"#;
    let columns = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>Q1</c:v></c:pt><c:pt idx="1"><c:v>Q2</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>5</c:v></c:pt></c:numLit></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#;
    let surface = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:surfaceChart/></c:plotArea></c:chart></c:chartSpace>"#;
    let path = docx(
        "charts",
        &body,
        &[
            ("word/_rels/document.xml.rels", rels),
            ("word/charts/chart1.xml", columns),
            ("word/charts/chart2.xml", surface),
            ("word/diagrams/data1.xml", data),
        ],
    );
    let import = read_docx(&path).unwrap();
    let figures: Vec<_> = import
        .paper
        .blocks
        .iter()
        .filter_map(|b| match &b.kind {
            BlockKind::Figure { src, caption, .. } => {
                Some((src.clone(), caption.iter().map(|r| r.text.as_str()).collect::<String>()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        figures,
        vec![
            ("figures/chart1.typ".to_string(), "Sales.".to_string()),
            ("figures/smartart1.typ".to_string(), String::new())
        ]
    );
    let (_, source) = import.files.iter().find(|(name, _)| name == "figures/smartart1.typ").unwrap();
    assert!(String::from_utf8_lossy(source).contains("smartart.cycle.basic(([Measure], [Model],)"));
    let (_, source) = import.files.iter().find(|(name, _)| name == "figures/chart1.typ").unwrap();
    assert!(String::from_utf8_lossy(source).contains("(\"Q2\", 5)"));
    assert!(import.warnings.iter().any(|w| w.contains("charts decker cannot draw")), "{:?}", import.warnings);
}

#[test]
fn helpers() {
    assert_eq!(own_label("_Ref3_eq_dispersion").as_deref(), Some("eq:dispersion"));
    assert_eq!(own_label("_Ref123456"), None);
    assert_eq!(strip_number("2.1 Method").as_deref(), Some("Method"));
    assert_eq!(strip_number("2021 was"), None);
    assert!(is_number("(A.1)"));
    assert_eq!(symbol('a'), 'α');
    assert_eq!(author_year("Ångström, A. (1850). Light."), Some(("Ångström".into(), "1850".into())));
    assert_eq!(ascii_key("Ångström"), "angstrom");
    assert_eq!(author_year("[3] no"), None);
    let names = [("Smith".to_string(), "2020".to_string(), "smith2020".to_string())];
    assert_eq!(author_year_citations("waves (Smith 2020) carry", &names), "waves @smith2020 carry");
}

#[test]
fn links_become_links() {
    let link = |id: &str, text: &str| format!(r#"<w:hyperlink r:id="{id}" w:history="1">{}</w:hyperlink>"#, r(text));
    let field = |instruction: &str, shown: &str| {
        format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {instruction} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            r(shown)
        )
    };
    let body = p(
        "",
        &[
            r("Read "),
            link("rId30", "the guide"),
            r(", "),
            link("rId31", "https://y.org/a"),
            r(", "),
            field(r#"HYPERLINK "https://z.org/b c" \o "tip""#, "a [field]"),
            r(" and "),
            field(r#"HYPERLINK \l "_Toc1""#, "a place"),
            r("."),
        ]
        .concat(),
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId30" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://x.org/guide" TargetMode="External"/><Relationship Id="rId31" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://y.org/a" TargetMode="External"/></Relationships>"#;
    let path = docx("links", &body, &[("word/_rels/document.xml.rels", rels)]);
    let import = read_docx(&path).unwrap();
    let text = import.paper.blocks[0].text();
    assert_eq!(
        text,
        "Read [the guide](https://x.org/guide), https://y.org/a, [a (field)](https://z.org/b%20c) and a place."
    );
}

#[test]
fn page_breaks_in_and_around_paragraphs() {
    let br = r#"<w:r><w:br w:type="page"/></w:r>"#;
    let body = [
        p("", &format!("{}{br}", r("Ends a page."))),
        p("", &format!("{br}{}", r("Starts one."))),
        r#"<w:p><w:pPr><w:pageBreakBefore/></w:pPr><w:r><w:t>Set to start one.</w:t></w:r></w:p>"#.to_string(),
        p("", br),
        p("", &r("Last.")),
    ]
    .concat();
    let read = crate::paper_from_docx::read_docx(&docx("page-breaks", &body, &[])).unwrap();
    let shown: Vec<String> = read
        .paper
        .blocks
        .iter()
        .map(|b| match &b.kind {
            BlockKind::Raw { typst, .. } if deck_core::paper::is_page_break(typst) => "|".to_string(),
            _ => b.text(),
        })
        .collect();
    assert_eq!(shown, ["Ends a page.", "|", "|", "Starts one.", "|", "Set to start one.", "|", "Last."]);
}

#[test]
fn theorems_typed_in_word() {
    let styled =
        |style: &str, text: &str| format!(r#"<w:r><w:rPr>{style}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let body = [
        p("", &(styled("<w:b/>", "Lemme 3 (Fourier). ") + &styled("<w:i/>", "Toute onde passe."))),
        p("", &(styled("<w:i/>", "Démonstration. ") + &r("Évident. ∎"))),
        p("", &(styled("<w:b/>", "Definition 4. ") + &r("A wave travels."))),
        p("", &r("Example 1 shows it.")),
        p("", &(styled("<w:b/>", "Theorem") + &r(" holds."))),
    ]
    .concat();
    let path = docx("theorems", &body, &[]);
    let paper = read_docx(&path).unwrap().paper;
    let theorem = |kind: &str, name: &str, text: &str| BlockKind::Theorem {
        kind: kind.into(),
        name: name.into(),
        runs: vec![Run::plain(text)],
        label: String::new(),
    };
    let kinds: Vec<BlockKind> = paper.blocks.iter().map(|b| b.kind.clone()).collect();
    assert_eq!(
        kinds[..3],
        [
            theorem("lemma", "Fourier", "Toute onde passe."),
            theorem("proof", "", "Évident."),
            theorem("definition", "", "A wave travels."),
        ]
    );
    assert!(matches!(kinds[3], BlockKind::Paragraph(_)) && matches!(kinds[4], BlockKind::Paragraph(_)), "{kinds:?}");
    std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn tracked_changes_are_kept() {
    let body = p(
        "",
        &format!(
            r#"{}<w:ins w:id="1" w:author="Ana Ruiz" w:date="2026-12-01T10:00:00Z">{}</w:ins><w:del w:id="2" w:author="Bo"><w:r><w:delText xml:space="preserve">warm </w:delText></w:r></w:del>{}"#,
            r("Deep "),
            r("cold "),
            r("water.")
        ),
    );
    let read = read_docx(&docx("changes", &body, &[])).unwrap();
    let md = to_markdown(&read.paper);
    assert!(
        md.contains(
            "Deep [cold ]{insertion author=\"Ana Ruiz\" date=2026-12-01T10:00:00Z}[warm ]{deletion author=Bo}water."
        ),
        "{md}"
    );
}
