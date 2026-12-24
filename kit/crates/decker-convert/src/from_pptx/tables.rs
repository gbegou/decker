//! Tables (`a:tbl` in a `p:graphicFrame`).
//!
//! The grid gives the columns and their widths; each row (`a:tr`) has a cell (`a:tc`) per
//! column, the cells a merged cell covers marked `hMerge` or `vMerge`, as decker keeps
//! them. A cell's properties (`a:tcPr`) give its borders, read as the rules of the table,
//! and its color. The header is the first row when the table says so (`firstRow`).

use decker_doc::{Align, Merge, Table};
use decker_slides::{CellFill, ElementKind, PlaceholderStyle, Stroke, TableBox};
use decker_text::{Color, Inline, InlineKind, Text};
use roxmltree::Node;

use super::shapes::{frame, identity, Read, Space};
use super::xml::{child, children, descendant, number, on, points, A, P};
use super::{Reader, Sheet};
use crate::pptx::looks::DEFAULT_ACCENT;
use crate::pptx::markup::OFFICE_ACCENTS;

/// A table being read: the grid of texts, what is merged, filled and aligned.
#[derive(Debug, Default)]
struct Cells {
    /// The text of each cell, row by row.
    rows: Vec<Vec<Text>>,
    /// The merged cells, in reading order.
    merges: Vec<Merge>,
    /// The colored cells.
    fills: Vec<CellFill>,
    /// The alignment of each cell, row by row.
    aligns: Vec<Vec<Align>>,
    /// The rule of the first cell that has one.
    stroke: Option<Stroke>,
    /// The size of the first text that has one.
    size: Option<f64>,
}

impl Reader<'_> {
    /// A table in its frame.
    pub(super) fn table(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let (id, mut attrs, _) = identity(node);
        let (rect, _) = child(node, P, "xfrm").map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        attrs.rect = rect;
        let grid = descendant(node, A, "tbl")?;
        let widths: Vec<f64> = child(grid, A, "tblGrid")
            .into_iter()
            .flat_map(|list| children(list, A, "gridCol"))
            .map(|column| number(column, "w").unwrap_or(0.0))
            .collect();
        let mut cells = Cells::default();
        for (row, line) in children(grid, A, "tr").enumerate() {
            self.row(sheet, line, row, widths.len(), &mut cells);
        }
        let mut table = Table::new(cells.rows.len(), widths.len());
        table.rows = cells.rows;
        table.merges = cells.merges;
        let header = child(grid, A, "tblPr").and_then(|properties| on(properties, "firstRow"));
        table.header_rows = usize::from(header == Some(true) && !table.rows.is_empty());
        if table.header_rows > 0 {
            plain_header(&mut table.rows[0], &mut cells.fills, header_color(sheet));
        }
        let total: f64 = widths.iter().sum();
        let alike = widths.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 1.0);
        for (rank, column) in table.columns.iter_mut().enumerate() {
            if !alike && total > 0.0 {
                column.width = widths.get(rank).map(|width| width / total);
            }
            // A column is aligned as its cells below the header.
            let below =
                cells.aligns.iter().skip(table.header_rows).chain(cells.aligns.iter()).find_map(|row| row.get(rank));
            column.align = below.copied().unwrap_or_default();
        }
        let kind = TableBox { table, fills: cells.fills, stroke: cells.stroke, size: cells.size };
        Some(Read { id, attrs, kind: ElementKind::Table(kind) })
    }

    /// One row of a table.
    fn row(&mut self, sheet: &Sheet, line: Node<'_, '_>, row: usize, columns: usize, cells: &mut Cells) {
        let mut texts = Vec::new();
        let mut aligns = Vec::new();
        for (column, cell) in children(line, A, "tc").take(columns).enumerate() {
            let span = |name: &str| number(cell, name).unwrap_or(1.0).max(1.0) as usize;
            if span("gridSpan") > 1 || span("rowSpan") > 1 {
                cells.merges.push(Merge { row, column, rows: span("rowSpan"), columns: span("gridSpan") });
            }
            let body = child(cell, A, "txBody");
            let paragraphs = body.map(|body| self.body(sheet, body, &PlaceholderStyle::default())).unwrap_or_default();
            let mut inlines = Vec::new();
            for (rank, paragraph) in paragraphs.paragraphs.iter().enumerate() {
                if rank > 0 {
                    inlines.push(Inline::new(InlineKind::LineBreak));
                }
                inlines.extend(paragraph.text.inlines().iter().cloned());
                cells.size = cells.size.or(paragraph.size);
            }
            if cells.size.is_none() {
                let end = body.and_then(|body| descendant(body, A, "endParaRPr"));
                cells.size = end.and_then(|end| number(end, "sz")).map(|size| size / 100.0);
            }
            aligns.push(paragraphs.paragraphs.first().map(|paragraph| paragraph.align).unwrap_or_default());
            texts.push(Text::from_inlines(inlines));
            let properties = child(cell, A, "tcPr");
            if let Some(fill) = properties.and_then(|properties| child(properties, A, "solidFill")) {
                if let Some(color) = sheet.scheme.color_in(fill) {
                    cells.fills.push(CellFill { row, column, color });
                }
            }
            if cells.stroke.is_none() {
                cells.stroke = properties.and_then(|properties| rule(properties, sheet));
            }
        }
        texts.resize(columns, Text::new());
        cells.rows.push(texts);
        cells.aligns.push(aligns);
    }
}

/// The color decker gives the header of a table of this sheet: the theme's accent, or its own where the
/// accent is Office's.
fn header_color(sheet: &Sheet) -> Color {
    let office = super::xml::hex(OFFICE_ACCENTS[0]);
    sheet.scheme.named("accent1").filter(|color| Some(*color) != office).unwrap_or(DEFAULT_ACCENT)
}

/// Takes out of a header what decker draws by itself: cells of `color`, and bold white text.
fn plain_header(texts: &mut [Text], fills: &mut Vec<CellFill>, color: Color) {
    fills.retain(|fill| (fill.row, fill.color) != (0, color));
    let white = Some(Color { red: 0xff, green: 0xff, blue: 0xff });
    for text in texts {
        let mut inlines = text.inlines().to_vec();
        let is_plain = inlines.iter_mut().all(|inline| match &mut inline.kind {
            InlineKind::Run(run) if run.style.bold && run.style.color == white => {
                run.style.bold = false;
                run.style.color = None;
                true
            }
            InlineKind::Run(_) => false,
            _ => true,
        });
        if is_plain {
            *text = Text::from_inlines(inlines);
        }
    }
}

/// The rule of a cell: its first border that is drawn.
fn rule(properties: Node<'_, '_>, sheet: &Sheet) -> Option<Stroke> {
    ["lnL", "lnR", "lnT", "lnB"].iter().find_map(|side| {
        let line = child(properties, A, side)?;
        let color = sheet.scheme.color_in(child(line, A, "solidFill")?)?;
        Some(Stroke { color, width: number(line, "w").map_or(0.75, points) })
    })
}
