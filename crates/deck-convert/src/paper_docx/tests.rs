//! The Word export on the document with every kind of block: the
//! package holds together and each thing is written as Word expects it.

use std::collections::HashMap;
use std::io::Read;

use deck_core::paper::Paper;

use super::*;
use crate::paper_latex::tests::{everything, folders};

/// The parts of a written package, by name.
fn parts(file: &Path) -> HashMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
    let mut out = HashMap::new();
    for i in 0..archive.len() {
        let mut part = archive.by_index(i).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        out.insert(part.name().to_string(), bytes);
    }
    out
}

fn text(parts: &HashMap<String, Vec<u8>>, name: &str) -> String {
    String::from_utf8(parts.get(name).unwrap_or_else(|| panic!("no part {name}")).clone()).unwrap()
}

/// Exports a document and checks the package: every XML part parses,
/// every relationship has its part and every part its content type.
fn exported(paper: &Paper, name: &str) -> (HashMap<String, Vec<u8>>, DocxExport) {
    let (dir, out) = folders(&format!("docx-{name}"));
    let file = out.with_extension("docx");
    let report = export_docx(paper, &dir, &file).unwrap();
    let parts = parts(&file);
    for (name, bytes) in &parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = std::str::from_utf8(bytes).unwrap();
            roxmltree::Document::parse(text).unwrap_or_else(|e| panic!("{name}: {e}\n{text}"));
        }
    }
    let types = text(&parts, "[Content_Types].xml");
    let rels = text(&parts, "word/_rels/document.xml.rels");
    let rels = roxmltree::Document::parse(&rels).unwrap();
    let document = text(&parts, "word/document.xml");
    for rel in rels.descendants().filter(|n| n.has_tag_name("Relationship")) {
        let target = format!("word/{}", rel.attribute("Target").unwrap());
        assert!(parts.contains_key(&target), "{target} is missing");
        let extension = target.rsplit('.').next().unwrap();
        let part = format!("/{target}");
        assert!(
            types.contains(&format!("PartName=\"{part}\"")) || types.contains(&format!("Extension=\"{extension}\"")),
            "{target} has no content type"
        );
    }
    // Every picture, header and footer the text names has its relationship.
    let ids: Vec<&str> =
        rels.descendants().filter(|n| n.has_tag_name("Relationship")).filter_map(|n| n.attribute("Id")).collect();
    for (at, _) in document.match_indices("r:embed=\"").chain(document.match_indices("r:id=\"")) {
        let rest = &document[at..];
        let id = rest.split('"').nth(1).unwrap();
        assert!(ids.contains(&id), "no relationship {id}");
    }
    // Bookmarks have distinct names and ids, and every reference its bookmark.
    let tree = roxmltree::Document::parse(&document).unwrap();
    let mut names = Vec::new();
    for b in tree.descendants().filter(|n| n.has_tag_name("bookmarkStart")) {
        let name = b.attributes().find(|a| a.name() == "name").unwrap().value().to_string();
        assert!(!names.contains(&name), "bookmark {name} twice");
        assert!(name.len() <= 40, "bookmark {name} is too long for Word");
        names.push(name);
    }
    for field in tree.descendants().filter(|n| n.has_tag_name("instrText")) {
        let code = field.text().unwrap_or_default().trim().to_string();
        if let Some(rest) = code.strip_prefix("REF ") {
            let name = rest.split_whitespace().next().unwrap();
            assert!(names.iter().any(|n| n == name), "REF to {name}, which is no bookmark");
        }
    }
    let begins = document.matches("w:fldCharType=\"begin\"").count();
    assert_eq!(begins, document.matches("w:fldCharType=\"end\"").count());
    // Index entries (`XE`) show nothing, as Word writes them.
    let shown = begins - document.matches("> XE ").count();
    assert_eq!(shown, document.matches("w:fldCharType=\"separate\"").count());
    (parts, report)
}

#[test]
fn the_sample_is_a_whole_package() {
    let (parts, report) = exported(&Paper::sample(3), "sample");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    for part in ["[Content_Types].xml", "_rels/.rels", "word/document.xml", "word/styles.xml", "word/numbering.xml"] {
        assert!(parts.contains_key(part), "{part}");
    }
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("<w:pStyle w:val=\"Title\"/>"));
    assert!(document.contains("<w:pStyle w:val=\"Heading1\"/>"));
    assert!(document.contains("<m:oMath>"));
}

#[test]
fn everything_is_written_as_word_expects() {
    let (parts, report) = exported(&everything(""), "everything");
    let document = text(&parts, "word/document.xml");
    // Awkward text is escaped, never markup.
    assert!(document.contains("100% of A&amp;B, a_b, #1, $5, {braces}, ~tilde, ^hat, back\\slash, &lt;x&gt;."));
    // Styled runs.
    assert!(document.contains("<w:b/>") && document.contains("<w:i/>"));
    assert!(document.contains("<w:color w:val=\"CC0000\"/>"));
    assert!(document.contains("<w:sz w:val=\"16\"/>"));
    assert!(document.contains("Comic Sans MS"));
    assert!(document.contains("<w:br/>"));
    // References are fields on bookmarks, with the text Word would compute.
    assert!(document.contains("SEQ Figure") && document.contains("SEQ Table"));
    assert!(document.contains(" REF _Ref"));
    // A numbered equation, and one of two lines.
    assert!(document.contains("SEQ Equation") && document.contains("<m:eqArr>"));
    // Lists carry their numbering; headings their styles.
    assert!(document.contains("<w:numPr><w:ilvl w:val=\"1\"/>"));
    assert!(document.contains("<w:pStyle w:val=\"Heading2\"/>"));
    assert!(document.contains("Lists &amp; more"));
    // The table: a header row and a short last row.
    assert!(document.contains("<w:tblHeader/>") && document.contains("A&amp;B"));
    // Works cited, in the order they are cited.
    assert!(document.contains("Smith") && document.contains("Tanks"));
    // Each citation is also a field as Zotero and Mendeley write it, with its works.
    let at = document.find("ADDIN ZOTERO_ITEM CSL_CITATION ").expect("a citation field");
    let rest = &document[at..];
    let instruction = &rest[..rest.find("</w:instrText>").unwrap()];
    let instruction =
        instruction.replace("&quot;", "\"").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">");
    let items = crate::paper_from_docx::cite::csl_citation(&instruction).expect("works in the field");
    assert!(items.iter().any(|i| i["citation-key"] == "smith2020" && i["type"] == "article-journal"), "{items:?}");
    // Pictures: the PNG as it is; drawings as pictures when Typst is there.
    assert!(parts.contains_key("word/media/image1.png"));
    assert!(document.contains("r:embed=\"rIdImage1\""));
    #[cfg(feature = "typst")]
    // Those of the figure of two panels included.
    assert_eq!(parts.keys().filter(|k| k.starts_with("word/media/")).count(), 6, "{:?}", parts.keys());
    // What cannot go to Word is said.
    let warnings = report.warnings.join("\n");
    assert!(warnings.contains("missing.png"), "{warnings}");
    assert_eq!(warnings.contains("fig.json"), !cfg!(feature = "typst"), "{warnings}");
    assert!(warnings.contains("anim.gif"), "{warnings}");
    // The running parts and the numbering.
    assert!(text(&parts, "word/numbering.xml").contains("w:abstractNum"));
    assert!(text(&parts, "word/styles.xml").contains("w:styleId=\"Heading1\""));
    let core = text(&parts, "docProps/core.xml");
    assert!(core.contains("Costs &amp; benefits of 100% wave_tanks"));
}

#[test]
fn the_lists_of_notations_are_tables() {
    use deck_core::paper::{ACRONYMS_LATEX, ACRONYMS_TYPST, NOMENCLATURE_LATEX, NOMENCLATURE_TYPST};
    let mut paper = Paper::sample(1);
    paper.push(BlockKind::Raw { typst: NOMENCLATURE_TYPST.into(), latex: NOMENCLATURE_LATEX.into() });
    paper.push(BlockKind::Raw {
        typst: "#notation-acronyms(title: [Abbreviations])".into(),
        latex: ACRONYMS_LATEX.into(),
    });
    paper.push(BlockKind::Raw { typst: ACRONYMS_TYPST.replace("()", "(title: none)"), latex: String::new() });
    let (parts, report) = exported(&paper, "lists");
    let document = text(&parts, "word/document.xml");
    assert!(!report.warnings.iter().any(|w| w.contains("Typst markup") || w.contains("list")), "{:?}", report.warnings);
    let at = document.find(">Nomenclature<").expect("the title of the list");
    let rest = &document[at..];
    // The symbol is a Word equation, beside its description.
    assert!(rest.contains("<m:oMath>") && rest.contains("<w:tbl>"), "{rest}");
    let abbreviations = rest.find(">Abbreviations<").expect("its own title");
    let acronyms = &rest[abbreviations..];
    assert!(acronyms.contains(">CFD<") && acronyms.contains("computational fluid dynamics"), "{acronyms}");
    assert!(acronyms.contains(">BL<") && acronyms.contains("boundary layer"), "{acronyms}");
    // Without a title, no heading: two lists of acronyms, one title.
    assert_eq!(document.matches(">Abbreviations<").count(), 1);
    assert_eq!(document.matches(">computational fluid dynamics").count(), 2, "{document}");
}

#[test]
fn appendices_are_lettered() {
    let mut paper = crate::paper_latex::tests::with_appendices("");
    let (parts, _) = exported(&paper, "appendices");
    let document = text(&parts, "word/document.xml");
    let numbering = text(&parts, "word/numbering.xml");
    assert!(numbering.contains("upperLetter") && numbering.contains("<w:num w:numId=\"1000\">"), "{numbering}");
    // The two sections and the subsection of the appendices, not the section before.
    assert_eq!(document.matches("<w:numId w:val=\"1000\"/>").count(), 3, "{document}");
    assert!(document.contains("<w:ilvl w:val=\"1\"/><w:numId w:val=\"1000\"/>"), "{document}");
    let plain: String = {
        let mut out = String::new();
        let mut inside = false;
        for c in document.chars() {
            match c {
                '<' => inside = true,
                '>' => inside = false,
                c if !inside => out.push(c),
                _ => {}
            }
        }
        out
    };
    assert!(plain.contains("Appendix\u{a0}") && plain.contains("B and Equation"), "{plain}");
    paper.layout.equations_by_section = true;
    let (parts, _) = exported(&paper, "appendices-by-section");
    assert!(text(&parts, "word/document.xml").contains("A.1"));
}

#[test]
fn two_columns_keep_the_title_across_them() {
    let mut paper = everything("");
    paper.layout.columns = 2;
    let (parts, _) = exported(&paper, "columns");
    let document = text(&parts, "word/document.xml");
    assert_eq!(document.matches("<w:sectPr>").count(), 2);
    assert!(document.contains("<w:cols w:num=\"2\""));
    assert!(document.contains("<w:type w:val=\"continuous\"/>"));
}

#[test]
fn line_numbers_are_word_line_numbers_and_come_back() {
    let mut paper = everything("");
    let (parts, _) = exported(&paper, "no-line-numbers");
    assert!(!text(&parts, "word/document.xml").contains("lnNumType"));
    paper.layout.line_numbers = true;
    let (parts, _) = exported(&paper, "line-numbers");
    assert!(text(&parts, "word/document.xml").contains("<w:lnNumType w:countBy=\"1\""));
    let (dir, _) = folders("docx-line-numbers-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    assert!(crate::paper_from_docx::read_docx(&file).unwrap().paper.layout.line_numbers);
}

#[test]
fn page_breaks_are_word_page_breaks_and_come_back() {
    let mut paper = Paper::default();
    paper.paragraph("Before.");
    paper.push(deck_core::paper::page_break());
    paper.paragraph("After.");
    let (parts, _) = exported(&paper, "page-break");
    assert!(text(&parts, "word/document.xml").contains("<w:br w:type=\"page\"/>"));
    let (dir, _) = folders("docx-page-break-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let kinds: Vec<&BlockKind> = back.blocks.iter().map(|b| &b.kind).collect();
    assert_eq!(kinds.len(), 3, "{kinds:#?}");
    assert_eq!(kinds[1], &deck_core::paper::page_break());
}

#[test]
fn character_styles_are_word_s_and_come_back() {
    let paper = crate::paper_latex::tests::character_styles();
    let (parts, _) = exported(&paper, "character-styles");
    let document = text(&parts, "word/document.xml");
    for expected in [
        "<w:vertAlign w:val=\"superscript\"/>",
        "<w:vertAlign w:val=\"subscript\"/>",
        "<w:u w:val=\"single\"/>",
        "<w:b/><w:strike/>",
        "<w:smallCaps/>",
        "<w:highlight w:val=\"yellow\"/>",
    ] {
        assert!(document.contains(expected), "{expected}: {document}");
    }
    let (dir, _) = folders("docx-character-styles-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert_eq!(back.blocks[0].runs(), paper.blocks[0].runs());
}

#[test]
fn listings_are_source_code_paragraphs_and_come_back() {
    let paper = crate::paper_latex::tests::listings();
    let (parts, warnings) = exported(&paper, "listings");
    assert!(warnings.warnings.is_empty(), "{:?}", warnings.warnings);
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("<w:pStyle w:val=\"SourceCode\"/>"), "{document}");
    assert!(document.contains("SEQ Listing"), "{document}");
    assert!(text(&parts, "word/styles.xml").contains("w:styleId=\"SourceCode\""));
    let (dir, _) = folders("docx-listings-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let code: Vec<&BlockKind> =
        back.blocks.iter().map(|b| &b.kind).filter(|k| matches!(k, BlockKind::Code { .. })).collect();
    assert_eq!(code.len(), 2, "{:?}", back.blocks);
    let BlockKind::Code { source, caption, label, .. } = code[0] else { panic!() };
    assert_eq!(source, "def solve(a, b):\n    return b / a  # {braces} \\ and `ticks`");
    assert_eq!(caption, paper.blocks[1].runs().unwrap());
    assert_eq!(label, "lst:solve", "{:?}", back.blocks);
    let BlockKind::Code { source, .. } = code[1] else { panic!() };
    assert_eq!(source, "  plain [text]");
    assert_eq!(back.blocks[0].text(), "The solver is in @lst:solve.");
}

/// Chapters: the first heading style starts a page, its number is
/// "Chapter 1", references say "Chapter"; read back, they are chapters.
#[test]
fn chapters_start_pages_in_word() {
    let mut paper = crate::paper_latex::tests::with_appendices("");
    paper.layout.chapters = true;
    paper.paragraph("As in @sec:data.");
    let (parts, _) = exported(&paper, "chapters");
    let styles = text(&parts, "word/styles.xml");
    let heading1 = &styles[styles.find(r#"w:styleId="Heading1""#).unwrap()..];
    let heading1 = &heading1[..heading1.find("</w:style>").unwrap()];
    assert!(heading1.contains("<w:pageBreakBefore/>"), "{heading1}");
    assert!(text(&parts, "word/numbering.xml").contains(r#"<w:lvlText w:val="Chapter %1"/>"#));
    let (dir, _) = folders("docx-chapters-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert!(back.layout.chapters);
    let kinds = |p: &Paper| p.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&back).len(), kinds(&paper).len());
}

/// A front matter numbered i, ii…: a section of its own in lower roman
/// numerals, the main matter's from 1; read back, the same.
#[test]
fn the_front_matter_is_a_section_numbered_in_roman_numerals() {
    for columns in [1, 2] {
        let mut paper = crate::paper_latex::tests::with_appendices("");
        paper.layout.roman_front_matter = true;
        paper.layout.page_numbers = true;
        paper.layout.columns = columns;
        paper.blocks.insert(
            0,
            deck_core::paper::Block {
                id: 999,
                kind: BlockKind::Heading {
                    level: 1,
                    runs: vec![deck_core::model::Run::plain("Preface")],
                    numbered: false,
                    label: String::new(),
                    appendix: false,
                },
            },
        );
        let (parts, _) = exported(&paper, &format!("front-matter-{columns}"));
        let document = text(&parts, "word/document.xml");
        let roman = document.rfind(r#"<w:pgNumType w:fmt="lowerRoman"/>"#).expect("a roman section");
        let preface = document.find("Preface").unwrap();
        let main = document.find(r#"<w:pgNumType w:fmt="decimal" w:start="1"/>"#).expect("the main section");
        assert!(preface < roman && roman < document.find("Section 1").unwrap() && main > roman, "{document}");
        let (dir, _) = folders(&format!("docx-front-matter-read-{columns}"));
        let file = dir.join("back.docx");
        std::fs::write(&file, zip_parts(&parts)).unwrap();
        let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
        assert!(back.layout.roman_front_matter);
        assert_eq!(back.blocks.len(), paper.blocks.len());
    }
}

#[test]
fn references_to_pages_are_pageref_fields() {
    let paper = crate::paper_latex::tests::page_references();
    let (parts, _) = exported(&paper, "pages");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("PAGEREF "), "{document}");
    assert!(text(&parts, "word/settings.xml").contains("<w:updateFields w:val=\"true\"/>"));
    let (dir, _) = folders("docx-pages-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert_eq!(back.blocks[0].text(), "See @tab:far, on @tab:far[page].");
}

#[test]
fn landscape_pages_are_sections_of_their_own() {
    let paper = crate::paper_latex::tests::sideways();
    let (parts, _) = exported(&paper, "sideways");
    let document = text(&parts, "word/document.xml");
    assert_eq!(document.matches("<w:sectPr>").count(), 3, "{document}");
    assert!(document.contains(r#"w:orient="landscape""#), "{document}");
    let (dir, _) = folders("docx-sideways-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert_eq!(crate::paper_latex::tests::turned(&back), crate::paper_latex::tests::turned(&paper));
}

#[test]
fn paragraph_styles_are_word_styles() {
    let paper = crate::paper_latex::tests::styled();
    let (parts, _) = exported(&paper, "styled");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains(r#"<w:pStyle w:val="key-point"/>"#), "{document}");
    let styles = text(&parts, "word/styles.xml");
    assert!(styles.contains(r#"w:customStyle="1" w:styleId="note"><w:name w:val="note"/>"#), "{styles}");
    assert!(
        document.contains(r#"<w:rPr><w:rStyle w:val="term"/></w:rPr><w:t xml:space="preserve">soliton"#),
        "{document}"
    );
    assert!(styles.contains(r#"<w:style w:type="character" w:customStyle="1" w:styleId="term">"#), "{styles}");
    let (dir, _) = folders("docx-styled-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    crate::paper_latex::tests::same_styles(&back, &paper);
}

#[test]
fn quotations_are_in_the_quote_style() {
    let paper = crate::paper_latex::tests::quotations();
    let (parts, _) = exported(&paper, "quotations");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains(r#"<w:pStyle w:val="Quote"/>"#), "{document}");
    let (dir, _) = folders("docx-quotations-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let kinds = |p: &Paper| p.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&back), kinds(&paper));
}

#[test]
fn theorems_are_numbered_paragraphs_with_references() {
    let paper = crate::paper_latex::tests::theorems();
    let (parts, _) = exported(&paper, "theorems");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("SEQ Theorem"), "{document}");
    for shown in ["Theorem 1", "Definition 2", "Proof. ", " (Stokes). "] {
        assert!(document.contains(shown), "{shown}: {document}");
    }
    assert!(document.contains("REF _Ref1_thm_main"), "{document}");
    // Read back: the same blocks.
    let (dir, _) = folders("docx-theorems-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let kinds = |p: &Paper| p.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&back), kinds(&paper));
}

#[test]
fn author_year_citations_are_text() {
    let mut paper = everything("");
    if let Some(b) = &mut paper.bibliography {
        b.style = "apa".into();
    }
    let (parts, _) = exported(&paper, "apa");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("Smith") && document.contains("2020"), "{document}");
}

#[test]
fn tables_of_contents_are_fields_word_fills() {
    let mut paper = everything("");
    paper.meta.language = "fr".into();
    let lists = [
        Contents::Sections.block(None, "fr"),
        Contents::Figures.block(None, "fr"),
        Contents::Tables.block(Some("Tableaux"), "fr"),
    ];
    for (i, list) in lists.iter().enumerate() {
        paper.blocks.insert(i, deck_core::paper::Block { id: 9000 + i as u64, kind: list.clone() });
    }
    let (parts, _) = exported(&paper, "contents");
    let document = text(&parts, "word/document.xml");
    assert!(
        document.contains(r#"TOC \o "1-3" \h \z \u"#) && document.contains(r#"TOC \h \z \c "Figure""#),
        "{document}"
    );
    assert!(document.contains("Table des matières") && document.contains("Liste des figures"), "{document}");
    assert!(
        document.contains("<w:pStyle w:val=\"TOC1\"/>") && document.contains("<w:pStyle w:val=\"TableofFigures\"/>")
    );
    assert!(text(&parts, "word/settings.xml").contains("<w:updateFields w:val=\"true\"/>"));
    assert!(text(&parts, "word/styles.xml").contains("w:styleId=\"TOCHeading\""));
    // Read back, they are the same lists: the text Word shows is not the document's.
    let (dir, _) = folders("docx-contents-back");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    // (The document's page break comes back too, after them.)
    let raw: Vec<&BlockKind> = back
        .blocks
        .iter()
        .map(|b| &b.kind)
        .filter(|k| matches!(k, BlockKind::Raw { typst, .. } if !deck_core::paper::is_page_break(typst)))
        .collect();
    assert_eq!(raw.len(), 3, "{raw:?}");
    for (list, back) in lists.iter().zip(raw) {
        assert_eq!(list, back);
    }
    // Nor are their titles headings or paragraphs.
    assert!(back
        .blocks
        .iter()
        .filter(|b| !matches!(b.kind, BlockKind::Raw { .. }))
        .all(|b| !b.text().contains("Liste des figures") && !b.text().contains("Tableaux")));
    assert_eq!(back.meta.language, "fr");
}

/// The parts as a package again.
fn zip_parts(parts: &HashMap<String, Vec<u8>>) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        zip.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A word of a block of the document: the first one of at least four letters.
fn some_word(paper: &Paper, kind: fn(&BlockKind) -> bool) -> String {
    let block = paper.blocks.iter().find(|b| kind(&b.kind)).unwrap();
    block.text().split(|c: char| !c.is_alphabetic()).find(|w| w.chars().count() >= 4).unwrap().to_string()
}

/// The document with comments: on a word of a paragraph (answered and
/// done with), on a figure's caption, and on words no longer there.
pub(crate) fn commented() -> Paper {
    use deck_core::paper::{Comment, Reply};
    let mut paper = everything("");
    let word = some_word(&paper, |k| matches!(k, BlockKind::Paragraph(_)));
    let caption = paper.blocks.iter().find(|b| matches!(b.kind, BlockKind::Figure { .. })).unwrap().text();
    paper.comments = vec![
        Comment {
            quote: word,
            text: "Is this the right word?\nOr another one".into(),
            author: "Ada Lovelace".into(),
            date: "2026-12-01T10:00:00Z".into(),
            replies: vec![Reply { text: "It is.".into(), author: "Alan Turing".into(), date: String::new() }],
            resolved: true,
            ..Comment::default()
        },
        Comment { quote: caption, text: "A larger figure & a better caption".into(), ..Comment::default() },
        Comment { quote: "alone".into(), text: "In a cell".into(), ..Comment::default() },
        Comment { quote: "words that are not there".into(), text: "lost".into(), ..Comment::default() },
    ];
    paper
}

#[test]
fn comments_are_word_comments() {
    let paper = commented();
    let (parts, report) = exported(&paper, "comments");
    let document = text(&parts, "word/document.xml");
    for id in 0..4 {
        assert!(document.contains(&format!("<w:commentRangeStart w:id=\"{id}\"/>")), "{document}");
        assert!(document.contains(&format!("<w:commentReference w:id=\"{id}\"/>")));
    }
    assert!(!document.contains("<w:commentRangeStart w:id=\"4\"/>"));
    // The passage is the word itself, between the marks.
    let quote = &paper.comments[0].quote;
    let start = document.find("<w:commentRangeStart w:id=\"0\"/>").unwrap();
    let end = document.find("<w:commentRangeEnd w:id=\"0\"/>").unwrap();
    assert!(document[start..end].contains(&format!(">{quote}</w:t>")), "{}", &document[start..end]);
    let comments = text(&parts, "word/comments.xml");
    assert!(comments.contains("w:author=\"Ada Lovelace\" w:initials=\"AL\" w:date=\"2026-12-01T10:00:00Z\""));
    assert!(comments.contains(">Or another one<") && comments.contains("A larger figure &amp; a better"));
    let extended = text(&parts, "word/commentsExtended.xml");
    assert!(extended.contains("w15:paraIdParent=") && extended.contains("w15:done=\"1\""), "{extended}");
    assert!(text(&parts, "[Content_Types].xml").contains("/word/comments.xml"));
    assert!(text(&parts, "word/_rels/document.xml.rels").contains("Target=\"comments.xml\""));
    assert!(report.warnings.iter().any(|w| w.contains("1 comment(s)")), "{:?}", report.warnings);
}

#[test]
fn comments_come_back_from_word() {
    let paper = commented();
    let (parts, _) = exported(&paper, "comments-back");
    let (dir, _) = folders("docx-comments-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap();
    let comments = &back.paper.comments;
    assert_eq!(comments.len(), 3, "{comments:#?}");
    assert_eq!((comments[2].quote.as_str(), comments[2].text.as_str()), ("alone", "In a cell"));
    let (first, second) = (&comments[0], &comments[1]);
    assert_eq!(first.quote, paper.comments[0].quote);
    assert_eq!(first.text, "Is this the right word?\nOr another one");
    assert_eq!((first.author.as_str(), first.date.as_str()), ("Ada Lovelace", "2026-12-01T10:00:00Z"));
    assert!(first.resolved && !second.resolved);
    assert_eq!(first.replies.len(), 1);
    assert_eq!((first.replies[0].text.as_str(), first.replies[0].author.as_str()), ("It is.", "Alan Turing"));
    // The figure's comment names its caption, whole.
    assert_eq!(second.quote, paper.comments[1].quote);
    assert_eq!(second.text, "A larger figure & a better caption");
    // And each finds its words, with no marks left in the text.
    for comment in comments {
        assert!(back.paper.comment_place(comment).is_some(), "{comment:?}");
    }
    for block in &back.paper.blocks {
        assert!(!block.text().chars().any(|c| (0xF0000..=0xFFFFD).contains(&(c as u32))), "{}", block.text());
    }
}

#[test]
fn links_are_hyperlink_fields_and_come_back() {
    let mut paper = Paper::default();
    paper.paragraph(
        "Read [the guide](https://x.org/a?b=1&c=2), www.y.org or^[See https://z.org/n.] [mail](mailto:a@b.org).",
    );
    let (parts, _) = exported(&paper, "links");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains(" HYPERLINK &quot;https://x.org/a?b=1&amp;c=2&quot; "), "{document}");
    assert!(
        document.contains(" HYPERLINK &quot;https://www.y.org&quot; ") && document.contains(">www.y.org<"),
        "{document}"
    );
    assert!(text(&parts, "word/footnotes.xml").contains(" HYPERLINK &quot;https://z.org/n&quot; "));
    assert!(text(&parts, "word/styles.xml").contains("w:styleId=\"Hyperlink\""));
    let (dir, _) = folders("docx-links-back");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert_eq!(
        back.blocks[0].text(),
        "Read [the guide](https://x.org/a?b=1&c=2), www.y.org or^[See https://z.org/n.] [mail](mailto:a@b.org)."
    );
}

#[test]
fn aligned_columns_are_justified_cells_and_come_back() {
    use deck_core::model::Align;
    let mut paper = Paper::default();
    let cell = |t: &str| vec![Run::plain(t)];
    paper.push(BlockKind::Table {
        align: vec![Align::Left, Align::Center, Align::Right],
        rows: vec![vec![cell("Run"), cell("Depth"), cell("Speed")], vec![cell("a"), cell("2"), cell("1.4")]],
        header: true,
        caption: vec![],
        label: String::new(),
        spans: vec![],
        widths: vec![0.0, 0.25],
        landscape: false,
        wide: false,
    });
    let (parts, _) = exported(&paper, "aligned");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("<w:jc w:val=\"right\"/>"), "{document}");
    // The second column a quarter of the text's width, the others as wide as their text.
    assert_eq!(document.matches("<w:tcW w:w=\"0\" w:type=\"auto\"/>").count(), 4, "{document}");
    let (dir, _) = folders("docx-aligned-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let BlockKind::Table { align, .. } = &back.blocks[0].kind else { panic!("{:?}", back.blocks) };
    assert_eq!(align, &[Align::Left, Align::Center, Align::Right]);
}

#[test]
fn merged_cells_are_spanned_and_come_back() {
    use deck_core::paper::Span;
    let mut paper = Paper::default();
    let cell = |t: &str| vec![Run::plain(t)];
    let spans = vec![Span::parse("B1:C1").unwrap(), Span::parse("A2:A3").unwrap()];
    paper.push(BlockKind::Table {
        align: vec![],
        rows: vec![
            vec![cell("Run"), cell("Values"), cell("")],
            vec![cell("tall"), cell("2"), cell("1.4")],
            vec![cell(""), cell("3"), cell("1.6")],
        ],
        header: true,
        caption: vec![],
        label: String::new(),
        spans: spans.clone(),
        widths: vec![],
        landscape: false,
        wide: false,
    });
    let (parts, _) = exported(&paper, "merged");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("<w:gridSpan w:val=\"2\"/>"), "{document}");
    assert!(document.contains("<w:vMerge w:val=\"restart\"/>"), "{document}");
    let (dir, _) = folders("docx-merged-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let BlockKind::Table { spans: back_spans, rows, .. } = &back.blocks[0].kind else { panic!("{:?}", back.blocks) };
    assert_eq!(back_spans, &spans);
    assert_eq!(rows.iter().map(Vec::len).collect::<Vec<_>>(), [3, 3, 3]);
}

#[test]
fn tables_are_named_and_numbered_as_the_layout_says() {
    let mut paper = Paper::default();
    paper.layout.table_name = "Tab.".into();
    paper.layout.roman_tables = true;
    paper.paragraph("See @tab:b.");
    for label in ["tab:a", "tab:b"] {
        paper.push(BlockKind::Table {
            rows: vec![vec![vec![Run::plain("x")]]],
            header: false,
            align: vec![],
            spans: vec![],
            widths: vec![],
            caption: vec![Run::plain("Runs.")],
            label: label.into(),
            landscape: false,
            wide: false,
        });
    }
    let (parts, _) = exported(&paper, "named");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("SEQ Table \\* ROMAN"), "{document}");
    assert!(document.contains(">Tab. II<"), "{document}");
    let (dir, _) = folders("docx-named-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let captions: Vec<String> = back
        .blocks
        .iter()
        .filter_map(|b| match &b.kind {
            BlockKind::Table { caption, .. } => Some(caption.iter().map(|r| r.text.as_str()).collect()),
            _ => None,
        })
        .collect();
    assert_eq!(captions, ["Runs.", "Runs."]);
}

#[test]
fn tables_are_numbered_by_section() {
    let mut paper = Paper::default();
    paper.layout.heading_numbers = true;
    paper.layout.figures_by_section = true;
    let table = |label: &str| BlockKind::Table {
        rows: vec![vec![vec![Run::plain("x")]]],
        header: false,
        align: vec![],
        spans: vec![],
        widths: vec![],
        caption: vec![Run::plain("Runs.")],
        label: label.into(),
        landscape: false,
        wide: false,
    };
    paper.heading(1, "One");
    paper.push(table("tab:a"));
    paper.heading(1, "Two");
    paper.push(table("tab:b"));
    paper.push(table("tab:c"));
    paper.paragraph("See @tab:a and @tab:c.");
    let (parts, _) = exported(&paper, "by-section");
    let document = text(&parts, "word/document.xml");
    assert!(!document.contains("SEQ Table"), "{document}");
    for number in [">1.1<", ">2.1<", ">2.2<"] {
        assert!(document.contains(number), "{number} in {document}");
    }
    let (dir, _) = folders("docx-by-section-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert!(back.layout.figures_by_section);
    let captions = back
        .blocks
        .iter()
        .filter(
            |b| matches!(&b.kind, BlockKind::Table { caption, .. } if caption.len() == 1 && caption[0].text == "Runs."),
        )
        .count();
    assert_eq!(captions, 3);
}

/// `@key[p. 12]` cites a page; `@tab:a[Tab.]` and `@tab:a[]` print
/// another word or the number alone. Word, LaTeX and pandoc write them,
/// and the Word import reads the page back from the citation field.
#[test]
fn locators_and_other_words_of_references() {
    let mut paper = Paper {
        bibliography: Some(deck_core::cite::Bibliography { file: "refs.bib".into(), style: "ieee".into() }),
        ..Paper::default()
    };
    paper.push(BlockKind::Table {
        rows: vec![vec![vec![Run::plain("x")]]],
        header: false,
        align: vec![],
        spans: vec![],
        widths: vec![],
        caption: vec![Run::plain("Runs.")],
        label: "tab:a".into(),
        landscape: false,
        wide: false,
    });
    paper.paragraph("See @smith2020[p. 12] @doe:book-1, @tab:a[Tab.] and row 2 of @tab:a[].");
    let (parts, _) = exported(&paper, "locators");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains(", p. 12<"), "{document}");
    assert!(document.contains("&quot;locator&quot;:&quot;12&quot;"), "{document}");
    assert!(document.contains(">Tab.\u{a0}<") && document.contains("row 2 of <"), "{document}");
    let (dir, _) = crate::paper_latex::tests::folders("docx-locators-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let texts: Vec<String> = back.blocks.iter().map(|b| b.text()).collect();
    assert!(texts.iter().any(|t| t.contains("[p. 12]")), "{texts:?}");

    let sources = crate::paper_latex::Sources {
        bib_keys: vec!["smith2020".into(), "doe:book-1".into()],
        bibliography: Some("refs".into()),
        ..Default::default()
    };
    let tex = crate::paper_latex::main_tex(&paper, &sources).0;
    assert!(
        tex.contains("\\cite[p.~12]{smith2020}\\cite{doe:book-1}")
            || tex.contains("\\cite[p.~12]{smith2020} \\cite{doe:book-1}"),
        "{tex}"
    );
    assert!(tex.contains("Tab.~\\ref{tab:a} and row 2 of \\ref{tab:a}."), "{tex}");
    let sources =
        crate::paper_pandoc::Sources { bib_keys: vec!["smith2020".into(), "doe:book-1".into()], ..Default::default() };
    let (md, _) = crate::paper_pandoc::markdown(&paper, &sources);
    assert!(md.contains("[@smith2020, p. 12; @doe:book-1]"), "{md}");
    assert!(md.contains("Tab.\u{a0}[-@tab:a] and row 2 of [-@tab:a]."), "{md}");
}

#[test]
fn index_entries_are_xe_fields_and_come_back() {
    use deck_core::model::{Paragraph, Run};
    let mut paper = Paper::default();
    paper.push(BlockKind::Paragraph(Paragraph {
        runs: vec![
            Run::plain("Deep "),
            Run { text: "waves".into(), index: Some(String::new()), ..Run::default() },
            Run::plain(" and "),
            Run { text: "tides".into(), index: Some("Tide: spring".into()), ..Run::default() },
            Run::plain("."),
        ],
        ..Paragraph::default()
    }));
    paper.push(BlockKind::Raw {
        typst: deck_core::paper::INDEX_TYPST.into(),
        latex: deck_core::paper::INDEX_LATEX.into(),
    });
    let (parts, _) = exported(&paper, "index");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains(" XE \"waves\" ") && document.contains(r#" XE "Tide\: spring" "#), "{document}");
    assert!(document.contains("INDEX \\c \"2\""), "{document}");
    let (dir, _) = folders("docx-index-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let md = deck_core::paper::markdown::to_markdown(&back);
    assert!(md.contains("Deep [waves]{index} and [tides]{index=\"Tide: spring\"}."), "{md}");
    assert!(md.contains("#decker-index()") && !md.contains("Index\n"), "{md}");
}

#[test]
fn tracked_changes_are_word_s_and_come_back() {
    use deck_core::model::{Paragraph, Revision, RevisionKind, Run};
    let mut paper = Paper::default();
    paper.meta.track_changes = true;
    let revision =
        |kind, author: &str| Some(Revision { kind, author: author.into(), date: "2026-12-01T10:00:00Z".into() });
    paper.push(BlockKind::Paragraph(Paragraph {
        runs: vec![
            Run::plain("Deep "),
            Run { text: "cold ".into(), revision: revision(RevisionKind::Insertion, "Ana"), ..Run::default() },
            Run {
                text: "warm ".into(),
                italic: true,
                revision: revision(RevisionKind::Deletion, "Bo"),
                ..Run::default()
            },
            Run::plain("water."),
        ],
        ..Paragraph::default()
    }));
    let (parts, _) = exported(&paper, "changes");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains(r#"<w:ins w:id="1" w:author="Ana" w:date="2026-12-01T10:00:00Z"><w:r>"#), "{document}");
    assert!(document.contains(r#"<w:delText xml:space="preserve">warm </w:delText>"#), "{document}");
    let (dir, _) = folders("docx-changes-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert_eq!(back.blocks[0].runs(), paper.blocks[0].runs());
    assert!(text(&parts, "word/settings.xml").contains("<w:trackRevisions/><w:autoHyphenation/><w:updateFields"));
    assert!(back.meta.track_changes);
}

/// Endnotes are Word's endnotes, and come back as the layout's endnotes.
#[test]
fn endnotes_are_word_s_and_come_back() {
    let mut paper =
        deck_core::paper::markdown::from_markdown("Deep water^[First note.] is far^[Second note.].\n").unwrap();
    paper.layout.endnotes = true;
    let (parts, _) = exported(&paper, "endnotes");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("<w:endnoteReference w:id=\"1\"/>") && !document.contains("footnoteReference"));
    assert!(text(&parts, "word/endnotes.xml").contains("Second note."));
    assert!(!text(&parts, "word/footnotes.xml").contains("Second note."));
    assert!(text(&parts, "word/_rels/document.xml.rels").contains("endnotes.xml"));
    let (dir, _) = folders("docx-endnotes-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap();
    assert!(back.paper.layout.endnotes);
    assert_eq!(back.paper.blocks[0].text(), paper.blocks[0].text());
    assert!(back.warnings.iter().all(|w| !w.contains("endnote")), "{:?}", back.warnings);
}

/// A two-sided paper: mirrored margins, the even pages' head and foot
/// mirrored, read back as two-sided.
#[test]
fn two_sided_papers_mirror_their_margins() {
    let mut paper = deck_core::paper::markdown::from_markdown("Deep water.\n").unwrap();
    paper.layout.two_sided = true;
    paper.layout.header = Running { left: "Left".into(), right: "Right".into(), ..Running::default() };
    let (parts, _) = exported(&paper, "two-sided");
    let settings = text(&parts, "word/settings.xml");
    assert!(settings.contains("<w:mirrorMargins/><w:autoHyphenation/><w:evenAndOddHeaders/>"));
    assert!(text(&parts, "word/document.xml").contains("<w:headerReference w:type=\"even\" r:id=\"rIdHeaderEven\"/>"));
    let even = text(&parts, "word/header2.xml");
    assert!(even.find("Right").unwrap() < even.find("Left").unwrap(), "{even}");
    let odd = text(&parts, "word/header1.xml");
    assert!(odd.find("Left").unwrap() < odd.find("Right").unwrap(), "{odd}");
    let (dir, _) = folders("docx-two-sided-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap();
    assert!(back.paper.layout.two_sided);
}

/// A watermark is Word's, on every page, the title page too, and comes
/// back.
#[test]
fn a_watermark_is_word_s() {
    let mut paper = deck_core::paper::markdown::from_markdown("Deep water.\n").unwrap();
    paper.layout.watermark = "DRAFT & co".into();
    paper.layout.header = Running { left: "Head".into(), ..Running::default() };
    let (parts, _) = exported(&paper, "watermark");
    let header = text(&parts, "word/header1.xml");
    assert!(header.contains("string=\"DRAFT &amp; co\"") && header.contains("Head"), "{header}");
    assert!(text(&parts, "word/header3.xml").contains("PowerPlusWaterMarkObject"));
    assert!(text(&parts, "word/document.xml").contains("w:type=\"first\" r:id=\"rIdHeaderFirst\""));
    roxmltree::Document::parse(&header).unwrap();
    let (dir, _) = folders("docx-watermark-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap();
    assert_eq!(back.paper.layout.watermark, "DRAFT & co");
}

/// A title page: a section of its own, centred, unnumbered; the text's
/// pages from 1; read back.
#[test]
fn the_title_page_is_a_section_of_its_own() {
    let mut paper = deck_core::paper::markdown::from_markdown("Deep water.\n").unwrap();
    paper.meta.title = "Waves".into();
    paper.meta.abstract_text = "We measure.".into();
    paper.layout.title_page = true;
    paper.layout.page_numbers = true;
    let (parts, _) = exported(&paper, "title-page");
    let document = text(&parts, "word/document.xml");
    let centred = document.find("<w:vAlign w:val=\"center\"/>").expect("a centred section");
    assert!(document.find("Waves").unwrap() < centred && centred < document.find("We measure").unwrap(), "{document}");
    assert!(document.contains("<w:pgNumType w:start=\"1\"/>"), "{document}");
    assert_eq!(document.matches("<w:headerReference w:type=\"default\"").count(), 1, "{document}");
    let (dir, _) = folders("docx-title-page-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap();
    assert!(back.paper.layout.title_page);
    assert_eq!(back.paper.meta.abstract_text, "We measure.");
    assert_eq!(back.paper.blocks.len(), paper.blocks.len());
}

/// Tables ruled round their cells: Word's borders inside and out; read
/// back so, as Word's Table Grid style is.
#[test]
fn ruled_tables_have_word_s_borders() {
    let mut paper = deck_core::paper::markdown::from_markdown("| a | b |\n| --- | --- |\n| 1 | 2 |\n").unwrap();
    paper.layout.table_grid = true;
    let (parts, _) = exported(&paper, "grid");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains("<w:insideV w:val=\"single\""), "{document}");
    let (dir, _) = folders("docx-grid-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    assert!(crate::paper_from_docx::read_docx(&file).unwrap().paper.layout.table_grid);
    paper.layout.table_grid = false;
    let (parts, _) = exported(&paper, "no-grid");
    assert!(!text(&parts, "word/document.xml").contains("insideV"));
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    assert!(!crate::paper_from_docx::read_docx(&file).unwrap().paper.layout.table_grid);
}

/// Headings numbered I, I.A with a dot: Word's numerals for each level,
/// read back.
#[test]
fn headings_are_numbered_as_the_layout_says() {
    let mut paper = deck_core::paper::markdown::from_markdown("# Waves\n\nText.\n\n## Deep\n\nMore.\n").unwrap();
    paper.layout.heading_numbers = true;
    paper.layout.heading_numbering = "I.A.".into();
    let (parts, _) = exported(&paper, "numbering");
    let numbering = text(&parts, "word/numbering.xml");
    assert!(
        numbering.contains("<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"upperRoman\"/>"),
        "{numbering}"
    );
    assert!(
        numbering.contains("<w:lvl w:ilvl=\"1\"><w:start w:val=\"1\"/><w:numFmt w:val=\"upperLetter\"/>"),
        "{numbering}"
    );
    let (dir, _) = folders("docx-numbering-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert!(back.layout.heading_numbers);
    assert_eq!(back.layout.heading_numbering, "I.A.");
}

/// Equation numbers at the left: the number's cell first; read back.
#[test]
fn equation_numbers_go_left() {
    let mut paper = deck_core::paper::markdown::from_markdown("Text.\n\n$$ e = m c^2 $$ {#eq:e}\n").unwrap();
    paper.layout.equation_numbers_left = true;
    let (parts, _) = exported(&paper, "leqno");
    let document = text(&parts, "word/document.xml");
    let number = document.find("SEQ Equation").expect("a number");
    assert!(number < document.find("<m:oMath").unwrap(), "{document}");
    let (dir, _) = folders("docx-leqno-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert!(back.layout.equation_numbers_left);
    assert!(
        back.blocks.iter().any(|b| matches!(b.kind, BlockKind::Equation { numbered: true, .. })),
        "{:?}",
        back.blocks
    );
    paper.layout.equation_numbers_left = false;
    let (parts, _) = exported(&paper, "reqno");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    assert!(!crate::paper_from_docx::read_docx(&file).unwrap().paper.layout.equation_numbers_left);
}

/// Numbered lists numbered 1), a), i): Word's levels so; read back.
#[test]
fn lists_are_numbered_as_the_layout_says() {
    let mut paper = deck_core::paper::markdown::from_markdown("1. Waves\n    1. Deep\n").unwrap();
    paper.layout.list_numbering = "1)a)i)".into();
    let (parts, _) = exported(&paper, "list-numbering");
    let numbering = text(&parts, "word/numbering.xml");
    assert!(numbering.contains("<w:numFmt w:val=\"lowerLetter\"/><w:lvlText w:val=\"%2)\"/>"), "{numbering}");
    let (dir, _) = folders("docx-list-numbering-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    assert_eq!(crate::paper_from_docx::read_docx(&file).unwrap().paper.layout.list_numbering, "1)a)i)");
}

/// Lists that start at 4, again at 10, with a list inside: instances of
/// Word's numbering of their own, read back as the same starts.
#[test]
fn lists_start_at_their_numbers_in_word() {
    let paper = deck_core::paper::markdown::from_markdown(
        "4. Four\n5. Five\n    1. Inner\n    2. Inner two\n10. Ten\n11. Eleven\n\nText.\n\n1. One\n",
    )
    .unwrap();
    let (parts, _) = exported(&paper, "list-starts");
    let numbering = text(&parts, "word/numbering.xml");
    assert!(numbering.contains("<w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"4\"/>"), "{numbering}");
    assert!(numbering.contains("<w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"10\"/>"), "{numbering}");
    let (dir, _) = folders("docx-list-starts-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let kinds: Vec<_> = back.blocks.iter().map(|b| b.kind.clone()).collect();
    assert_eq!(kinds, paper.blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>());
}

/// Footnotes numbered *, †…: Word's `chicago` numerals, read back.
#[test]
fn footnote_symbols_go_to_word_and_come_back() {
    let mut paper = deck_core::paper::markdown::from_markdown("Waves^[Deep.] and tanks^[Shallow.].\n").unwrap();
    paper.layout.footnote_numbering = "*".into();
    let (parts, _) = exported(&paper, "footnote-symbols");
    let settings = text(&parts, "word/settings.xml");
    assert!(settings.contains("<w:footnotePr><w:numFmt w:val=\"chicago\"/><w:footnote "), "{settings}");
    let document = text(&parts, "word/document.xml");
    let section = &document[document.rfind("<w:sectPr").unwrap()..];
    let note = section.find("<w:footnotePr><w:numFmt w:val=\"chicago\"/></w:footnotePr>").expect(section);
    assert!(note < section.find("<w:pgSz").unwrap(), "{section}");
    assert!(section.rfind("Reference ").is_none_or(|r| r < note), "{section}");
    let (dir, _) = folders("docx-footnote-symbols-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap();
    assert_eq!(back.paper.layout.footnote_numbering, "*");
    // By default, none.
    paper.layout.footnote_numbering = "1".into();
    let (parts, _) = exported(&paper, "footnote-numbers");
    assert!(!text(&parts, "word/settings.xml").contains("numFmt"));
}

/// Justified text is hyphenated in Word as Typst hyphenates it; not when
/// the layout says so. Read back.
#[test]
fn hyphenation_goes_to_word_and_comes_back() {
    let mut paper = deck_core::paper::markdown::from_markdown("Deep water.\n").unwrap();
    paper.layout.two_sided = true;
    paper.meta.track_changes = true;
    let (parts, _) = exported(&paper, "hyphenated");
    let settings = text(&parts, "word/settings.xml");
    // In the order of Word's schema.
    assert!(
        settings.contains(
            "<w:mirrorMargins/><w:trackRevisions/><w:autoHyphenation/><w:evenAndOddHeaders/><w:updateFields "
        ),
        "{settings}"
    );
    let (dir, _) = folders("docx-hyphenated-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    assert!(crate::paper_from_docx::read_docx(&file).unwrap().paper.layout.hyphenate);
    paper.layout.hyphenate = false;
    let (parts, _) = exported(&paper, "not-hyphenated");
    assert!(!text(&parts, "word/settings.xml").contains("autoHyphenation"));
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    assert!(!crate::paper_from_docx::read_docx(&file).unwrap().paper.layout.hyphenate);
}

/// A table across the columns of a two-column document: a section of one
/// column, continuous, between two of two columns, also continuous; read
/// back across the columns.
#[test]
fn a_table_across_the_columns_is_a_section_of_one_column() {
    let paper = crate::paper_latex::tests::across();
    let (parts, _) = exported(&paper, "across");
    let document = text(&parts, "word/document.xml");
    let sections: Vec<&str> = document.split("<w:sectPr>").skip(1).collect();
    assert_eq!(sections.len(), 3, "{document}");
    let columns = |s: &str| s.contains("<w:cols w:num=\"2\"");
    assert!(columns(sections[0]) && !columns(sections[1]) && columns(sections[2]), "{document}");
    // The one-column section and the one after start on the same page.
    assert!(sections[1].contains("<w:type w:val=\"continuous\"/>"), "{}", sections[1]);
    assert!(sections[2].contains("<w:type w:val=\"continuous\"/>"), "{}", sections[2]);
    // The table is in the section of one column.
    let table = document.find("<w:tbl>").unwrap();
    let ends: Vec<usize> = document.match_indices("<w:sectPr>").map(|(i, _)| i).collect();
    assert!(ends[0] < table && table < ends[1], "{document}");
    let (dir, _) = folders("docx-across-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    assert_eq!(back.layout.columns, 2);
    assert!(back.blocks.iter().any(|b| matches!(b.kind, BlockKind::Table { wide: true, .. })), "{:?}", back.blocks);
    assert!(back.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Paragraph(_))).all(|b| !b.wide()));
}

#[test]
fn cropped_pictures_are_cropped_in_word() {
    let mut paper = Paper::default();
    paper.push(BlockKind::Figure {
        src: "assets/tank.png".into(),
        caption: vec![Run::plain("Tank.")],
        label: "fig:tank".into(),
        width: Some(0.5),
        panels: vec![],
        alt: String::new(),
        landscape: false,
        wide: false,
        // The picture is 4 by 2 pixels: a quarter off each side.
        crop: Some([1.0, 0.0, 1.0, 0.0]),
    });
    let (parts, _) = exported(&paper, "cropped");
    let document = text(&parts, "word/document.xml");
    assert!(document.contains(r#"<a:srcRect l="25000" t="0" r="25000" b="0"/>"#), "{document}");
    let (dir, _) = folders("docx-cropped-read");
    let file = dir.join("back.docx");
    std::fs::write(&file, zip_parts(&parts)).unwrap();
    let back = crate::paper_from_docx::read_docx(&file).unwrap().paper;
    let crop = back.blocks.iter().find_map(|b| match &b.kind {
        BlockKind::Figure { crop, .. } => Some(*crop),
        _ => None,
    });
    assert_eq!(crop, Some(Some([1.0, 0.0, 1.0, 0.0])), "{:?}", back.blocks);
}
