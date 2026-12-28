//! Tables (`a:tbl` in a `p:graphicFrame`).
//!
//! The grid gives the columns and their widths; each row (`a:tr`) has a cell (`a:tc`) per
//! column, the cells a merged cell covers marked `hMerge` or `vMerge`, as decker keeps
//! them. A cell's properties (`a:tcPr`) give its borders, read as the rules of the table,
//! and its color; what a cell does not say comes from the style of the table (`table_styles.rs`). The header is
//! the first row when the table says so (`firstRow`).

use decker_doc::{Align, Merge, Table};
use decker_slides::cell::joined as cell_text;
use decker_slides::{CellFill, Colors, ElementKind, PlaceholderStyle, Stroke, Style, TableBox};
use decker_text::{InlineKind, Paint, Role, Text};
use roxmltree::Node;

use super::shapes::{dash, frame, identity, Read, Space};
use super::table_styles::{Look, TableStyle};
use super::text::dress;
use super::xml::{child, children, descendant, number, on, points, A, P};
use super::{Reader, Sheet};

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
    /// Whether some cell says what its borders are, be it none.
    says_borders: bool,
    /// The sizes of the texts, with how many characters each has: a table has one size in decker, that of most
    /// of its text.
    sizes: Vec<(f64, usize)>,
}

impl Reader<'_> {
    /// A table in its frame.
    pub(super) fn table(&mut self, sheet: &Sheet, node: Node<'_, '_>, space: &Space) -> Option<Read> {
        let (id, mut attrs, _) = identity(node);
        let (rect, _) = child(node, P, "xfrm").map(|xfrm| frame(xfrm, space)).unwrap_or_default();
        attrs.rect = rect;
        let grid = descendant(node, A, "tbl")?;
        let height = children(grid, A, "tr").count();
        let mut widths: Vec<f64> = child(grid, A, "tblGrid")
            .into_iter()
            .flat_map(|list| children(list, A, "gridCol"))
            .map(|column| number(column, "w").unwrap_or(0.0))
            .collect();
        let properties = child(grid, A, "tblPr");
        let described = self.package.text("ppt/tableStyles.xml").unwrap_or_default();
        widths.truncate(Table::width(height, widths.len()));
        let size = (height, widths.len());
        let (style, is_unknown) = TableStyle::of(properties, &described, sheet, size);
        if is_unknown {
            let message = "The style of a table is not described in the file: its colors were left out.";
            self.once(&sheet.place, "pptx.table-style", message);
        }
        let mut cells = Cells::default();
        for (row, line) in children(grid, A, "tr").enumerate() {
            self.row(sheet, line, row, &style, &mut cells);
        }
        if !cells.says_borders {
            cells.stroke = style.stroke;
        }
        // The rows are at least as high as they say; the frame says how high they were with their texts.
        let mut heights: Vec<f64> =
            children(grid, A, "tr").map(|line| number(line, "h").map_or(0.0, points).max(0.0)).collect();
        let total: f64 = heights.iter().sum();
        attrs.rect.height = attrs.rect.height.max(total);
        if heights.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 0.5) {
            heights.clear();
        }
        let mut table = Table::new(cells.rows.len(), widths.len());
        table.rows = cells.rows;
        table.merges = cells.merges;
        let mut table = table.settled();
        let header = properties.and_then(|properties| on(properties, "firstRow"));
        table.header_rows = usize::from(header == Some(true) && !table.rows.is_empty());
        if table.header_rows > 0 {
            let colors = sheet.scheme.roles.clone().unwrap_or_else(|| Colors::of(&Style::default(), None));
            plain_header(&mut table.rows[0], &mut cells.fills, &colors);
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
        let size = Some(usual(&cells.sizes));
        let rtl = properties.and_then(|properties| on(properties, "rtl")) == Some(true);
        let mut kind = TableBox { table, fills: cells.fills, stroke: cells.stroke, size, heights, rtl };
        kind.settle_heights();
        Some(Read { id, attrs, kind: ElementKind::Table(kind) })
    }

    /// One row of a table.
    fn row(&mut self, sheet: &Sheet, line: Node<'_, '_>, row: usize, style: &TableStyle, cells: &mut Cells) {
        cells.rows.push(Vec::new());
        cells.aligns.push(Vec::new());
        for (column, cell) in children(line, A, "tc").take(style.columns()).enumerate() {
            let span = |name: &str| number(cell, name).unwrap_or(1.0).max(1.0) as usize;
            if span("gridSpan") > 1 || span("rowSpan") > 1 {
                cells.merges.push(Merge { row, column, rows: span("rowSpan"), columns: span("gridSpan") });
            }
            let properties = child(cell, A, "tcPr");
            let look = style.at(row, column);
            let mut text = self.cell_text(sheet, cell, cells);
            let is_header = row == 0 && style.has_header();
            let is_covered = on(cell, "hMerge") == Some(true) || on(cell, "vMerge") == Some(true);
            let fill = properties.and_then(|properties| own_fill(properties, sheet));
            let fill = fill.unwrap_or(if is_covered { None } else { look.fill.flatten() });
            // decker gives a header without a color the accent.
            let fill = fill.or_else(|| (is_header && !is_covered).then(|| behind(sheet)));
            dress(sheet, &mut text, text_color(sheet, &look, is_header), look.bold == Some(true) && !is_light(cell));
            cells.fills.extend(fill.map(|color| CellFill { row, column, color }));
            if let Some(properties) = properties {
                cells.says_borders |= SIDES.iter().any(|side| child(properties, A, side).is_some());
                cells.stroke = cells.stroke.or_else(|| rule(properties, sheet));
            }
            if let Some(texts) = cells.rows.last_mut() {
                texts.push(text);
            }
        }
        if let Some(texts) = cells.rows.last_mut() {
            texts.resize(style.columns(), Text::new());
        }
    }

    /// The text of a cell, its paragraphs separated by line breaks and with their signs; its alignment and size go to `cells`.
    fn cell_text(&mut self, sheet: &Sheet, cell: Node<'_, '_>, cells: &mut Cells) -> Text {
        let body = child(cell, A, "txBody");
        let rtl = self.free_rtl;
        let paragraphs = body.map(|body| self.body(sheet, body, &PlaceholderStyle::default(), rtl)).unwrap_or_default();
        for paragraph in &paragraphs.paragraphs {
            cells.sizes.push((paragraph.size.unwrap_or(SIZE), paragraph.text.to_plain().chars().count()));
        }
        // An empty cell has a size too, which counts in an empty table.
        let end = body.and_then(|body| descendant(body, A, "endParaRPr"));
        cells.sizes.extend(end.and_then(|end| number(end, "sz")).map(|size| (size / 100.0, 0)));
        if let Some(aligns) = cells.aligns.last_mut() {
            aligns.push(paragraphs.paragraphs.first().and_then(|paragraph| paragraph.align).unwrap_or_default());
        }
        cell_text(paragraphs.paragraphs)
    }
}

/// The color a cell says it has (`a:tcPr`): `Some(None)` when it says that it has none, or a picture, which decker
/// has not in cells.
fn own_fill(properties: Node<'_, '_>, sheet: &Sheet) -> Option<Option<Paint>> {
    properties.children().filter(Node::is_element).find_map(|fill| match fill.tag_name().name() {
        "solidFill" => Some(sheet.paint(fill)),
        "gradFill" => Some(super::backgrounds::gradient(fill, sheet)),
        "noFill" | "blipFill" | "pattFill" | "grpFill" => Some(None),
        _ => None,
    })
}

/// The color behind the table, as the theme's background when it is that one.
fn behind(sheet: &Sheet) -> Paint {
    let background = Paint::Theme(Role::Background);
    if sheet.color_of(background) == sheet.under() {
        background
    } else {
        Paint::Fixed(sheet.under())
    }
}

/// The color of the words of a cell that say none: the style's, when decker does not give it by itself. In a
/// header decker writes for the accent: the color is always said.
fn text_color(sheet: &Sheet, look: &Look, is_header: bool) -> Option<Paint> {
    let color = look.color.and_then(|color| sheet.text_color(color));
    let plain = || sheet.plain.map_or(Paint::Theme(Role::Text), Paint::Fixed);
    color.or_else(|| is_header.then(plain))
}

/// Whether a cell says that some of its text is not bold: the bold of the style is not for it.
fn is_light(cell: Node<'_, '_>) -> bool {
    cell.descendants().any(|run| run.tag_name().name() == "rPr" && on(run, "b") == Some(false))
}

/// Takes out of a header what decker draws by itself: cells of the accent, and bold text of the color
/// read on it.
fn plain_header(texts: &mut [Text], fills: &mut Vec<CellFill>, colors: &Colors) {
    fills.retain(|fill| fill.row != 0 || colors.color(fill.color) != colors.accent);
    let head = Some(colors.on_accent());
    for text in texts {
        let mut inlines = text.inlines().to_vec();
        let is_plain = inlines.iter_mut().all(|inline| match &mut inline.kind {
            InlineKind::Run(run) if run.style.bold && run.style.color.map(|paint| colors.color(paint)) == head => {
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

/// The size of the text of a table that says none, in points: PowerPoint's.
const SIZE: f64 = 18.0;

/// The size that most characters have; the first one of those that are as many.
fn usual(sizes: &[(f64, usize)]) -> f64 {
    let count = |size: f64| sizes.iter().filter(|(own, _)| *own == size).map(|(_, count)| count).sum::<usize>();
    sizes.iter().map(|(size, _)| *size).rev().max_by_key(|size| count(*size)).unwrap_or(SIZE)
}

/// The four borders of a cell.
const SIDES: [&str; 4] = ["lnL", "lnR", "lnT", "lnB"];

/// The rule of a cell: its first border that is drawn.
fn rule(properties: Node<'_, '_>, sheet: &Sheet) -> Option<Stroke> {
    SIDES.iter().find_map(|side| {
        let line = child(properties, A, side)?;
        let color = sheet.scheme.softened(child(line, A, "solidFill")?)?;
        Some(Stroke { dash: dash(line), ..Stroke::new(color, number(line, "w").map_or(0.75, points)) })
    })
}
