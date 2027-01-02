//! Tests of the Word export of the blocks: styles, headings, lists, formulas, figures,
//! tables, numbers and references, citations, the title block and the page.

use super::tests::{body, exported, folder, part, parts, read, PAPER};
use decker_doc::Printed;

#[test]
fn characters_keep_their_styles() {
    let text = "Deep **water**, *sand*, ~~old~~, x^2^, H~2~O, `f(x)`, [low]{.smallcaps}, [red]{color=\"#c00000\"}, \
                [lit]{highlight=\"#ffff00\"}, [under]{.underline} and [a link](https://typst.app).\n";
    let document = body(text);
    assert!(document.contains("<w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">water</w:t></w:r>"), "{document}");
    assert!(document.contains("<w:rPr><w:i/></w:rPr><w:t xml:space=\"preserve\">sand</w:t>"), "{document}");
    assert!(document.contains("<w:rPr><w:strike/></w:rPr>"), "{document}");
    let raised = "<w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:t xml:space=\"preserve\">2</w:t>";
    assert!(document.contains(raised), "{document}");
    assert!(document.contains("<w:rPr><w:vertAlign w:val=\"subscript\"/></w:rPr>"), "{document}");
    assert!(
        document.contains("<w:rPr><w:rStyle w:val=\"VerbatimChar\"/></w:rPr><w:t xml:space=\"preserve\">f(x)</w:t>")
    );
    assert!(document.contains("<w:smallCaps/>"), "{document}");
    assert!(document.contains("<w:color w:val=\"C00000\"/>"), "{document}");
    assert!(document.contains("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"FFFF00\"/>"), "{document}");
    assert!(document.contains("<w:u w:val=\"single\"/>"), "{document}");
    assert!(document
        .contains("<w:instrText xml:space=\"preserve\"> HYPERLINK &quot;https://typst.app&quot; </w:instrText>"));
    assert!(document.contains("<w:rStyle w:val=\"Hyperlink\"/>"), "{document}");
}

#[test]
fn arabic_names_its_font_after_the_style_of_its_characters() {
    let document = body("[مرحبا](https://typst.app), **معادلات** and `رمز`.\n");
    let font = "<w:rFonts w:cs=\"Noto Naskh Arabic\"/>";
    assert!(document.contains(&format!("<w:rPr><w:rStyle w:val=\"Hyperlink\"/>{font}")), "{document}");
    assert!(document.contains(&format!("<w:rPr>{font}<w:b/></w:rPr>")), "{document}");
    assert_eq!(document.matches(font).count(), 2, "not in code, nor in the other words: {document}");
}

#[test]
fn the_styles_come_from_the_layout() {
    let (_, parts) = exported(
        "+++\n[layout.text]\nfont = \"Garamond\"\nsize = \"12pt\"\n+++\n\n\
         ::: {custom-style=\"Key point\"}\nNote [this]{style=\"Species\"}.\n:::\n",
    );
    let styles = part(&parts, "word/styles.xml");
    assert!(styles.contains("w:ascii=\"Garamond\""), "{styles}");
    assert!(styles.contains("<w:sz w:val=\"24\"/>"), "{styles}");
    for id in
        ["Normal", "Title", "Author", "Abstract", "Heading1", "Heading6", "Caption", "Quote", "SourceCode", "Theorem"]
    {
        assert!(styles.contains(&format!("w:styleId=\"{id}\"")), "{id}");
    }
    assert!(styles.contains("w:styleId=\"Keypoint\"><w:name w:val=\"Key point\"/>"), "{styles}");
    assert!(styles.contains("w:styleId=\"Species\"><w:name w:val=\"Species\"/>"), "{styles}");
    let document = part(&parts, "word/document.xml");
    assert!(document.contains("<w:pStyle w:val=\"Keypoint\"/>"), "{document}");
    assert!(document.contains("<w:rStyle w:val=\"Species\"/>"), "{document}");
}

#[test]
fn headings_are_numbered_by_word_and_appendices_lettered() {
    let (_, parts) = exported(PAPER);
    let document = part(&parts, "word/document.xml");
    assert!(document.contains("<w:pStyle w:val=\"Heading1\"/></w:pPr><w:bookmarkStart"), "{document}");
    assert!(document.contains(
        "<w:pStyle w:val=\"Heading2\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr></w:pPr>"
    ));
    assert!(document.contains("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1000\"/></w:numPr>"), "{document}");
    let numbering = part(&parts, "word/numbering.xml");
    assert!(numbering.contains("<w:pStyle w:val=\"Heading1\"/><w:suff w:val=\"space\"/><w:lvlText w:val=\"%1\"/>"));
    assert!(numbering.contains("<w:numFmt w:val=\"upperLetter\"/>"), "{numbering}");
}

#[test]
fn first_lines_and_captions_follow_the_layout() {
    let layout =
        "+++\nlanguage = \"en\"\n[layout.text]\nindent = \"20pt\"\n[layout.captions]\nstyle = \"small-caps\"\n+++\n\n";
    let document =
        body(&format!("{layout}# Tides\n\nFirst.\n\nSecond.\n\n| a |\n|---|\n| b |\n\n: Depths. {{#tbl:one}}\n"));
    let flat = "<w:p><w:pPr><w:ind w:firstLine=\"0\"/></w:pPr>";
    assert!(document.contains(&format!("{flat}<w:r><w:t xml:space=\"preserve\">First.")), "{document}");
    assert!(!document.contains(&format!("{flat}<w:r><w:t xml:space=\"preserve\">Second.")), "{document}");
    assert!(document.contains("<w:smallCaps/></w:rPr><w:t xml:space=\"preserve\">Table "), "{document}");
}

#[test]
fn lists_are_nested_and_numbered_from_their_start() {
    let document = body("1. One\n    - inner\n2. Two\n\nText.\n\n4. Four\n5. Five\n");
    assert!(document.contains("<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"3\"/></w:numPr>"), "{document}");
    assert!(document.contains("<w:numPr><w:ilvl w:val=\"1\"/><w:numId w:val=\"2\"/></w:numPr>"), "{document}");
    assert!(document.contains("<w:numId w:val=\"4\"/>"), "a list after a paragraph starts again: {document}");
    let (_, parts) = exported("1. One\n\nText.\n\n4. Four\n5. Five\n");
    let numbering = part(&parts, "word/numbering.xml");
    assert!(numbering.contains(
        "<w:num w:numId=\"4\"><w:abstractNumId w:val=\"2\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"4\"/>"
    ));
    assert!(numbering.contains("<w:lvlText w:val=\"%1.\"/>"), "{numbering}");
}

#[test]
fn formulas_are_word_math_and_numbered_equations_have_their_number_at_the_right() {
    let document = body("With $alpha <= 1/2$.\n\n$$ x^2 $$ {#eq:x}\n\n$$ y $$ {.unnumbered}\n\nSee @eq:x.\n");
    assert!(document.contains("<m:oMath><m:r>"), "{document}");
    assert!(document.contains("<m:f>"), "{document}");
    assert!(document.contains("<m:oMathPara><m:oMath><m:sSup>"), "{document}");
    assert!(document.contains("<w:jc w:val=\"right\"/>"), "{document}");
    assert!(document.contains(" SEQ Equation \\* ARABIC "), "{document}");
    assert!(document.contains("Equation\u{a0}("), "{document}");
    assert!(document.contains(" REF _Ref1_eq_x \\h "), "{document}");
    // The unnumbered one is a paragraph of its own, not a table.
    assert_eq!(document.matches("<w:tbl>").count(), 1, "{document}");
}

#[test]
fn a_formula_word_cannot_take_is_its_source_and_reported() {
    let (written, parts) = exported("Here $nothing_known(x)$ stays.\n");
    assert!(part(&parts, "word/document.xml").contains(">nothing_known(x)</w:t>"));
    assert_eq!(written.diagnostics.len(), 1);
    assert_eq!(written.diagnostics[0].code, "docx.formula");
}

#[test]
fn figures_are_pictures_of_their_size_with_a_numbered_caption() {
    let (_, parts) = exported(PAPER);
    let document = part(&parts, "word/document.xml");
    assert!(document.contains("<a:blip r:embed=\"rIdImage1\"/>"), "{document}");
    // The same file is put in the package once.
    assert!(!parts.contains_key("word/media/image2.png"));
    // 60% of the width of the text of A4 with margins of 25 mm: 96 mm.
    assert!(document.contains("<wp:extent cx=\"3456000\""), "{document}");
    assert!(document.contains("w:name=\"_Ref3_fig_tank\"/><w:r><w:t xml:space=\"preserve\">Figure </w:t></w:r>"));
    assert!(document.contains(" SEQ Figure \\* ARABIC "), "{document}");
    assert!(document.contains(">The tank.</w:t>"), "{document}");
    // The panels are a table, lettered.
    assert!(document.contains(">(a)</w:t>") && document.contains(">(b)</w:t>"), "{document}");
}

/// Word draws an SVG from the picture named in the extension of the `blip`, and versions before 2016 the
/// PNG the `blip` itself names. Without the PNG, or with an SVG alone, the picture is a red cross.
#[test]
fn an_svg_goes_with_a_png_of_it() {
    let place = folder();
    let drawing =
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><rect width=\"40\" height=\"20\"/></svg>";
    std::fs::write(place.path().join("figures/plan.svg"), drawing).expect("written");
    let written =
        super::write(&Printed::of(&read("![A drawing.](figures/plan.svg)\n")), place.path()).expect("written");
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    let parts = parts(&written.bytes);
    assert!(parts["word/media/image1.png"].starts_with(b"\x89PNG"));
    assert_eq!(parts["word/media/image1.svg"], drawing.as_bytes());
    let document = part(&parts, "word/document.xml");
    assert!(document.contains("<a:blip r:embed=\"rIdImage1\">") && document.contains(":svgBlip"), "{document}");
    assert!(part(&parts, "[Content_Types].xml").contains("image/svg+xml"));
    assert!(part(&parts, "word/_rels/document.xml.rels").contains("media/image1.svg"));
}

#[test]
fn a_picture_word_cannot_take_is_reported_and_left_as_its_name() {
    let (written, parts) = exported("![A drawing.](figures/plan.svg)\n\n![Lost.](figures/none.png)\n");
    let document = part(&parts, "word/document.xml");
    assert!(document.contains(">[figures/plan.svg]</w:t>"), "{document}");
    assert!(document.contains(">[figures/none.png]</w:t>"), "{document}");
    let codes: Vec<&str> = written.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    assert_eq!(codes, ["docx.picture", "docx.picture"]);
}

#[test]
fn tables_have_their_header_alignment_widths_and_merges() {
    let text = "| A | B | C |\n|---|:-:|--:|\n| 1 | 2 | 3 |\n| 4 | 5 | 6 |\n\n\
                : Merged. {#tab:m spans=\"0,0,1,2 1,2,2,1\"}\n\nSee @tab:m.\n";
    let document = body(text);
    assert!(document.contains("<w:tr><w:trPr><w:tblHeader/></w:trPr>"), "{document}");
    assert!(document.contains("<w:gridSpan w:val=\"2\"/>"), "{document}");
    assert!(document.contains("<w:vMerge w:val=\"restart\"/>") && document.contains("<w:vMerge/>"), "{document}");
    assert!(document.contains("<w:jc w:val=\"right\"/>"), "{document}");
    // The header row has two cells: the merged one, and C.
    let header = &document[document.find("<w:tblHeader/>").unwrap_or(0)..];
    let header = &header[..header.find("</w:tr>").unwrap_or(header.len())];
    assert_eq!(header.matches("<w:tc>").count(), 2, "{header}");
    assert!(document.contains(" SEQ Table \\* ARABIC "), "{document}");
    assert!(document.contains(">Table 1</w:t>"), "the reference shows the number: {document}");
}

#[test]
fn a_table_fits_its_contents_unless_widths_were_set() {
    let text = "| What | Who |\n|---|---|\n| Order the second pump | Ana |\n\n: Actions.\n";
    let document = body(text);
    assert!(document.contains("<w:tblLayout w:type=\"autofit\"/>"), "{document}");
    assert!(document.contains("<w:tcW w:w=\"0\" w:type=\"auto\"/>"), "{document}");
    let widths: Vec<i64> = document
        .split("<w:gridCol w:w=\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"').and_then(|(width, _)| width.parse().ok()))
        .collect();
    assert!(widths.len() == 2 && widths[0] > 2 * widths[1], "{widths:?}");
    // One width is set: that column has it, the other still fits.
    let document = body(&text.replace(": Actions.", ": Actions. {widths=\"50% -\"}"));
    assert!(document.contains("w:type=\"dxa\"/>") && document.contains("w:type=\"auto\"/>"), "{document}");
}

#[test]
fn references_show_the_numbers_worked_out() {
    let document = body(PAPER);
    assert!(document.contains(" REF _Ref3_fig_tank \\h \\* CHARFORMAT "), "{document}");
    assert!(document.contains(">Figure 1</w:t>"), "{document}");
    assert!(document.contains(">Equation\u{a0}(</w:t>"), "{document}");
    assert!(document.contains(">Section\u{a0}</w:t>"), "{document}");
    assert!(document.contains(" REF _Ref6_sec_intro \\r \\h "), "{document}");
    assert!(document.contains(">Theorem </w:t>"), "{document}");
    assert!(document.contains(" SEQ Theorem \\* ARABIC "), "{document}");
}

#[test]
fn each_kind_of_theorem_has_its_own_counter_and_a_remark_none() {
    let document = body("::: {.theorem}\nA.\n:::\n\n::: {.lemma}\nB.\n:::\n\n::: {.remark}\nC.\n:::\n");
    assert!(document.contains(" SEQ Theorem \\* ARABIC ") && document.contains(" SEQ Lemma \\* ARABIC "), "{document}");
    assert!(!document.contains("SEQ Remark") && document.contains(">Remark</w:t>"), "{document}");
}

#[test]
fn a_reference_to_nothing_is_reported() {
    let (written, parts) = exported("+++\n+++\n\nSee @fig:none.\n");
    let codes: Vec<&str> = written.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    // `fig:` says that it's a figure, and not an entry of the bibliography.
    assert_eq!(codes, ["docx.reference"]);
    assert!(part(&parts, "word/document.xml").contains("?fig:none"));
}

#[test]
fn citations_are_numbers_linked_to_the_list_of_entries() {
    let document = body(PAPER);
    assert!(document.contains("w:anchor=\"_Cite1_stokes1847\""), "{document}");
    assert!(document.contains(">[</w:t>"), "{document}");
    assert!(document.contains(">, p. 3</w:t>"), "{document}");
    assert!(document.contains(">Airy [</w:t>"), "a citation in the sentence names the author: {document}");
    assert!(document.contains("<w:pStyle w:val=\"Bibliography\"/>"), "{document}");
    assert!(document.contains(">References</w:t>"), "{document}");
    assert!(document.contains(">G. G. Stokes, “"), "{document}");
    assert!(document.contains("<w:rPr><w:i/></w:rPr><w:t xml:space=\"preserve\">Trans. Camb. Phil. Soc.</w:t>"));
}

#[test]
fn an_author_year_style_cites_by_author_and_year() {
    // The layout table goes before the `[[authors]]` tables, which close the plain keys.
    let text = PAPER.replacen("[[authors]]", "[layout.citations]\nstyle = \"apa\"\n\n[[authors]]", 1);
    let document = body(&text);
    assert!(document.contains(">Stokes, 1847</w:t>"), "{document}");
    assert!(document.contains(">Airy (</w:t>"), "{document}");
}

#[test]
fn the_title_block_has_its_styles() {
    let document = body(PAPER);
    assert!(document.contains("<w:pStyle w:val=\"Title\"/></w:pPr><w:r><w:t xml:space=\"preserve\">Waves in a </w:t>"));
    assert!(document.contains("<w:pStyle w:val=\"Author\"/>"), "{document}");
    assert!(document.contains(">1,2,*</w:t>"), "{document}");
    assert!(document.contains(">University of Brest</w:t>"), "{document}");
    assert!(document.contains(">ana@example.org</w:t>"), "{document}");
    assert!(document.contains(">Abstract. </w:t>"), "{document}");
    assert!(document.contains(">waves, tanks</w:t>"), "{document}");
}

#[test]
fn code_quotes_theorems_and_page_breaks_have_their_word_form() {
    let document = body(PAPER);
    assert!(document.contains(
        "<w:pStyle w:val=\"SourceCode\"/></w:pPr><w:r><w:t xml:space=\"preserve\">print(&quot;tide&quot;)</w:t>"
    ));
    assert!(document.contains(" SEQ Listing \\* ARABIC "), "{document}");
    assert!(
        document.contains("<w:pStyle w:val=\"Quote\"/></w:pPr><w:r><w:t xml:space=\"preserve\">The sea is wide.</w:t>")
    );
    assert!(
        document.contains("<w:pStyle w:val=\"Theorem\"/></w:pPr><w:r><w:t xml:space=\"preserve\">They break.</w:t>")
    );
    assert!(document.contains(">Proof</w:t>") && document.contains("\u{220e}"), "{document}");
    assert!(body("One.\n\n\\newpage\n\nTwo.\n").contains("<w:br w:type=\"page\"/>"));
}

#[test]
fn the_page_and_its_sections_follow_the_layout() {
    let text = "+++\n[layout]\nbase = \"Two-column article\"\n+++\n\nText.\n\n![Wide.](figures/tank.png){.wide}\n\n\
                | a |\n|---|\n| b |\n\n: Turned. {.landscape}\n\nEnd.\n";
    let document = body(text);
    assert!(document.contains("<w:pgSz w:w=\"11906\" w:h=\"16838\"/>"), "{document}");
    assert!(document.contains("<w:cols w:num=\"2\""), "{document}");
    assert!(document.contains("w:orient=\"landscape\""), "{document}");
    assert!(document.contains("<w:type w:val=\"continuous\"/>"), "{document}");
    assert!(document.matches("<w:sectPr>").count() >= 4, "{document}");
}

#[test]
fn chapters_printed_on_both_sides_start_sections_on_the_right() {
    let layout = "[layout.headings]\nchapters = true\n[layout.page]\ntitle_page = true\n";
    let text = |sides: &str| {
        format!("+++\ntitle = \"T\"\n{layout}{sides}+++\n\n::: {{.contents}}\n:::\n\n# One\n\nA.\n\n# Two\n\nB.\n")
    };
    let (_, both) = exported(&text("two_sided = true\n"));
    let document = part(&both, "word/document.xml");
    // The contents and the two chapters; the title is in a section before them.
    assert_eq!(document.matches("<w:type w:val=\"oddPage\"/>").count(), 3, "{document}");
    assert!(!document.contains("<w:br w:type=\"page\"/>"), "{document}");
    assert!(!part(&both, "word/styles.xml").contains("pageBreakBefore"));
    // On one side the styles start the pages.
    let (_, one) = exported(&text(""));
    assert!(!part(&one, "word/document.xml").contains("oddPage"));
    assert_eq!(part(&one, "word/styles.xml").matches("<w:pageBreakBefore/>").count(), 2);
}

#[test]
fn a_chapter_has_no_running_head_on_its_first_page() {
    let head = "[layout.running.header]\nleft = \"In\"\n";
    let text = |sides: &str| {
        format!(
            "+++\ntitle = \"T\"\n[layout.headings]\nchapters = true\n{sides}{head}+++\n\nIntro.\n\n# One\n\nA.\n\n\
             | a |\n|---|\n| b |\n\n: Turned. {{.landscape}}\n\nMore.\n\n# Two\n\nB.\n"
        )
    };
    for sides in ["", "[layout.page]\ntwo_sided = true\n"] {
        let (_, parts) = exported(&text(sides));
        let document = part(&parts, "word/document.xml");
        // The title and what follows it, chapter one, the table turned, what follows it, chapter two.
        let opens: Vec<bool> =
            document.split("<w:sectPr>").skip(1).map(|section| section.contains("<w:titlePg/>")).collect();
        assert_eq!(opens, [true, true, false, false, true], "{document}");
        // The foot is on every page, the first of a chapter too.
        assert_eq!(document.matches("<w:footerReference w:type=\"first\"").count(), 3, "{document}");
        assert!(!document.contains("<w:headerReference w:type=\"first\""), "{document}");
    }
}

#[test]
fn the_notes_of_the_end_are_printed_by_the_section_before_the_entries() {
    let header = "+++\nbibliography = [\"references.bib\"]\n[layout.notes]\nendnotes = true\n+++\n\n";
    let (_, parts) = exported(&format!(
        "{header}One^[A note.] [@airy1845].\n\n| a |\n|---|\n| b |\n\n: T. {{.landscape}}\n\nEnd.\n"
    ));
    let document = part(&parts, "word/document.xml");
    let sections: Vec<&str> = document.split("<w:sectPr>").skip(1).collect();
    let held: Vec<bool> = sections.iter().map(|section| section.contains("<w:noEndnote/>")).collect();
    // Before the table turned, the table, the end of the text, the entries.
    assert_eq!(held, [true, true, false, false], "{document}");
    assert!(sections[2].contains(">References</w:t>"), "{document}");
    // The title stands last before the notes.
    assert!(sections[1].contains(">Notes</w:t>") && document.matches(">Notes</w:t>").count() == 1, "{document}");
    assert!(part(&parts, "word/settings.xml").contains("<w:endnotePr><w:pos w:val=\"sectEnd\"/>"));
}

#[test]
fn notes_without_a_bibliography_have_their_title_at_the_end_and_come_back_without_it() {
    let text = "+++\n[layout.notes]\nendnotes = true\n+++\n\nOne^[A note.].\n";
    let (written, parts) = exported(text);
    assert!(part(&parts, "word/document.xml").contains(">Notes</w:t>"));
    let none = body(&text.replace("^[A note.]", ""));
    assert!(!none.contains(">Notes</w:t>"), "{none}");
    let back = crate::from_docx::read(&written.bytes).expect("read back").document;
    assert!(back.blocks().iter().all(|block| !matches!(block.kind, decker_doc::BlockKind::Heading(_))));
}

#[test]
fn the_heads_of_the_pages_on_the_left_are_mirrored() {
    let heads = "[layout.running.header]\nleft = \"In\"\nright = \"Out\"\n";
    let text = |sides: &str| format!("+++\ntitle = \"T\"\n{heads}{sides}+++\n\nText.\n");
    let (_, both) = exported(&text("[layout.page]\ntwo_sided = true\n"));
    let order = |name: &str| {
        let head = part(&both, name);
        head.find(">In<").expect("the left") < head.find(">Out<").expect("the right")
    };
    assert!(order("word/header1.xml") && !order("word/header2.xml"));
    let document = part(&both, "word/document.xml");
    for reference in ["w:type=\"even\" r:id=\"rIdHeaderEven\"", "w:type=\"even\" r:id=\"rIdFooterEven\""] {
        assert!(document.contains(reference), "{document}");
    }
    assert!(part(&both, "word/settings.xml").contains("<w:evenAndOddHeaders/>"));
    let (_, one) = exported(&text(""));
    assert!(!one.iter().any(|(name, _)| name == "word/header2.xml"));
    assert!(!part(&one, "word/document.xml").contains("w:type=\"even\""));
}

#[test]
fn a_table_of_contents_is_a_field_word_fills() {
    let (_, parts) = exported("::: {.contents}\n:::\n\n# One\n\n## Two\n");
    let document = part(&parts, "word/document.xml");
    assert!(document.contains(" TOC \\o &quot;1-3&quot; \\h \\z \\u "), "{document}");
    assert!(document.contains("<w:pStyle w:val=\"TOC2\"/>"), "{document}");
    // Each entry has a tab and its page, read from the bookmark of its heading.
    let places: Vec<&str> = document.split("w:name=\"_Toc").skip(1).filter_map(|rest| rest.split('"').next()).collect();
    assert_eq!(places.len(), 2, "{document}");
    for place in places {
        assert!(document.contains(&format!("<w:hyperlink w:anchor=\"_Toc{place}\"")), "{document}");
        assert!(document.contains(&format!(" PAGEREF _Toc{place} \\h ")), "{document}");
    }
    assert!(part(&parts, "word/settings.xml").contains("<w:updateFields w:val=\"true\"/>"));
}

#[test]
fn the_journals_of_roman_numerals_have_their_headings_and_captions_as_printed() {
    let paper = "+++\n[layout]\nbase = \"IEEE journal\"\n[layout.headings]\nnumbering = \"I.A.1)a)\"\n\
                 own_number_only = true\n[layout.numbering]\nroman_tables = true\n+++\n\n# One\n\n## Two {#sec:b}\n\n\
                 | a |\n|---|\n| b |\n\n: T. {#tab:t}\n\nSee @sec:b and @tab:t.\n\n# Extra {.appendix}\n\n## More {#sec:m}\n\nSee @sec:m.\n";
    let (_, parts) = exported(paper);
    let numbering = part(&parts, "word/numbering.xml");
    for (level, text) in ["%1.", "%2.", "%3)", "%4)"].iter().enumerate() {
        let tied =
            format!("<w:pStyle w:val=\"Heading{}\"/><w:suff w:val=\"space\"/><w:lvlText w:val=\"{text}\"/>", level + 1);
        assert!(numbering.contains(&tied), "{numbering}");
    }
    let document = part(&parts, "word/document.xml");
    assert!(document.contains("<w:rPr><w:caps/></w:rPr><w:t xml:space=\"preserve\">Table </w:t>"), "{document}");
    assert!(document.contains(" SEQ Table \\* ROMAN "), "{document}");
    assert!(document.contains(">Table I<"), "the reference is in small letters: {document}");
    assert!(document.contains(">I.A<"), "a reference names the section too: {document}");
    assert!(document.contains(">A.1<"), "the appendices are numbered as they print: {document}");
}

#[test]
fn pages_before_the_first_numbered_section_have_roman_numbers() {
    let text = "+++\ntitle = \"T\"\n[layout.numbering]\nroman_front_matter = true\n+++\n\n\
                # Preface {.unnumbered}\n\nBefore.\n\n# First\n\nText.\n";
    let document = body(text);
    let front = document.find("<w:pgNumType w:fmt=\"lowerRoman\"/>").expect("a front matter");
    let main = document.find("<w:pgNumType w:start=\"1\"/>").expect("a main matter");
    assert!(document.find("Before.").expect("written") < front && front < document.find("First").expect("written"));
    assert!(front < main);
    // Without a numbered section there is no front matter.
    let plain = body("+++\n[layout.numbering]\nroman_front_matter = true\n+++\n\nText.\n");
    assert!(!plain.contains("pgNumType"), "{plain}");
}

#[test]
fn a_chapter_says_its_word_once_where_it_starts_and_where_it_is_cited() {
    let text = "+++\n[layout.headings]\nchapters = true\n+++\n\nSee @sec:one.\n\n# One {#sec:one}\n\n\
                # Tables {#sec:tables .appendix}\n\nAnd @sec:tables.\n";
    let (written, parts) = exported(text);
    let numbering = part(&parts, "word/numbering.xml");
    assert!(numbering.contains("w:val=\"Chapter %1\"") && numbering.contains("w:val=\"Appendix %1\""), "{numbering}");
    // Word puts the number with its word in the place of the field.
    let document = part(&parts, "word/document.xml");
    assert_eq!(document.matches(">Chapter\u{a0}1</w:t>").count(), 1, "{document}");
    assert!(!document.contains(">Chapter\u{a0}</w:t>"), "{document}");
    let back = crate::from_docx::read(&written.bytes).expect("read back").document;
    let back = decker_doc::format::write(&back).expect("written");
    assert!(back.contains("See @sec:one.") && back.contains("And @sec:tables."), "{back}");
}

#[test]
fn the_heads_have_the_date_the_headings_their_look_and_a_side_of_their_own() {
    let (_, parts) = exported(
        "+++\ntitle = \"T\"\ndate = \"May 2026\"\n[layout.page]\ntwo_sided = true\n[layout.headings]\nchapters = true\n\
         [layout.running]\nheader_italic = true\nheader_rule = true\nheader = { left = \"{section} {date}\" }\n\
         left_header = { right = \"{numbered chapter}\" }\n+++\n\n# One\n\nA.\n",
    );
    let (right, left) = (part(&parts, "word/header1.xml"), part(&parts, "word/header2.xml"));
    assert!(right.contains(" STYLEREF \"heading 2\" ") || right.contains("STYLEREF &quot;heading 2&quot;"), "{right}");
    assert!(right.contains("May 2026") && !right.contains("heading 1"), "{right}");
    assert!(left.contains("\\n") && left.matches("heading 1").count() == 2, "{left}");
    let styles = part(&parts, "word/styles.xml");
    let header = styles.split("w:styleId=\"Header\"").nth(1).expect("the style").split("</w:style>").next();
    assert!(header.is_some_and(|style| style.contains("<w:pBdr>") && style.contains("<w:i/>")), "{header:?}");
}

#[test]
fn the_first_chapter_after_the_roman_pages_has_no_running_head_and_starts_at_one() {
    let (_, parts) = exported(
        "+++\ntitle = \"T\"\n[layout.numbering]\nroman_front_matter = true\n[layout.headings]\nchapters = true\n\
         [layout.running.header]\nleft = \"In\"\n+++\n\nIntro.\n\n# One\n\nA.\n\n# Two\n\nB.\n",
    );
    let document = part(&parts, "word/document.xml");
    let sections: Vec<&str> = document.split("<w:sectPr>").skip(1).collect();
    let numbers = ["<w:pgNumType w:fmt=\"lowerRoman\"/>", "<w:pgNumType w:start=\"1\"/>", "<w:cols"];
    assert_eq!(sections.len(), 3, "{document}");
    for (section, numbers) in sections.iter().zip(numbers) {
        assert!(section.contains("<w:titlePg/>") && section.contains(numbers), "{section}");
    }
    assert!(!sections[2].contains("pgNumType"), "{document}");
}

#[test]
fn the_first_page_has_the_running_head_when_asked() {
    let opens = |asked: &str| {
        let text = format!("+++\ntitle = \"T\"\n[layout.running]\nheader.left = \"Midterm\"\n{asked}+++\n\nA.\n");
        part(&exported(&text).1, "word/document.xml").contains("<w:titlePg/>")
    };
    assert_eq!((opens(""), opens("first_page_header = true\n")), (true, false));
}

#[test]
fn a_french_sentence_says_its_references_with_small_letters() {
    let text = "+++\nlanguage = \"fr\"\n+++\n\n# Cuve {#sec:a}\n\nDans la @sec:a, la @eq:b et de @eq:b. @eq:b suit, cf. @tab:c.\n\n\
                $$ a = b $$ {#eq:b}\n\n| A |\n|---|\n| 1 |\n\n: Un. {#tab:c}\n";
    let document = body(text);
    // The words alone, without the codes of the fields.
    let words: String =
        document.split("<w:t ").skip(1).filter_map(|run| run.split_once('>')?.1.split('<').next()).collect();
    let words = words.replace('\u{a0}', " ");
    assert!(
        words.contains("Dans la section 1, l’équation (1) et de l’équation (1). Équation (1) suit, cf. tableau 1."),
        "{words}"
    );
    assert!(words.contains("Tableau 1 – Un."), "{words}");
    // The word is text and only the number is a field: no program puts the capital of the caption back.
    assert!(document.contains(" REF _RefN") && !document.contains("Lower"), "{document}");
}

#[test]
fn quotation_marks_are_those_that_decker_prints() {
    let document = body(
        "+++\nlanguage = \"de\"\n+++\n\n\"Auto\" und `a = \"b\"`, [\"deep\"]{lang=\"en\"} und [\"l'eau\"]{lang=\"fr\"}.\n",
    );
    for words in ["„Auto“ und ", "a = &quot;b&quot;", "“deep”", "«\u{202f}l’eau\u{202f}»"] {
        assert!(document.contains(words), "{words}: {document}");
    }
}

#[test]
fn a_year_cut_short_keeps_its_apostrophe() {
    let document = body("+++\nlanguage = \"es\"\n+++\n\nLos años '90 y \"hoy\", de '68 a '72.\n");
    assert!(document.contains("Los años ’90 y «hoy», de ’68 a ’72."), "{document}");
}

#[test]
fn listings_and_theorems_are_numbered_as_the_figures() {
    let text = "+++\n[layout.numbering]\nfigures_by_section = true\n+++\n\n# One\n\n# Two\n\n\
                ::: {.lemma}\nB.\n:::\n\n```python\n1\n```\n\n: Code. {#lst:a}\n";
    let document = body(text);
    assert_eq!(document.matches(">2.1<").count(), 2, "{document}");
    assert!(!document.contains("SEQ Listing") && !document.contains("SEQ Lemma"), "{document}");
}

#[test]
fn the_name_of_a_theorem_has_the_marks_of_its_language() {
    let text = "+++\nlanguage = \"de\"\n+++\n\n::: {.theorem name=\"Der 'Satz'\"}\nA.\n:::\n\n\
                ::: {.lemma lang=\"en\" name=\"Stokes' law\"}\nB.\n:::\n";
    let document = body(text);
    assert!(document.contains("(Der ‚Satz‘)"), "{document}");
    assert!(document.contains("(Stokes’ law)"), "{document}");
}
