//! The lists a document prints of itself: its table of contents, its lists of figures,
//! tables and listings, its index, its notations and acronyms, its entries cited.
//!
//! The first ones are Word fields that Word fills when it updates them (`TOC`,
//! `INDEX`); until then they show the entries decker knows, without their pages, and the
//! file asks Word to update its fields when it is opened. The lists of notations and
//! acronyms are tables, written from the notations of the document.

use decker_doc::{BlockKind, Listing};
use decker_science::notations::{flat_name, Translated};

use super::markup::{paragraph, plain_run, style};
use super::Writer;

impl Writer<'_> {
    /// A list the document prints of itself, under its title.
    pub(super) fn listing(&mut self, listing: Listing) -> String {
        let words = self.layout.words;
        match listing {
            Listing::Contents => self.contents(&words.contents, "TOC \\o \"1-3\" \\h \\z \\u", None),
            Listing::Figures => self.contents(&words.figures, "TOC \\h \\z \\c \"Figure\"", Some("Figure")),
            Listing::Tables => self.contents(&words.tables, "TOC \\h \\z \\c \"Table\"", Some("Table")),
            Listing::Codes => self.contents(&words.listings, "TOC \\h \\z \\c \"Listing\"", Some("Listing")),
            Listing::Credits => self.credit_list(),
            Listing::Index => {
                self.update_fields = true;
                let title = paragraph(&style("TOCHeading"), &plain_run("", &words.index));
                let field = self.field("INDEX \\c \"2\" \\h \"A\"", &plain_run("", " "));
                format!("{title}{}", paragraph("", &field))
            }
            Listing::Symbols => self.notation_list(true),
            Listing::Acronyms => self.notation_list(false),
            Listing::Bibliography => self.bibliography(),
        }
    }

    /// The credits of the pictures, a paragraph each, under their title. Word knows no such list: it
    /// is text, in a style of its own by which it is found again.
    fn credit_list(&mut self) -> String {
        let title = paragraph(&style("TOCHeading"), &plain_run("", &self.layout.words.credits));
        let lines = decker_doc::picture_credits(self.document, &self.numbers);
        let line = |line: &decker_doc::Credited| paragraph(&style("PictureCredits"), &self.text(&line.text()));
        let lines: String = lines.iter().map(line).collect();
        format!("{title}{lines}")
    }

    /// A table of contents (`caption` `None`) or a list of captions of one kind: a `TOC`
    /// field under its title, showing the entries without their pages until Word
    /// updates it.
    fn contents(&mut self, title: &str, instruction: &str, caption: Option<&str>) -> String {
        self.update_fields = true;
        let mut entries: Vec<(String, String)> = Vec::new();
        for block in self.document.blocks() {
            match (&block.kind, caption) {
                (BlockKind::Heading(heading), None) if heading.level <= 3 => {
                    let number =
                        self.numbers.blocks.get(&block.id).map(|number| number.text.clone()).unwrap_or_default();
                    let text = crate::words::words(&heading.text);
                    let entry = if number.is_empty() { text } else { format!("{number} {text}") };
                    entries.push((format!("TOC{}", heading.level), entry));
                }
                (BlockKind::Figure(figure), Some("Figure")) => entries.push(self.entry(block.id, &figure.caption)),
                (BlockKind::Table(table), Some("Table")) => entries.push(self.entry(block.id, &table.caption)),
                (BlockKind::Code(code), Some("Listing")) if self.numbers.blocks.contains_key(&block.id) => {
                    entries.push(self.entry(block.id, &code.caption));
                }
                _ => {}
            }
        }
        if entries.is_empty() {
            entries.push((String::from("TOC1"), String::new()));
        }
        let mut out = paragraph(&style("TOCHeading"), &plain_run("", title));
        let begin = self.run("", "<w:fldChar w:fldCharType=\"begin\"/>");
        let code = format!(
            "<w:r><w:instrText xml:space=\"preserve\"> {} </w:instrText></w:r>",
            super::markup::xml(instruction)
        );
        let separate = "<w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>";
        let last = entries.len() - 1;
        // The field starts in the first entry and ends in the last, as Word writes it.
        for (rank, (entry_style, text)) in entries.iter().enumerate() {
            let mut content = if rank == 0 { format!("{begin}{code}{separate}") } else { String::new() };
            content.push_str(&plain_run("", text));
            if rank == last {
                content.push_str("<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>");
            }
            out.push_str(&paragraph(&style(entry_style), &content));
        }
        out
    }

    /// An entry of a list of captions: "Figure 2: the caption".
    fn entry(&self, block: decker_doc::BlockId, caption: &decker_text::Text) -> (String, String) {
        let number = self.numbers.blocks.get(&block);
        let name = number.map(|number| format!("{} {}", number.word, number.text)).unwrap_or_default();
        (String::from("TableofFigures"), format!("{name}: {}", crate::words::words(caption)))
    }

    /// The list of the notations (symbol, what it stands for, units) or of the acronyms
    /// (short and long forms), group by group, under its title: a table without borders.
    fn notation_list(&mut self, notations: bool) -> String {
        let Some(set) = self.notations else {
            self.warn("docx.notations", String::from("The document has no notations: the list was left out."));
            return String::new();
        };
        // The lists are in the document's language, whatever the language of their block.
        let language = set.language_at(None, &self.document.meta.language).to_string();
        let block_language = self.block_language.take();
        let words = self.layout.words;
        let text = |translated: &Translated| {
            translated
                .resolve(&language, set.default_language())
                .map(|rendered| rendered.typst.clone())
                .unwrap_or_default()
        };
        let mut rows = String::new();
        for section in set.list(notations) {
            let heading = section.title.as_ref().map(text).unwrap_or_default();
            if !heading.trim().is_empty() {
                let properties = if section.depth == 0 { "<w:b/>" } else { "<w:i/>" };
                rows.push_str(&format!("<w:tr>{}</w:tr>", cell(&plain_run(properties, heading.trim()), 3)));
            }
            for notation in &section.notations {
                let mut call = flat_name(&notation.name);
                if notation.arguments > 0 {
                    call = format!("{call}({})", vec!["dot.c"; usize::from(notation.arguments)].join(", "));
                }
                let symbol = match self.omml(&call) {
                    Ok(omml) => format!("<m:oMath>{omml}</m:oMath>"),
                    Err(_) => plain_run("", &super::formula::symbol_in(set, &notation.symbol, &language).typst),
                };
                let description = plain_run("", text(&notation.description).trim());
                let units = plain_run("", text(&notation.units).trim());
                rows.push_str(&format!(
                    "<w:tr>{}{}{}</w:tr>",
                    cell(&symbol, 1),
                    cell(&description, 1),
                    cell(&units, 1)
                ));
            }
            for acronym in &section.acronyms {
                let short = plain_run("", text(&acronym.short).trim());
                let long = plain_run("", text(&acronym.long).trim());
                rows.push_str(&format!("<w:tr>{}{}</w:tr>", cell(&short, 1), cell(&long, 2)));
            }
        }
        self.block_language = block_language;
        let title = if notations { &words.symbols } else { &words.acronyms };
        let properties = format!("{}<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>", style("Heading1"));
        let mut out = paragraph(&properties, &plain_run("", title));
        if !rows.is_empty() {
            out.push_str(
                "<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"1400\"/>\
                 <w:gridCol w:w=\"6000\"/><w:gridCol w:w=\"1400\"/></w:tblGrid>",
            );
            out.push_str(&rows);
            out.push_str("</w:tbl>");
        }
        out
    }
}

/// A cell of a list of notations, spanning `span` columns.
fn cell(content: &str, span: usize) -> String {
    let span = if span > 1 { format!("<w:gridSpan w:val=\"{span}\"/>") } else { String::new() };
    let paragraph = paragraph(&style("TableText"), content);
    format!("<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/>{span}</w:tcPr>{paragraph}</w:tc>")
}
