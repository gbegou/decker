//! `word/styles.xml`: the named styles, built from the resolved layout.
//!
//! A style of Word is a set of properties with a name, which paragraphs (or runs) refer
//! to by its id. The defaults of the whole document come first (`w:docDefaults`: the
//! font, the size, the language), then one `<w:style>` per style:
//!
//! ```xml
//! <w:style w:type="paragraph" w:styleId="Heading1">
//!   <w:name w:val="heading 1"/>
//!   <w:basedOn w:val="Normal"/><w:next w:val="Normal"/>
//!   <w:pPr>…</w:pPr><w:rPr><w:b/><w:sz w:val="28"/></w:rPr>
//! </w:style>
//! ```
//!
//! The ids and names of Word's own styles (`Heading1`, `heading 1`, `Title`, `caption`,
//! `Quote`…) are kept, so that Word recognizes them: its outline, its table of contents
//! and its style gallery work on the export as on a document made in Word. A style the
//! document defines itself (a paragraph in a "Key point" style, characters in a
//! "Species" style) becomes a plain style of that name, for the co-author to change.

use decker_doc::{BlockKind, Document, ENCLOSURES, LETTER_PARTS, PLACE_DATE, RECIPIENT, SENDER, SIGNATURE};
use decker_layout::HEADING_LEVELS;
use decker_text::{InlineKind, Text};

use super::captions::{caption_style, justified};
use super::markup::{half_points, style_id, twips, xml, HEAD, NAMESPACES};
use super::Writer;
use crate::languages::{office, NO_PROOFING};

/// The styles a document defines itself, by their names.
#[derive(Debug, Clone, Default)]
pub(super) struct OwnStyles {
    /// The paragraph styles, each once, in the order met.
    paragraphs: Vec<String>,
    /// The character styles, each once, in the order met.
    characters: Vec<String>,
}

impl OwnStyles {
    /// The styles a document uses of its own.
    pub(super) fn of(document: &Document) -> OwnStyles {
        let mut own = OwnStyles::default();
        for block in document.blocks() {
            if let BlockKind::Styled(styled) = &block.kind {
                if !own.paragraphs.contains(&styled.style) {
                    own.paragraphs.push(styled.style.clone());
                }
            }
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text(&part) {
                    own.characters_of(text);
                }
            }
        }
        own
    }

    /// Adds the character styles of a text, notes included.
    fn characters_of(&mut self, text: &Text) {
        for inline in text.inlines() {
            match &inline.kind {
                InlineKind::Run(run) => {
                    if let Some(name) = &run.style.named {
                        if !self.characters.contains(name) {
                            self.characters.push(name.clone());
                        }
                    }
                }
                InlineKind::Note(note) => self.characters_of(&note.content),
                _ => {}
            }
        }
    }

    /// The id of a character style in Word: that of its name, with `Char` after it when a
    /// paragraph style has the same, since one id names one style.
    pub(super) fn character_id(&self, name: &str) -> String {
        let id = style_id(name);
        if self.paragraphs.iter().any(|paragraph| style_id(paragraph) == id) {
            format!("{id}Char")
        } else {
            id
        }
    }
}

/// The style sheet being written.
struct Sheet {
    /// The XML written so far.
    out: String,
}

impl Sheet {
    /// Adds a paragraph style: its id, its name, the style it is based on, the style of
    /// the paragraph after it, and its paragraph and run properties.
    fn paragraph(&mut self, id: &str, name: &str, next: &str, paragraph: &str, run: &str) {
        let default = if id == "Normal" { " w:default=\"1\"" } else { "" };
        let based = if id == "Normal" { String::new() } else { String::from("<w:basedOn w:val=\"Normal\"/>") };
        let next = if next.is_empty() { String::new() } else { format!("<w:next w:val=\"{next}\"/>") };
        let paragraph = if paragraph.is_empty() { String::new() } else { format!("<w:pPr>{paragraph}</w:pPr>") };
        let run = if run.is_empty() { String::new() } else { format!("<w:rPr>{run}</w:rPr>") };
        self.out.push_str(&format!(
            "<w:style w:type=\"paragraph\"{default} w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{based}{next}\
             <w:qFormat/>{paragraph}{run}</w:style>"
        ));
    }

    /// Adds a character style.
    fn character(&mut self, id: &str, name: &str, run: &str) {
        self.out.push_str(&format!(
            "<w:style w:type=\"character\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:rPr>{run}</w:rPr></w:style>"
        ));
    }
}

/// The properties that name a font for every kind of script.
fn fonts(font: &str) -> String {
    let font = xml(font);
    format!("<w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\" w:eastAsia=\"{font}\"/>")
}

/// Centered, without the indent of the first line.
const CENTRED: &str = "<w:ind w:firstLine=\"0\"/><w:jc w:val=\"center\"/>";

impl Writer<'_> {
    /// `word/styles.xml`.
    pub(super) fn styles_part(&self) -> String {
        let text = &self.layout.text;
        let size = text.size;
        let font = text.fonts.first().map_or("Cambria", String::as_str);
        let language = office(&self.document.meta.language)
            .map(|language| format!("<w:lang w:val=\"{language}\"/>"))
            .unwrap_or_default();
        // A document with no language to check has Word skip its proofing altogether.
        let no_proofing = if self.document.meta.language == NO_PROOFING { "<w:noProof/>" } else { "" };
        // The distance between two lines, as Typst sets them: the leading is the space
        // between them, a line itself being about two thirds of the size.
        let pitch = (0.67 + text.leading) * size;
        let mut sheet = Sheet {
            out: format!(
                "{HEAD}<w:styles {NAMESPACES}><w:docDefaults><w:rPrDefault><w:rPr>{}{no_proofing}<w:sz w:val=\"{}\"/>\
                 <w:szCs w:val=\"{}\"/>{language}</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>\
                 <w:spacing w:after=\"0\" w:line=\"{}\" w:lineRule=\"atLeast\"/></w:pPr></w:pPrDefault>\
                 </w:docDefaults>",
                fonts(font),
                half_points(size),
                half_points(size),
                twips(pitch)
            ),
        };
        self.text_styles(&mut sheet);
        self.heading_styles(&mut sheet);
        self.float_styles(&mut sheet);
        self.other_styles(&mut sheet);
        if self.layout.page.letter {
            let (before, after) = (twips(1.5 * size), twips(2.0 * size));
            sheet.out.push_str(&format!(
                "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"Subject\"><w:name w:val=\"Subject\"/>\
                 <w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:spacing w:before=\"{before}\" \
                 w:after=\"{after}\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>"
            ));
        }
        for name in &self.own.paragraphs {
            let id = style_id(name);
            let properties = self.letter_style(name, size);
            sheet.out.push_str(&format!(
                "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{id}\"><w:name w:val=\"{}\"/>\
                 <w:basedOn w:val=\"Normal\"/><w:qFormat/>{properties}</w:style>",
                xml(name)
            ));
        }
        for name in &self.own.characters {
            sheet.out.push_str(&format!(
                "<w:style w:type=\"character\" w:customStyle=\"1\" w:styleId=\"{}\"><w:name w:val=\"{}\"/>\
                 <w:qFormat/></w:style>",
                self.own.character_id(name),
                xml(name)
            ));
        }
        sheet.out.push_str("</w:styles>");
        sheet.out
    }

    /// The look of a part of a letter, as on the pages; empty for any other style.
    fn letter_style(&self, name: &str, size: f64) -> String {
        if !self.layout.page.letter || !LETTER_PARTS.contains(&name) {
            return String::new();
        }
        let before = match name {
            SENDER => 0.0,
            // Room to sign.
            SIGNATURE => 4.5,
            _ => 2.0,
        };
        let on_the_right = self.layout.words.letter.at_right && [RECIPIENT, PLACE_DATE, SIGNATURE].contains(&name);
        let left = if on_the_right { self.layout.page.text_width / 2.0 } else { 0.0 };
        let run = if name == ENCLOSURES {
            format!("<w:rPr><w:sz w:val=\"{}\"/></w:rPr>", half_points(0.9 * size))
        } else {
            String::new()
        };
        format!(
            "<w:pPr><w:spacing w:before=\"{}\" w:after=\"{}\"/><w:ind w:left=\"{}\" w:firstLine=\"0\"/>\
             <w:contextualSpacing/><w:jc w:val=\"left\"/></w:pPr>{run}",
            twips(before * size),
            twips(2.0 * size),
            twips(left)
        )
    }

    /// The styles of the running text and of the title block.
    fn text_styles(&self, sheet: &mut Sheet) {
        let text = &self.layout.text;
        let size = text.size;
        let after = twips(text.paragraph_spacing * size);
        let indent =
            if text.indent > 0.0 { format!("<w:ind w:firstLine=\"{}\"/>", twips(text.indent)) } else { String::new() };
        let justify = if text.justify { "<w:jc w:val=\"both\"/>" } else { "" };
        sheet.paragraph("Normal", "Normal", "", &format!("<w:spacing w:after=\"{after}\"/>{indent}{justify}"), "");
        let spaced = |after: f64| format!("<w:spacing w:before=\"0\" w:after=\"{}\"/>{CENTRED}", twips(after));
        let bigger = |times: f64| format!("<w:sz w:val=\"{}\"/>", half_points(times * size));
        sheet.paragraph("Title", "Title", "Normal", &spaced(size), &format!("<w:b/>{}", bigger(1.6)));
        sheet.paragraph("Author", "Author", "Normal", &spaced(0.6 * size), "");
        sheet.paragraph("Affiliation", "Affiliation", "Normal", &spaced(0.0), &bigger(0.9));
        sheet.paragraph("Date", "Date", "Normal", &spaced(0.8 * size), "");
        let abstract_indent = twips(2.0 * size);
        sheet.paragraph(
            "Abstract",
            "Abstract",
            "Normal",
            &format!(
                "<w:spacing w:before=\"{}\" w:after=\"{}\"/>\
                 <w:ind w:left=\"{abstract_indent}\" w:right=\"{abstract_indent}\" w:firstLine=\"0\"/>",
                twips(0.6 * size),
                twips(0.6 * size)
            ),
            &bigger(0.95),
        );
        // Word's own name for a quotation: indented on both sides.
        sheet.paragraph("Quote", "Quote", "Normal", "<w:ind w:left=\"720\" w:right=\"720\" w:firstLine=\"0\"/>", "");
        sheet.paragraph("Theorem", "Theorem", "Normal", "<w:ind w:firstLine=\"0\"/>", "<w:i/>");
        sheet.paragraph("Definition", "Definition", "Normal", "<w:ind w:firstLine=\"0\"/>", "");
        sheet.paragraph("Proof", "Proof", "Normal", "<w:ind w:firstLine=\"0\"/>", "");
        sheet.paragraph(
            "ListParagraph",
            "List Paragraph",
            "",
            &format!("<w:spacing w:after=\"{}\"/><w:ind w:firstLine=\"0\"/><w:contextualSpacing/>", twips(0.3 * size)),
            "",
        );
    }

    /// The headings of each level, numbered by Word when the layout numbers them.
    fn heading_styles(&self, sheet: &mut Sheet) {
        let headings = &self.layout.headings;
        let font = headings.fonts.first().map(|font| fonts(font)).unwrap_or_default();
        let bold = if headings.bold { "<w:b/>" } else { "" };
        // Chapters start a page, and so do the lists. Printed on both sides they start a section,
        // which says on which side (`sections.rs`).
        let new_page = if headings.chapters && !self.chapters_on_the_right() { "<w:pageBreakBefore/>" } else { "" };
        // The title of a chapter is alone at the top of its page: the text starts further down, as
        // on decker's pages (`decker.typ`).
        let below = |level: usize| headings.below * if headings.chapters && level == 1 { 3.0 } else { 1.0 };
        for level in 1..=HEADING_LEVELS {
            let mut properties = String::from("<w:keepNext/><w:keepLines/>");
            if level == 1 {
                properties.push_str(new_page);
            }
            if headings.numbering.is_some() {
                properties.push_str(&format!(
                    "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{}\"/></w:numPr>",
                    level - 1,
                    super::numbering::HEADINGS
                ));
            }
            properties.push_str(&format!(
                "<w:spacing w:before=\"{}\" w:after=\"{}\"/><w:ind w:left=\"0\" w:firstLine=\"0\"/>\
                 <w:jc w:val=\"left\"/><w:outlineLvl w:val=\"{}\"/>",
                twips(headings.above),
                twips(below(level)),
                level - 1
            ));
            let run = format!("{font}{bold}<w:sz w:val=\"{}\"/>", half_points(headings.sizes[level - 1]));
            sheet.paragraph(&format!("Heading{level}"), &format!("heading {level}"), "Normal", &properties, &run);
        }
        let run = format!("{font}{bold}<w:sz w:val=\"{}\"/>", half_points(headings.sizes[0]));
        let spacing = format!(
            "<w:keepNext/>{new_page}<w:spacing w:before=\"{}\" w:after=\"{}\"/><w:ind w:firstLine=\"0\"/>",
            twips(headings.above),
            twips(below(1))
        );
        sheet.paragraph("TOCHeading", "TOC Heading", "Normal", &spacing, &run);
    }

    /// Equations, figures, their captions and the credits of their pictures.
    fn float_styles(&self, sheet: &mut Sheet) {
        let size = self.layout.text.size;
        let around = |before: f64, after: f64| {
            format!("<w:spacing w:before=\"{}\" w:after=\"{}\"/>{CENTRED}", twips(before), twips(after))
        };
        sheet.paragraph("Equation", "Equation", "Normal", &around(0.5 * size, 0.5 * size), "");
        sheet.paragraph("Figure", "Figure", "Caption", &format!("<w:keepNext/>{}", around(size, 0.4 * size)), "");
        let captions = &self.layout.captions;
        let sized = |share: f64| match half_points(share * size) {
            same if same == half_points(size) => String::new(),
            other => format!("<w:sz w:val=\"{other}\"/>"),
        };
        let lines = around(0.4 * size, size).replace("<w:jc w:val=\"center\"/>", justified(captions.align));
        sheet.paragraph("Caption", "caption", "Normal", &lines, &sized(captions.size));
        for (id, name, share) in
            ["figure", "table", "listing"].iter().filter_map(|key| caption_style(&self.layout, key))
        {
            let own = format!("<w:sz w:val=\"{}\"/>", half_points(share * size));
            sheet.paragraph(id, name, "Normal", &lines, &own);
        }
        let panel = format!("<w:sz w:val=\"{}\"/>", half_points(self.layout.caption("panel").size * size));
        sheet.paragraph("PanelCaption", "Panel Caption", "Caption", "", &panel);
        let small = format!("<w:sz w:val=\"{}\"/>", half_points(0.85 * size));
        // On the right, as on decker's pages: it is not read as a part of the caption.
        let credit = format!("<w:keepNext/>{}", around(0.0, 0.4 * size)).replace("\"center\"", "\"right\"");
        sheet.paragraph("PictureCredit", "Picture Credit", "Caption", &credit, &small);
        let credits = "<w:spacing w:after=\"60\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>";
        sheet.paragraph("PictureCredits", "Picture Credits", "Normal", credits, "");
    }

    /// Code, notes, tables, contents, running heads, and the character styles.
    fn other_styles(&self, sheet: &mut Sheet) {
        let size = self.layout.text.size;
        let small = format!("<w:sz w:val=\"{}\"/>", half_points(0.85 * size));
        sheet.paragraph(
            "SourceCode",
            "Source Code",
            "",
            "<w:keepNext/><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F6F6F6\"/>\
             <w:spacing w:before=\"0\" w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>\
             <w:jc w:val=\"left\"/>",
            &format!("{}<w:noProof/>{small}", fonts("Consolas")),
        );
        let table = "<w:spacing w:before=\"40\" w:after=\"40\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>";
        sheet.paragraph("TableText", "Table Text", "", table, "");
        let note = "<w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"0\"/>\
                    <w:jc w:val=\"left\"/>";
        sheet.paragraph("FootnoteText", "footnote text", "", note, &small);
        sheet.paragraph("EndnoteText", "endnote text", "", note, &small);
        sheet.paragraph("CommentText", "annotation text", "", note, "<w:sz w:val=\"20\"/>");
        let hanging = twips(2.4 * size);
        sheet.paragraph(
            "Bibliography",
            "Bibliography",
            "",
            &format!(
                "<w:tabs><w:tab w:val=\"left\" w:pos=\"{hanging}\"/></w:tabs><w:spacing w:after=\"{}\"/>\
                 <w:ind w:left=\"{hanging}\" w:hanging=\"{hanging}\"/><w:jc w:val=\"left\"/>",
                twips(0.4 * size)
            ),
            "",
        );
        let width = twips(self.layout.page.text_width);
        let leader = format!("<w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"{width}\"/></w:tabs>");
        for level in 1..=3usize {
            let indent = twips(1.5 * size * (level - 1) as f64);
            let properties =
                format!("{leader}<w:spacing w:after=\"60\"/><w:ind w:left=\"{indent}\" w:firstLine=\"0\"/>");
            sheet.paragraph(&format!("TOC{level}"), &format!("toc {level}"), "Normal", &properties, "");
        }
        let figures = format!("{leader}<w:spacing w:after=\"60\"/><w:ind w:firstLine=\"0\"/>");
        sheet.paragraph("TableofFigures", "table of figures", "Normal", &figures, "");
        let tabs = format!(
            "<w:tabs><w:tab w:val=\"center\" w:pos=\"{}\"/><w:tab w:val=\"right\" w:pos=\"{width}\"/></w:tabs>\
             <w:spacing w:after=\"0\"/><w:ind w:firstLine=\"0\"/><w:jc w:val=\"left\"/>",
            width / 2
        );
        let rule = "<w:pBdr><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"3\" w:color=\"auto\"/></w:pBdr>";
        let rule = if self.layout.header_rule { rule } else { "" };
        let italic = if self.layout.header_italic { "<w:i/>" } else { "" };
        // The line comes before the tabs in the order of Word's schema.
        sheet.paragraph("Header", "header", "", &format!("{rule}{tabs}"), italic);
        sheet.paragraph("Footer", "footer", "", &tabs, "");
        sheet.character("Hyperlink", "Hyperlink", "<w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/>");
        sheet.character("VerbatimChar", "Verbatim Char", &format!("{}<w:noProof/>", fonts("Consolas")));
        sheet.character("FootnoteReference", "footnote reference", "<w:vertAlign w:val=\"superscript\"/>");
        sheet.character("EndnoteReference", "endnote reference", "<w:vertAlign w:val=\"superscript\"/>");
        sheet.character("CommentReference", "annotation reference", "<w:sz w:val=\"16\"/>");
    }
}
