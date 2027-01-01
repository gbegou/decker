//! Displayed equations, figures, listings of code, and the captions of what has a
//! number.
//!
//! A caption is "Figure 2. text", as the layout has it (`captions.rs`): the word and the number are in a bookmark, so that a
//! reference shows them, and the number is a `SEQ Figure` field, Word's counter of
//! figures, so that Word renumbers them when a co-author adds one. Numbers within
//! sections (2.1) are written as text: Word's counters cannot print them simply.
//!
//! A numbered equation is a table of three cells without borders: an empty one, the
//! formula, centered, and its number, at the right. This is how Word's own templates set
//! them, and it keeps the formula displayed (`m:oMathPara`) while the number is beside it.

use decker_doc::{Block, Code, Equation, Figure, Picture};
use decker_layout::Counted;
use decker_text::Text;

use super::captions::{justified, name_properties};
use super::markup::{plain_run, style, twips};
use super::Writer;

/// The fonts of code, for a formula written as its source.
const CODE_FONT: &str = "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Courier New\"/>";

/// The most panels of a figure set side by side in one row.
const PANELS_PER_ROW: usize = 4;

/// The columns of a table whose rows are cut at different places: Word wants one grid for all the rows, and a cell
/// says how many of its columns it takes.
struct Grid {
    /// Where the columns start and end, from 0 to 1 of the width of the table, in order.
    edges: Vec<f64>,
}

impl Grid {
    /// The grid of rows of panels, each given by its widths. A row that is not full is in the middle, unless
    /// `filled` says to start at the left.
    fn of(rows: &[Vec<f64>], filled: bool) -> Grid {
        let mut edges = vec![0.0, 1.0];
        for row in rows {
            let mut at = if filled { 0.0 } else { middle(row) };
            edges.push(at);
            for width in row {
                at += width;
                edges.push(at);
            }
        }
        edges.sort_by(f64::total_cmp);
        edges.dedup_by(|one, other| (*one - *other).abs() < CLOSE);
        Grid { edges }
    }

    /// The column that starts at a place.
    fn column(&self, at: f64) -> usize {
        self.edges.iter().position(|edge| (edge - at).abs() < 2.0 * CLOSE).unwrap_or_default()
    }
}

/// Two edges closer than this, as shares of the width, are one: under half a millimeter.
const CLOSE: f64 = 0.002;

/// Where a row of panels starts when it stands in the middle.
fn middle(row: &[f64]) -> f64 {
    ((1.0 - row.iter().sum::<f64>()) / 2.0).max(0.0)
}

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
            // "3b": the count is that of the first of its row, which Word repeats (`\c`), and the letter is text.
            let digits = number.text.trim_end_matches(|c: char| c.is_ascii_lowercase());
            let letter = &number.text[digits.len()..];
            let shown = plain_run("", digits);
            if letter.is_empty() || letter == "a" {
                self.counted("Equation", number.count, "ARABIC", &shown) + &plain_run("", letter)
            } else {
                self.field("SEQ Equation \\c \\* ARABIC", &shown) + &plain_run("", letter)
            }
        };
        counted = self.labelled(block.attrs.label.as_ref(), counted);
        let (word, look) = self.look_of(block.id, Counted::Equation.key());
        let properties = name_properties(look.style);
        let word = if word.is_empty() { word } else { format!("{word}\u{a0}") };
        let number = format!("{}{counted}{}", plain_run(properties, &format!("{word}(")), plain_run(properties, ")"));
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
        let caption = self.caption(block, &figure.caption);
        let above = self.layout.caption(Counted::Figure.key()).above;
        let mut out = if above { caption.clone() } else { String::new() };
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
        if !above {
            out.push_str(&caption);
        }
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
        let share = figure.width.unwrap_or(1.0);
        let own = figure.panel_rows();
        // Without widths of their own, the panels are all alike, in rows of a few.
        let alike = || {
            let row = figure.pictures.len().min(PANELS_PER_ROW);
            // `as f64` turns a small count into a number with a fraction, which it can be exactly.
            figure.pictures.chunks(row).map(|chunk| vec![1.0 / row as f64; chunk.len()]).collect()
        };
        let filled = own.is_none();
        let rows: Vec<Vec<f64>> = own.unwrap_or_else(alike);
        let grid = Grid::of(&rows, filled);
        let mut out = String::from(
            "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:jc w:val=\"center\"/>\
             <w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid>",
        );
        for column in grid.edges.windows(2) {
            out.push_str(&format!("<w:gridCol w:w=\"{}\"/>", twips((column[1] - column[0]) * width)));
        }
        out.push_str("</w:tblGrid>");
        let mut rank = 0;
        for row in rows {
            let start = if filled { 0.0 } else { middle(&row) };
            let before = grid.column(start);
            out.push_str("<w:tr>");
            if before > 0 {
                let skipped = format!("<w:gridBefore w:val=\"{before}\"/>");
                let room = twips(start * width);
                out.push_str(&format!("<w:trPr>{skipped}<w:wBefore w:w=\"{room}\" w:type=\"dxa\"/></w:trPr>"));
            }
            let mut left = start;
            for own in row {
                let columns = grid.column(left + own) - grid.column(left);
                left += own;
                // The cell takes its columns of the grid, the picture the share the figure has of the text.
                let (cell, wanted) = (own * width, share * own * width * 0.95);
                out.push_str(&self.panel(&figure.pictures[rank], rank, (cell, columns), wanted));
                rank += 1;
            }
            out.push_str("</w:tr>");
        }
        out.push_str("</w:tbl>");
        out
    }

    /// One panel as the cell of a table: its picture, its credit, then its letter and its caption. `cell` is the
    /// width of the cell and how many columns of the grid it takes.
    fn panel(&mut self, picture: &Picture, rank: usize, cell: (f64, usize), width: f64) -> String {
        let drawing = self.drawing(picture, Some(width), cell.0);
        let letter = plain_run("", &format!("({})", decker_layout::Numeral::LowerLetter.write(rank + 1)));
        let letter = self.labelled(picture.label.as_ref(), letter);
        let look = self.layout.caption(Counted::Panel.key());
        let (word, letter) = match (look.word.as_str(), look.number) {
            (_, false) => (String::new(), String::new()),
            ("", true) => (String::new(), letter),
            (word, true) => (plain_run(name_properties(look.style), &format!("{word} ")), letter),
        };
        let text = self.text(&picture.caption);
        let after = if text.is_empty() { String::new() } else { Writer::after_name(&look) };
        let figure = self.paragraph(&style("Figure"), &drawing);
        let credit = self.credit(picture);
        let caption = self.paragraph(
            &format!("{}{}", style("PanelCaption"), justified(look.align)),
            &format!("{word}{letter}{after}{text}"),
        );
        let span = if cell.1 > 1 { format!("<w:gridSpan w:val=\"{}\"/>", cell.1) } else { String::new() };
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/>{span}<w:vAlign w:val=\"bottom\"/></w:tcPr>\
             {figure}{credit}{caption}</w:tc>",
            twips(cell.0)
        )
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
        let key = number.key.as_str();
        let (_, look) = self.look_of(block.id, key);
        let shown = plain_run(name_properties(look.style), &number.text);
        let (sequence, by_section) = match number.kind {
            Counted::Table => ("Table", self.layout.numbering.figures_by_section),
            Counted::Code => ("Listing", false),
            _ => ("Figure", self.layout.numbering.figures_by_section),
        };
        // Word has no counter for those counted apart either.
        let counted = if number.apart || by_section {
            shown
        } else {
            let roman = number.kind == Counted::Table && self.layout.numbering.roman_tables;
            let format = if roman { "ROMAN" } else { "ARABIC" };
            self.counted(sequence, number.count, format, &shown)
        };
        let name = self.name_of_caption(block, key, Some(counted));
        let text = self.text(caption);
        let separator = if text.is_empty() { String::new() } else { Writer::after_name(&look) };
        let whole = self.placed_in_lists(block.id, format!("{name}{separator}{text}"));
        let properties = self.caption_properties(key, &look, look.above);
        self.paragraph(&properties, &whole)
    }

    /// A listing of code: one paragraph of the code style per line, then its caption.
    pub(super) fn code(&mut self, block: &Block, code: &Code) -> String {
        let caption = self.caption(block, &code.caption);
        let above = self.layout.caption(Counted::Code.key()).above;
        let mut out = if above { caption.clone() } else { String::new() };
        for line in code.source.trim_end_matches('\n').split('\n') {
            let line = line.replace('\t', "    ");
            let content = self.words(&line);
            out.push_str(&self.paragraph(&style("SourceCode"), &content));
        }
        if !above {
            out.push_str(&caption);
        }
        out
    }
}
