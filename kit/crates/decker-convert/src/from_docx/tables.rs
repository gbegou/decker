//! Tables: Word's tables, and the tables that decker's export (and Word's templates)
//! use to set something else out.
//!
//! A `<w:tbl>` is a grid (`w:tblGrid`, the widths of its columns) and rows (`w:tr`) of
//! cells (`w:tc`). A cell spans columns with `w:gridSpan`; a cell that spans rows starts
//! a vertical merge (`<w:vMerge w:val="restart"/>`) that the cells under it continue
//! (`<w:vMerge/>`). Rows marked `w:tblHeader` are the header.
//!
//! Two kinds of table are not tables:
//!
//! - a row of cells holding a displayed formula and its number, "(1)": a numbered
//!   equation, as decker's export writes it;
//! - cells each holding a picture over its caption "(a) …": the panels of a figure.

use decker_doc::{Align, BlockAttrs, BlockKind, Column, Equation, Figure, Merge, Table};
use decker_text::{Inline, InlineKind, Text};
use roxmltree::Node;

use super::floats::Drawing;
use super::inline::Line;
use super::package::{attr, child, is, value};
use super::styles::Role;
use super::{text, Importer};

/// Points in a twentieth of a point, Word's unit of length for tables.
const POINTS_PER_TWIP: f64 = 1.0 / 20.0;

/// A cell read.
#[derive(Debug, Clone, Default)]
struct Cell {
    /// Its paragraphs.
    lines: Vec<Line>,
    /// How many columns it spans.
    span: usize,
    /// Its place in a vertical merge: `Some(true)` starts one, `Some(false)` continues one.
    merge: Option<bool>,
    /// How its first paragraph is aligned.
    align: Align,
    /// Its column is as wide as its contents: nobody gave it a width.
    fits: bool,
}

/// A row read.
#[derive(Debug, Clone, Default)]
struct Row {
    /// Its cells.
    cells: Vec<Cell>,
    /// It is a header row.
    header: bool,
}

/// How many columns a cell may take: what Word allows.
const MOST_SPAN: usize = 63;

impl Importer<'_> {
    /// A table of the body: a table, an equation or the panels of a figure.
    pub(super) fn table(&mut self, node: Node<'_, '_>) {
        let grid: Vec<f64> = child(node, "tblGrid")
            .map(|grid| {
                let columns = grid.children().filter(|column| is(*column, "gridCol"));
                columns.map(|column| attr(column, "w").and_then(|w| w.parse().ok()).unwrap_or(0.0)).collect()
            })
            .unwrap_or_default();
        let rows: Vec<Row> = node.children().filter(|row| is(*row, "tr")).map(|row| self.row(row)).collect();
        if rows.is_empty() {
            return;
        }
        if self.equation_table(&rows) {
            return;
        }
        if self.panels(&rows, &grid) {
            return;
        }
        self.plain_table(&rows, &grid);
    }

    /// A row: its cells, and whether it is a header row.
    fn row(&mut self, node: Node<'_, '_>) -> Row {
        let header = child(node, "trPr").is_some_and(|properties| child(properties, "tblHeader").is_some());
        let cells = node.children().filter(|cell| is(*cell, "tc") || is(*cell, "sdt")).map(|cell| {
            let cell = if is(cell, "sdt") {
                child(cell, "sdtContent").and_then(|inside| child(inside, "tc")).unwrap_or(cell)
            } else {
                cell
            };
            self.cell(cell)
        });
        Row { cells: cells.collect(), header }
    }

    /// A cell: its paragraphs (a table inside it as its paragraphs), its span and
    /// merge.
    fn cell(&mut self, node: Node<'_, '_>) -> Cell {
        let properties = child(node, "tcPr");
        let span = value(properties, "gridSpan")
            .and_then(|span| span.parse().ok())
            .map_or(1, |span: usize| span.clamp(1, MOST_SPAN));
        let merge = properties
            .and_then(|properties| child(properties, "vMerge"))
            .map(|merge| attr(merge, "val") == Some("restart"));
        let mut lines = Vec::new();
        for paragraph in node.descendants().filter(|inner| is(*inner, "p")) {
            if paragraph.ancestors().filter(|up| is(*up, "tc")).count() > 1 {
                self.once("docx.table", "Some nested tables were converted to text in their cell.");
            }
            let own = child(paragraph, "pPr");
            let is_credit = self.styles.role(value(own, "pStyle"), None) == Role::Credit;
            lines.push(Line { is_credit, ..self.line(paragraph) });
        }
        let align = node
            .descendants()
            .find(|inner| is(*inner, "pPr"))
            .and_then(|properties| value(Some(properties), "jc"))
            .map_or(Align::Left, |align| match align {
                "center" => Align::Center,
                "right" | "end" => Align::Right,
                _ => Align::Left,
            });
        let fits = properties
            .and_then(|properties| child(properties, "tcW"))
            .is_some_and(|width| attr(width, "type") == Some("auto"));
        Cell { lines, span, merge, align, fits }
    }

    /// A row of a displayed formula and its number "(1)", as decker's export writes a
    /// numbered equation: the equation, and `true`.
    fn equation_table(&mut self, rows: &[Row]) -> bool {
        let [row] = rows else { return false };
        let lines: Vec<&Line> = row.cells.iter().flat_map(|cell| &cell.lines).collect();
        let formulas: Vec<&String> = lines.iter().flat_map(|line| &line.display).collect();
        let [source] = formulas.as_slice() else { return false };
        let words: String = lines.iter().map(|line| line.plain()).collect();
        // "(3b)" is the second of a row that shares the number 3.
        let letter = words.trim().strip_prefix('(').and_then(|inside| super::fields::letter(inside.strip_suffix(')')?));
        if !words.is_empty() && letter.is_none() && !super::floats::is_number_in_brackets(&words) {
            return false;
        }
        let bookmarks: Vec<String> = lines.iter().flat_map(|line| line.bookmarks.clone()).collect();
        let equation = Equation {
            source: (*source).clone(),
            numbered: !words.is_empty(),
            aligned: letter.is_some_and(|letter| letter != 'a'),
            lettered: letter == Some('a'),
            ..Equation::default()
        };
        let revision = lines.iter().find_map(|line| line.mark.clone());
        let attrs = BlockAttrs { revision, ..BlockAttrs::default() };
        self.push(attrs, BlockKind::Equation(equation), bookmarks);
        true
    }

    /// Cells each holding a picture over its caption "(a) …", as decker's export writes
    /// the panels of a figure: the figure, and `true`.
    fn panels(&mut self, rows: &[Row], grid: &[f64]) -> bool {
        let cells: Vec<&Cell> = rows.iter().flat_map(|row| &row.cells).collect();
        let filled: Vec<&&Cell> = cells
            .iter()
            .filter(|cell| cell.lines.iter().any(|line| !line.plain().is_empty() || !line.drawings.is_empty()))
            .collect();
        let all_pictures =
            filled.iter().all(|cell| cell.lines.iter().map(|line| line.drawings.len()).sum::<usize>() == 1);
        if filled.len() < 2 || !all_pictures {
            return false;
        }
        // Each has the same share of the table, unless cells take several columns of the grid: the panels then have
        // widths of their own, shares of the whole table.
        let alike = rows.iter().flat_map(|row| &row.cells).all(|cell| cell.span == 1) && even(grid);
        let columns = if alike { grid.first().copied() } else { Some(grid.iter().sum()) };
        let room = columns.map_or(self.text_width, |width| width * POINTS_PER_TWIP) * 0.95;
        let mut figure = Figure { pictures: Vec::new(), caption: Text::new(), width: None };
        let mut panels = Vec::new();
        let mut widths = Vec::new();
        for cell in filled {
            let Some(drawing) = cell.lines.iter().flat_map(|line| &line.drawings).next() else { continue };
            let Some((mut picture, natural)) = self.picture(drawing) else { continue };
            widths.push(panel_width(drawing, natural, room));
            let is_credit = |line: &&Line| line.is_credit;
            if let Some(line) = cell.lines.iter().find(is_credit) {
                super::floats::credited(&mut picture, &line.text(), &mut self.document.meta);
            }
            let words = cell.lines.iter().filter(|line| line.drawings.is_empty() && !is_credit(line));
            let caption = words.fold(Text::new(), |mut all, line| {
                all.append(line.text());
                all
            });
            let caption = text::trimmed(caption);
            picture.caption = text::cut_head(&caption, panel_letter).map_or(caption, text::trimmed);
            let rank = figure.pictures.len();
            panels.extend(cell.lines.iter().flat_map(|line| line.bookmarks.iter().map(|name| (name.clone(), rank))));
            figure.pictures.push(picture);
        }
        if figure.pictures.is_empty() {
            return false;
        }
        if !alike {
            let hundredths = |share: f64| (share * 100.0).round() / 100.0;
            for (picture, width) in figure.pictures.iter_mut().zip(widths.drain(..)) {
                picture.width = width.map(hundredths);
            }
        }
        let first = widths.first().copied().flatten();
        figure.width = first.filter(|share| (share - 1.0).abs() > 0.01).map(|share| (share * 100.0).round() / 100.0);
        let at = self.float(BlockKind::Figure(figure), Vec::new());
        self.blocks[at].panels = panels;
        true
    }

    /// A table as it is: its cells' texts, header rows, merges, alignment and widths.
    fn plain_table(&mut self, rows: &[Row], grid: &[f64]) {
        let count = rows.iter().map(|row| row.cells.iter().map(|cell| cell.span).sum::<usize>()).max().unwrap_or(0);
        let count = Table::width(rows.len(), count.max(grid.len()));
        let mut table = Table::new(rows.len(), count);
        // The merge each column is in, while it goes on down.
        let mut open: Vec<Option<usize>> = vec![None; count];
        for (r, row) in rows.iter().enumerate() {
            let mut c = 0;
            for cell in &row.cells {
                if c >= count {
                    break;
                }
                let span = cell.span.min(count - c);
                self.place(&mut table, &mut open, (r, c), cell, span);
                c += span;
            }
        }
        table.merges.retain(|merge| merge.rows > 1 || merge.columns > 1);
        table.merges.sort_by_key(|merge| (merge.row, merge.column));
        let mut table = table.settled();
        table.header_rows = rows.iter().take_while(|row| row.header).count();
        table.columns = columns(rows, grid, count, self.text_width);
        let revision = common_mark(rows);
        let at = self.float(BlockKind::Table(table), Vec::new());
        self.blocks[at].attrs.revision = revision;
    }

    /// Puts a cell's text at its place, and the merge it starts or continues.
    ///
    /// Word has no "three rows high": the first cell of a merge says that one starts (`Some(true)`),
    /// and an empty cell of each row below that it goes on (`Some(false)`). `open` holds, for each
    /// column, which merge of `table.merges` is going on there.
    fn place(
        &mut self,
        table: &mut Table,
        open: &mut [Option<usize>],
        (r, c): (usize, usize),
        cell: &Cell,
        span: usize,
    ) {
        let mut content = Text::new();
        for line in &cell.lines {
            if !content.is_empty() {
                content.append(Text::from_inlines(vec![Inline::new(InlineKind::LineBreak)]));
            }
            content.append(text::trimmed(line.text()));
            if !line.display.is_empty() {
                let formulas = line.display.iter().map(|source| Inline::math(source));
                content.append(Text::from_inlines(formulas.collect()));
            }
        }
        match cell.merge {
            Some(false) => {
                if let Some(merge) = open[c].and_then(|at| table.merges.get_mut(at)) {
                    merge.rows += 1;
                }
            }
            Some(true) => {
                table.merges.push(Merge { row: r, column: c, rows: 1, columns: span });
                let at = table.merges.len() - 1;
                open[c..c + span].fill(Some(at));
            }
            None => {
                open[c..c + span].fill(None);
                if span > 1 {
                    table.merges.push(Merge { row: r, column: c, rows: 1, columns: span });
                }
            }
        }
        if let Some(place) = table.cell_mut(r, c) {
            if !content.is_empty() {
                *place = content;
            }
        }
    }
}

/// The columns of a table: the alignment of their cells (of the first row after the
/// header), and their widths as shares of the text's, none when all are even; a column whose cells
/// say they fit their contents has none.
fn columns(rows: &[Row], grid: &[f64], count: usize, room: f64) -> Vec<Column> {
    let body = rows.iter().find(|row| !row.header).or(rows.first());
    let mut aligns = vec![Align::Left; count];
    if let Some(row) = body {
        let mut c = 0;
        for cell in &row.cells {
            if let Some(align) = aligns.get_mut(c) {
                *align = cell.align;
            }
            c += cell.span;
        }
    }
    let mut fits = vec![false; count];
    for row in rows {
        let mut c = 0;
        for cell in &row.cells {
            fits.iter_mut().skip(c).take(cell.span).for_each(|fits| *fits |= cell.fits);
            c += cell.span;
        }
    }
    let even = grid.len() != count || grid.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 2.0);
    let share = |width: f64| (width * POINTS_PER_TWIP / room * 100.0).round() / 100.0;
    aligns
        .into_iter()
        .enumerate()
        .map(|(rank, align)| {
            let width = grid.get(rank).filter(|_| !even && !fits[rank]).map(|width| share(*width));
            Column { align, width }
        })
        .collect()
}

/// The tracked change of a whole table: that of the marks of all its paragraphs, when
/// it is the same.
fn common_mark(rows: &[Row]) -> Option<decker_text::Revision> {
    let mut marks = rows.iter().flat_map(|row| &row.cells).flat_map(|cell| &cell.lines).map(|line| line.mark.clone());
    let first = marks.next()??;
    marks.all(|mark| mark.as_ref() == Some(&first)).then_some(first)
}

/// The width of a panel as a share of its room; `None` when its file gives no size.
fn panel_width(drawing: &Drawing, natural: f64, room: f64) -> Option<f64> {
    let shown = drawing.width?;
    (natural > 0.0 && room > 0.0).then_some(shown / room)
}

/// Whether the columns of a table have the same width, but for what is lost in rounding.
fn even(grid: &[f64]) -> bool {
    grid.iter().all(|width| (width - grid[0]).abs() < 20.0)
}

/// The number of characters of a panel's letter, "(a)", at the start of its caption.
fn panel_letter(plain: &str) -> Option<usize> {
    let rest = plain.strip_prefix('(')?;
    let letters = rest.chars().take_while(char::is_ascii_lowercase).count();
    (letters > 0 && rest.chars().nth(letters) == Some(')')).then_some(letters + 2)
}
