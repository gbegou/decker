//! Displayed equations, figures, listings of code, and the captions of what has a
//! number.
//!
//! A caption is "Figure 2: text": the word and the number are in a bookmark, so that a
//! reference shows them, and the number is a `SEQ Figure` field, Word's counter of
//! figures, so that Word renumbers them when a co-author adds one. Numbers within
//! sections (2.1) are written as text: Word's counters cannot print them simply.
//!
//! A numbered equation is a table of three cells without borders: an empty one, the
//! formula, centered, and its number, at the right. This is how Word's own templates set
//! them, and it keeps the formula displayed (`m:oMathPara`) while the number is beside it.

use decker_doc::{Block, Code, Counted, Equation, Figure, Picture};
use decker_layout::NameStyle;
use decker_text::Text;

use super::markup::{plain_run, style, twips};
use super::Writer;

/// The fonts of code, for a formula written as its source.
const CODE_FONT: &str = "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Courier New\"/>";

/// The most panels of a figure set side by side in one row.
const PANELS_PER_ROW: usize = 4;

impl Writer<'_> {
    /// The width a block has on the page, in points: a column, the whole width of the
    /// text when it spans the columns, the height of the text when it is turned.
    pub(super) fn width_of(&self, block: &Block) -> f64 {
        let page = &self.layout.page;
        if block.attrs.landscape {
            page.height - page.top - page.bottom
        } else if block.attrs.wide {
            page.text_width
        } else {
            page.column_width
        }
    }

    /// A displayed formula.
    ///
    /// Word has no numbered equation: with a number, it is a table of one row without lines, whose
    /// side columns are as wide as each other, so that the formula is in the middle of the page.
    pub(super) fn equation(&mut self, block: &Block, equation: &Equation) -> String {
        let math = match self.omml(&equation.source) {
            Ok(omml) => format!("<m:oMathPara><m:oMath>{omml}</m:oMath></m:oMathPara>"),
            Err(why) => {
                self.unwritten_formula(&why);
                plain_run(CODE_FONT, &equation.source)
            }
        };
        let Some(number) = self.numbers.blocks.get(&block.id).cloned() else {
            return self.paragraph(&style("Equation"), &math);
        };
        let shown = plain_run("", &number.text);
        // Word counts them itself (`SEQ`), but for a number such as 2.3, which is written as text.
        let mut counted = if number.apart || self.layout.numbering.equations_by_section {
            shown
        } else {
            self.counted("Equation", number.count, "ARABIC", &shown)
        };
        counted = self.labelled(block.attrs.label.as_ref(), counted);
        let number = format!("{}{counted}{}", plain_run("", "("), plain_run("", ")"));
        let width = self.width_of(block);
        let side = twips(width * 0.12);
        let middle = twips(width) - 2 * side;
        let left = self.layout.numbering.equations_left;
        let jc = if left { "<w:jc w:val=\"left\"/>" } else { "<w:jc w:val=\"right\"/>" };
        let numbered = self.paragraph(&format!("{}{jc}", style("Equation")), &number);
        let empty = self.paragraph(&style("Equation"), "");
        let formula = self.paragraph(&style("Equation"), &math);
        let (first, last) = if left { (numbered, empty) } else { (empty, numbered) };
        let cell = |width: i64, content: &str| {
            format!(
                "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr>\
                 {content}</w:tc>"
            )
        };
        format!(
            "<w:tbl><w:tblPr><w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/>\
             <w:tblCellMar><w:left w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar>\
             </w:tblPr>\
             <w:tblGrid><w:gridCol w:w=\"{side}\"/><w:gridCol w:w=\"{middle}\"/><w:gridCol w:w=\"{side}\"/></w:tblGrid>\
             <w:tr>{}{}{}</w:tr></w:tbl>",
            twips(width),
            cell(side, &first),
            cell(middle, &formula),
            cell(side, &last)
        )
    }

    /// A figure: one picture, or several side by side as panels (a), (b)… each with its
    /// own caption, then the caption of the whole.
    pub(super) fn figure(&mut self, block: &Block, figure: &Figure) -> String {
        let width = self.width_of(block);
        let mut out = String::new();
        if let [picture] = figure.pictures.as_slice() {
            let drawing = self.drawing(picture, figure.width.map(|share| share * width), width);
            let mut content = drawing;
            if !picture.caption.is_empty() {
                content.push_str("<w:r><w:br/></w:r>");
                content.push_str(&self.text(&picture.caption));
            }
            out.push_str(&self.paragraph(&style("Figure"), &content));
            out.push_str(&self.credit(picture));
        } else if !figure.pictures.is_empty() {
            out.push_str(&self.panels(figure, width));
        }
        out.push_str(&self.caption(block, &figure.caption));
        out
    }

    /// The credit printed under a picture, a paragraph of its own; empty for none.
    fn credit(&mut self, picture: &Picture) -> String {
        let Some(credit) = crate::credits::shown(&self.document.meta, picture) else { return String::new() };
        let text = self.text(&credit);
        self.paragraph(&style("PictureCredit"), &text)
    }

    /// The panels of a figure, in a table without borders.
    fn panels(&mut self, figure: &Figure, width: f64) -> String {
        let row = figure.pictures.len().min(PANELS_PER_ROW);
        // `as f64` turns a small count into a number with a fraction, which it can be
        // exactly.
        let cell = width / row as f64;
        let picture_width = figure.width.unwrap_or(1.0) * cell * 0.95;
        let mut out = String::from(
            "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:jc w:val=\"center\"/>\
             <w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid>",
        );
        for _ in 0..row {
            out.push_str(&format!("<w:gridCol w:w=\"{}\"/>", twips(cell)));
        }
        out.push_str("</w:tblGrid>");
        // `chunks` gives the pictures by rows of `row` at most.
        for (rank, chunk) in figure.pictures.chunks(row).enumerate() {
            out.push_str("<w:tr>");
            for (column, picture) in chunk.iter().enumerate() {
                let drawing = self.drawing(picture, Some(picture_width), cell);
                let letter =
                    plain_run("", &format!("({})", decker_layout::Numeral::LowerLetter.write(rank * row + column + 1)));
                let letter = self.labelled(picture.label.as_ref(), letter);
                let text = self.text(&picture.caption);
                let space = if text.is_empty() { String::new() } else { plain_run("", " ") };
                let figure = self.paragraph(&style("Figure"), &drawing);
                let credit = self.credit(picture);
                let caption = self.paragraph(
                    &format!("{}<w:jc w:val=\"center\"/>", style("PanelCaption")),
                    &format!("{letter}{space}{text}"),
                );
                out.push_str(&format!(
                    "<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/><w:vAlign w:val=\"bottom\"/></w:tcPr>\
                     {figure}{credit}{caption}</w:tc>",
                    twips(cell)
                ));
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl>");
        out
    }

    /// A number that Word counts itself: a field of the counter `sequence`, whose number is `count`.
    pub(super) fn counted(&mut self, sequence: &str, count: usize, format: &str, shown: &str) -> String {
        let first = self.sequences.insert(sequence.to_string());
        // `\r` starts the counter from a number.
        let from = if first && self.starts.is_some() { format!(" \\r {count}") } else { String::new() };
        self.field(&format!("SEQ {sequence}{from} \\* {format}"), shown)
    }

    /// The caption of a block that has a number: its word and number in a bookmark, then
    /// its text. Empty for a block without a number.
    pub(super) fn caption(&mut self, block: &Block, caption: &Text) -> String {
        let Some(number) = self.numbers.blocks.get(&block.id).cloned() else {
            return String::new();
        };
        let shown = plain_run("", &number.text);
        let (sequence, by_section) = match number.kind {
            Counted::Table => ("Table", self.layout.numbering.figures_by_section),
            Counted::Code => ("Listing", false),
            _ => ("Figure", self.layout.numbering.figures_by_section),
        };
        // Word has no counter for those of the solutions either.
        let counted = if number.apart || by_section {
            shown
        } else {
            let roman = number.kind == Counted::Table && self.layout.numbering.roman_tables;
            let format = if roman { "ROMAN" } else { "ARABIC" };
            self.counted(sequence, number.count, format, &shown)
        };
        // The journals that number their tables I, II, III write TABLE I over them. The capitals
        // are a style of the word, so that a reference to the caption still says Table I.
        let capitals = number.kind == Counted::Table && self.layout.numbering.roman_tables;
        let style_of_name = match self.layout.captions.name_style {
            NameStyle::Plain => "",
            NameStyle::Bold => "<w:b/>",
            NameStyle::SmallCaps => "<w:smallCaps/>",
        };
        let properties = if capitals { "<w:caps/>" } else { style_of_name };
        let name = format!("{}{counted}", plain_run(properties, &format!("{} ", number.word)));
        let name = self.labelled(block.attrs.label.as_ref(), name);
        let text = self.text(caption);
        let separator = if text.is_empty() { String::new() } else { plain_run("", ": ") };
        let whole = self.placed_in_lists(block.id, format!("{name}{separator}{text}"));
        self.paragraph(&style("Caption"), &whole)
    }

    /// A listing of code: one paragraph of the code style per line, then its caption.
    pub(super) fn code(&mut self, block: &Block, code: &Code) -> String {
        let mut out = String::new();
        for line in code.source.trim_end_matches('\n').split('\n') {
            let line = line.replace('\t', "    ");
            let content = self.words(&line);
            out.push_str(&self.paragraph(&style("SourceCode"), &content));
        }
        out.push_str(&self.caption(block, &code.caption));
        out
    }
}
