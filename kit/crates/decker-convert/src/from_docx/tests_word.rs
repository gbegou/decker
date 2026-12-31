//! Tests of the Word import on files as Word and its reference managers write them,
//! which are the documents people have.

use decker_doc::{BlockKind, Theorem};
use decker_text::Text;

use super::tests::{field, import, p, r, styled, written, NAMESPACES};

/// The body of a document as Word writes it: a title block typed, a heading, references,
/// a citation of Zotero, a note, a numbered formula, a figure, a list and a table.
fn word_body() -> String {
    let picture = "<w:r><w:drawing><wp:inline><wp:extent cx=\"2286000\" cy=\"1143000\"/><wp:docPr id=\"1\" \
        name=\"Picture 1\"/><a:graphic><a:graphicData><a:blip r:embed=\"rId9\"/></a:graphicData></a:graphic>\
        </wp:inline></w:drawing></w:r>";
    let zotero = "ADDIN ZOTERO_ITEM CSL_CITATION {&quot;citationItems&quot;:[{&quot;id&quot;:3,&quot;itemData&quot;:\
        {&quot;id&quot;:3,&quot;type&quot;:&quot;book&quot;,&quot;title&quot;:&quot;Th&#233;orie&quot;,\
        &quot;author&quot;:[{&quot;family&quot;:&quot;Fourier&quot;,&quot;given&quot;:&quot;Joseph&quot;}],\
        &quot;issued&quot;:{&quot;date-parts&quot;:[[1822]]}}}]}";
    let formula = "<m:oMathPara><m:oMath><m:r><m:t>E=m</m:t></m:r><m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e>\
        <m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></m:oMathPara>";
    let header = "<w:tbl><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>x</w:t>\
        </w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>y</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>1</w:t>\
        </w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";
    let bullet = "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"2\"/>\
        </w:numPr></w:pPr><w:r><w:t>a point</w:t></w:r></w:p>";
    [
        p("Title", &r("Waves in a tank")),
        p("", &r("Abstract. We measure waves.")),
        p("", &r("Keywords: waves; tanks")),
        p(
            "Heading1",
            &format!("<w:bookmarkStart w:id=\"1\" w:name=\"_Ref100\"/>{}<w:bookmarkEnd w:id=\"1\"/>", r("Method")),
        ),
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
                r(" at 5$ a litre.")
            ),
        ),
        format!("<w:p>{formula}<w:r><w:tab/><w:t>(1)</w:t></w:r></w:p>"),
        p("", picture),
        p(
            "Caption",
            &format!(
                "<w:bookmarkStart w:id=\"2\" w:name=\"_Ref200\"/>{}<w:bookmarkEnd w:id=\"2\"/>",
                r("Figure 1: The tank.")
            ),
        ),
        bullet.to_string(),
        p("Heading2", &r("Results")),
        header.to_string(),
    ]
    .concat()
}

#[test]
fn a_document_as_word_writes_it() {
    let body = word_body();
    let footnotes = "<w:footnotes xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
        <w:footnote w:type=\"separator\" w:id=\"0\"><w:p/></w:footnote><w:footnote w:id=\"2\"><w:p><w:r>\
        <w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> A note.</w:t></w:r></w:p></w:footnote></w:footnotes>";
    let imported = import(&body, &[("word/footnotes.xml", footnotes)]);
    let meta = &imported.document.meta;
    assert_eq!(meta.title.to_plain(), "Waves in a tank");
    assert_eq!(meta.summary.to_plain(), "We measure waves.");
    assert_eq!(meta.keywords, ["waves", "tanks"]);
    assert_eq!(meta.bibliography, ["references.bib"]);
    let text = written(&imported.document);
    let expected = "# Method {#sec:1}\n\nAs in @sec:1 and @fig:1, see [@fourier1822]^[A note.] at 5\\$ a litre.\n\n\
        $$ E = m c^2 $$\n\n![The tank.](media/image1.png){#fig:1 width=\"37%\"}\n\n- a point\n\n## Results\n\n\
        | **x** | y |\n| --- | --- |\n| 1 | 2 |\n";
    assert!(text.ends_with(expected), "{text}");
    let bibliography = imported.files.iter().find(|file| file.name == "references.bib").expect("a bibliography");
    let bibliography = String::from_utf8_lossy(&bibliography.content);
    assert!(bibliography.contains("@book{fourier1822"), "{bibliography}");
}

#[test]
fn word_s_own_equation_numbers() {
    // Word 365 numbers an equation with `#(1)` at its end.
    let body = "<w:p><m:oMathPara><m:oMath><m:r><m:t>E=mc#(1)</m:t></m:r></m:oMath></m:oMathPara></w:p>";
    let document = import(body, &[]).document;
    let BlockKind::Equation(equation) = &document.blocks()[0].kind else { panic!("an equation") };
    assert_eq!((equation.source.as_str(), equation.numbered), ("E = m c", true));
}

#[test]
fn bold_numbered_paragraphs_are_headings() {
    let bold = |text: &str| p("", &styled("<w:b/>", text));
    let body = [
        bold("Abstract"),
        p("", &r("We do it.")),
        bold("1. Introduction"),
        p("", &r("Text.")),
        bold("1.1 Scope"),
        bold("2021 was hot."),
        bold("References"),
    ]
    .concat();
    let document = import(&body, &[]).document;
    assert_eq!(document.meta.summary.to_plain(), "We do it.");
    let text = written(&document);
    assert!(text.ends_with("# Introduction\n\nText.\n\n## Scope\n\n**2021 was hot.**\n\n# References\n"), "{text}");
}

#[test]
fn endnote_and_word_s_own_citations() {
    let endnote = "ADDIN EN.CITE &lt;EndNote&gt;&lt;Cite&gt;&lt;RecNum&gt;7&lt;/RecNum&gt;&lt;record&gt;&lt;rec-number&gt;7\
        &lt;/rec-number&gt;&lt;ref-type name=\"Book\"&gt;6&lt;/ref-type&gt;&lt;contributors&gt;&lt;authors&gt;&lt;author\
        &gt;Lovelace, Ada&lt;/author&gt;&lt;/authors&gt;&lt;/contributors&gt;&lt;titles&gt;&lt;title&gt;Notes&lt;/title\
        &gt;&lt;/titles&gt;&lt;dates&gt;&lt;year&gt;1843&lt;/year&gt;&lt;/dates&gt;&lt;/record&gt;&lt;/Cite&gt;&lt;/EndNote&gt;";
    // A citation whose data EndNote stores apart, in base64, broken in lines.
    let data = "PEVuZE5vdGU+PENpdGU+PFJlY051bT45PC9SZWNOdW0+PHJlY29yZD48cmVjLW51bWJlcj45PC9yZWMtbnVt\n\
        YmVyPjxyZWYtdHlwZSBuYW1lPSJKb3VybmFsIEFydGljbGUiPjE3PC9yZWYtdHlwZT48Y29udHJpYnV0b3JzPjxhdXRob3JzPjxhdXRob3I+\
        Q3VyaWUsIE1hcmllPC9hdXRob3I+PC9hdXRob3JzPjwvY29udHJpYnV0b3JzPjx0aXRsZXM+PHRpdGxlPlJhZGlvYWN0aXZlIHN1YnN0YW5j\
        ZXM8L3RpdGxlPjwvdGl0bGVzPjxkYXRlcz48eWVhcj4xOTAzPC95ZWFyPjwvZGF0ZXM+PC9yZWNvcmQ+PC9DaXRlPjwvRW5kTm90ZT4=";
    let stored = format!(
        "{}<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> ADDIN EN.CITE \
         </w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"begin\"><w:fldData xml:space=\"preserve\">{data}\
         </w:fldData></w:fldChar></w:r><w:r><w:instrText xml:space=\"preserve\"> ADDIN EN.CITE.DATA </w:instrText>\
         </w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>{}\
         <w:r><w:fldChar w:fldCharType=\"end\"/></w:r>",
        r("Radium "),
        r("[2]")
    );
    let body = [
        p(
            "",
            &format!(
                "{}{}{}{}",
                r("Notes "),
                field(endnote, "[1]"),
                r(" and theory "),
                field(" CITATION Fou22 \\l 1033 ", "(Fourier, 1822)")
            ),
        ),
        p("", &stored),
        format!("<w:p>{}</w:p>", field("ADDIN EN.REFLIST", "1. Lovelace, A. Notes. 1843.")),
    ]
    .concat();
    let sources =
        "<b:Sources xmlns:b=\"http://schemas.openxmlformats.org/officeDocument/2006/bibliography\"><b:Source>\
        <b:Tag>Fou22</b:Tag><b:SourceType>Book</b:SourceType><b:Author><b:Author><b:NameList><b:Person><b:Last>Fourier\
        </b:Last><b:First>Joseph</b:First></b:Person></b:NameList></b:Author></b:Author><b:Title>Théorie</b:Title>\
        <b:Year>1822</b:Year></b:Source></b:Sources>";
    let imported = import(&body, &[("customXml/item1.xml", sources)]);
    let text = written(&imported.document);
    assert!(text.contains("Notes [@lovelace1843] and theory [@fourier1822]\n\nRadium [@curie1903]\n"), "{text}");
    assert!(!text.contains("1843."), "the list EndNote printed is left out: {text}");
    let bibliography = imported.files.iter().find(|file| file.name == "references.bib").expect("a bibliography");
    let bibliography = String::from_utf8_lossy(&bibliography.content);
    assert!(bibliography.contains("@book{lovelace1843") && bibliography.contains("@book{fourier1822"));
    assert!(bibliography.contains("@article{curie1903"), "{bibliography}");
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
}

#[test]
fn theorems_typed_in_word() {
    let body = [
        p("", &(styled("<w:b/>", "Lemme 3 (Fourier). ") + &styled("<w:i/>", "Toute onde passe."))),
        p("", &(styled("<w:i/>", "Démonstration. ") + &r("Évident. ∎"))),
        p("", &(styled("<w:b/>", "Définition 4. ") + &r("Une onde avance."))),
        p("", &r("Exemple 1 le montre.")),
        p("", &(styled("<w:b/>", "Théorème") + &r(" tient."))),
    ]
    .concat();
    let document = import(&body, &[]).document;
    let theorem = |kind: &str, name: &str| (kind.to_string(), name.to_string());
    let kinds: Vec<(String, String)> = document
        .blocks()
        .iter()
        .map(|block| match &block.kind {
            BlockKind::Theorem(Theorem { kind, name, .. }) => (kind.clone(), name.clone()),
            _ => (String::from("paragraph"), String::new()),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            theorem("lemma", "Fourier"),
            theorem("proof", ""),
            theorem("definition", ""),
            theorem("paragraph", ""),
            theorem("paragraph", "")
        ]
    );
    let BlockKind::Theorem(proof) = &document.blocks()[1].kind else { panic!("a proof") };
    assert_eq!(proof.text, Text::plain("Évident."));
}

#[test]
fn the_styles_pandoc_gives_ordinary_paragraphs_say_nothing() {
    let paragraph = |style: &str, text: &str| {
        format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
    };
    let style = |id: &str, name: &str, based: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>\
             <w:basedOn w:val=\"{based}\"/></w:style>"
        )
    };
    let styles = format!(
        "<w:styles {NAMESPACES}>{}{}{}{}</w:styles>",
        style("BodyText", "Body Text", "Normal"),
        style("FirstParagraph", "First Paragraph", "BodyText"),
        style("DefinitionTerm", "Definition Term", "Normal"),
        style("Mine", "Mine", "BodyText")
    );
    let body = [
        paragraph("FirstParagraph", "One."),
        paragraph("DefinitionTerm", "Water"),
        paragraph("Definition", "A liquid."),
        paragraph("Mine", "Own."),
    ];
    let imported = import(&body.concat(), &[("word/styles.xml", &styles)]);
    let expected = "One.\n\n**Water**\n\nA liquid.\n\n::: {custom-style=\"Mine\"}\nOwn.\n:::\n";
    assert!(written(&imported.document).ends_with(expected), "{}", written(&imported.document));
    assert_eq!(imported.diagnostics.len(), 1, "{:?}", imported.diagnostics);
}

#[test]
fn letters_of_wingdings_and_symbol_are_the_signs_they_show() {
    let run = |font: &str, words: &str| {
        format!("<w:r><w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\"/></w:rPr><w:t>{words}</w:t></w:r>")
    };
    let sign = |font: &str, code: &str| format!("<w:r><w:sym w:font=\"{font}\" w:char=\"{code}\"/></w:r>");
    let runs = [
        run("Wingdings", "\u{f0fc}"),
        run("Calibri", " \u{e0} "),
        run("Symbol", "W"),
        sign("Wingdings", "F0E0"),
        sign("Symbol", "61"),
    ];
    let document = import(&p("", &runs.concat()), &[]).document;
    let BlockKind::Paragraph(paragraph) = &document.blocks()[0].kind else { panic!("a paragraph") };
    assert_eq!(paragraph.text.to_plain(), "✓ à Ω→α");
}

#[test]
fn a_file_in_calibri_or_arial_keeps_its_font_and_is_as_wide() {
    let styles = |fonts: &str| {
        format!(
            "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:docDefaults>\
             <w:rPrDefault><w:rPr><w:rFonts {fonts}/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"
        )
    };
    let theme = "<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:minorFont>\
                 <a:latin typeface=\"Calibri\"/></a:minorFont></a:theme>";
    let of = |fonts: &str| {
        let parts = [("word/styles.xml", styles(fonts)), ("word/theme/theme1.xml", theme.to_string())];
        let parts: Vec<(&str, &str)> = parts.iter().map(|(name, text)| (*name, text.as_str())).collect();
        import(&p("", "<w:r><w:t>Water</w:t></w:r>"), &parts).document
    };
    assert_eq!(of("w:ascii=\"Arial\"").layout.text.font, "Arial");
    assert_eq!(of("w:ascii=\"Garamond\"").layout.text.font, "", "decker has none as wide");
    let document = of("w:asciiTheme=\"minorHAnsi\"");
    assert_eq!(document.layout.text.font, "Calibri");

    // Its pages are in Carlito, which comes with decker, and a Word file made of it still says Calibri.
    let engine = decker_typeset::Engine::new();
    let files = decker_typeset::Files::none();
    let done = decker_typeset::typeset(&engine, &document, &files, &decker_typeset::Options::default());
    let pdf = done.expect("typeset").compiled.pdf("", None).expect("a PDF");
    assert!(String::from_utf8_lossy(&pdf).contains("+Carlito"));
    let missing = decker_typeset::missing_document_fonts(&engine, &files, &document);
    assert!(missing[0].message().contains("\"Carlito\" is used instead"), "{}", missing[0].message());
    let again = crate::docx::write(&decker_doc::Printed::of(&document), std::path::Path::new(".")).expect("written");
    assert_eq!(super::read(&again.bytes).expect("read").document.layout.text.font, "Calibri");
}
