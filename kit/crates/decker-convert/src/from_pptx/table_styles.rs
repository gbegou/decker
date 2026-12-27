//! The styles of PowerPoint's tables: the colors a table has without any cell saying so.
//!
//! A table made in PowerPoint has cells without colors, and names a style (`a:tableStyleId`) that
//! `ppt/tableStyles.xml` describes: a look for the whole table (`a:wholeTbl`), and others over it for one row in two
//! (`a:band1H`), the first row, the last column… The table says which of them are on (`firstRow`, `bandRow`).
//!
//! PowerPoint describes in the file each style the file uses. Other programs (python-pptx) name the style
//! every new table has without describing it: that one, in its seven colors, is known here.
//!
//! The colors of a style are those of the theme, made paler or see-through. They stay colors of the theme
//! (`accent+80`), so that the table follows when the theme changes; the nearest shade decker has is taken.

use decker_slides::Stroke;
use decker_text::Paint;
use roxmltree::Node;

use super::shapes::dash;
use super::xml::{child, number, on, points, A};
use super::Sheet;

/// The styles that give no color: "No Style, No Grid" and "No Style, Table Grid" (whose lines are the
/// text's color, and are described in the file like the others).
const PLAIN: [&str; 1] = ["{2D5ABB26-0587-4C30-8999-92F81FD0307C}"];

/// "Medium Style 2", which every new table has, in its seven colors: that of the text, then the
/// accents.
const MEDIUM: [(&str, &str); 7] = [
    ("{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}", "dk1"),
    ("{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}", "accent1"),
    ("{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}", "accent2"),
    ("{F5AB1C69-6EDB-4FF4-983F-18BD219EF322}", "accent3"),
    ("{00A15C55-8517-42AA-B614-E9B94910E393}", "accent4"),
    ("{7DF18680-E054-41AD-8BC1-D1AEF772440D}", "accent5"),
    ("{93296810-A885-4BE3-A3E7-6D5BEEA58F35}", "accent6"),
];

/// "Medium Style 2" as PowerPoint describes it, without the lines that separate the header. `COLOR` stands for
/// its color.
const MEDIUM_STYLE: &str = r#"<a:tblStyle xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
<a:wholeTbl><a:tcTxStyle><a:schemeClr val="dk1"/></a:tcTxStyle><a:tcStyle><a:tcBdr>
<a:insideH><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:insideH></a:tcBdr>
<a:fill><a:solidFill><a:schemeClr val="COLOR"><a:tint val="20000"/></a:schemeClr></a:solidFill></a:fill></a:tcStyle></a:wholeTbl>
<a:band1H><a:tcStyle><a:fill><a:solidFill><a:schemeClr val="COLOR"><a:tint val="40000"/></a:schemeClr></a:solidFill></a:fill></a:tcStyle></a:band1H>
<a:band1V><a:tcStyle><a:fill><a:solidFill><a:schemeClr val="COLOR"><a:tint val="40000"/></a:schemeClr></a:solidFill></a:fill></a:tcStyle></a:band1V>
<a:lastCol><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:fill><a:solidFill><a:schemeClr val="COLOR"/></a:solidFill></a:fill></a:tcStyle></a:lastCol>
<a:firstCol><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:fill><a:solidFill><a:schemeClr val="COLOR"/></a:solidFill></a:fill></a:tcStyle></a:firstCol>
<a:lastRow><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:fill><a:solidFill><a:schemeClr val="COLOR"/></a:solidFill></a:fill></a:tcStyle></a:lastRow>
<a:firstRow><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:fill><a:solidFill><a:schemeClr val="COLOR"/></a:solidFill></a:fill></a:tcStyle></a:firstRow>
</a:tblStyle>"#;

/// The look a style gives a cell.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Look {
    /// The color inside: `Some(None)` when the style says that there is none.
    pub fill: Option<Option<Paint>>,
    /// The color of the text.
    pub color: Option<Paint>,
    /// Whether the text is bold.
    pub bold: Option<bool>,
}

impl Look {
    /// This look, with what it does not say taken from the one under it.
    fn over(self, under: Look) -> Look {
        Look { fill: self.fill.or(under.fill), color: self.color.or(under.color), bold: self.bold.or(under.bold) }
    }

    /// The look of one part of a style (`a:firstRow`).
    fn read(part: Node<'_, '_>, sheet: &Sheet) -> Look {
        let text = child(part, A, "tcTxStyle");
        let own = child(part, A, "tcStyle");
        // A color of its own, or one that goes through the fills of the theme.
        let fill = own.and_then(|own| child(own, A, "fill")).map(|fill| {
            let solid = fill.children().find(|kind| kind.is_element() && kind.tag_name().name() != "noFill");
            solid.and_then(|solid| sheet.scheme.softened(solid))
        });
        let fill = fill.or_else(|| {
            let reference = child(own?, A, "fillRef").filter(|fill| number(*fill, "idx").unwrap_or(0.0) > 0.0)?;
            Some(sheet.scheme.softened(reference))
        });
        Look {
            fill,
            color: text.and_then(|text| sheet.scheme.softened(text)),
            bold: text.and_then(|text| text.attribute("b")).map(|bold| bold == "on"),
        }
    }
}

/// Which parts of its style a table asks for (`a:tblPr`).
#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)] // One for each attribute of the file.
struct Asked {
    /// The first row has its own look.
    first_row: bool,
    /// The last row.
    last_row: bool,
    /// The first column.
    first_column: bool,
    /// The last column.
    last_column: bool,
    /// One row in two has another color.
    rows: bool,
    /// One column in two.
    columns: bool,
}

/// The style of a table, as the table uses it.
#[derive(Debug, Clone, Default)]
pub(super) struct TableStyle {
    /// The parts the table asks for.
    asked: Asked,
    /// The looks of the parts of the style, by name.
    parts: Vec<(String, Look)>,
    /// The lines inside the table.
    pub stroke: Option<Stroke>,
    /// How many rows and columns the table has.
    size: (usize, usize),
}

impl TableStyle {
    /// The style of a table, from its properties (`a:tblPr`), for a table of `size` (rows, columns). `described`
    /// is the part of the file with the styles. Gives also whether the style is one nothing is known of.
    pub(super) fn of(
        properties: Option<Node<'_, '_>>,
        described: &str,
        sheet: &Sheet,
        size: (usize, usize),
    ) -> (TableStyle, bool) {
        let asks = |name: &str| properties.and_then(|properties| on(properties, name)) == Some(true);
        let asked = Asked {
            first_row: asks("firstRow"),
            last_row: asks("lastRow"),
            first_column: asks("firstCol"),
            last_column: asks("lastCol"),
            rows: asks("bandRow"),
            columns: asks("bandCol"),
        };
        let mut style = TableStyle { asked, size, ..TableStyle::default() };
        if let Some(own) = properties.and_then(|properties| child(properties, A, "tableStyle")) {
            style.read(own, sheet);
            return (style, false);
        }
        let id = properties.and_then(|properties| child(properties, A, "tableStyleId")).and_then(|id| id.text());
        let Some(id) = id.map(str::trim) else { return (style, false) };
        let tree = roxmltree::Document::parse(described).ok();
        let found = tree.as_ref().and_then(|tree| {
            tree.root_element()
                .children()
                .find(|one| one.attribute("styleId").is_some_and(|own| own.eq_ignore_ascii_case(id)))
        });
        if let Some(found) = found {
            style.read(found, sheet);
            return (style, false);
        }
        let medium = MEDIUM.iter().find(|(known, _)| known.eq_ignore_ascii_case(id));
        if let Some((_, color)) = medium {
            let text = MEDIUM_STYLE.replace("COLOR", color);
            if let Ok(tree) = roxmltree::Document::parse(&text) {
                style.read(tree.root_element(), sheet);
            }
        }
        (style, medium.is_none() && !PLAIN.iter().any(|plain| plain.eq_ignore_ascii_case(id)))
    }

    /// Reads the parts of a style and its lines.
    fn read(&mut self, style: Node<'_, '_>, sheet: &Sheet) {
        for part in style.children().filter(Node::is_element) {
            let name = part.tag_name().name();
            self.parts.push((name.to_string(), Look::read(part, sheet)));
            if name == "wholeTbl" {
                let borders = child(part, A, "tcStyle").and_then(|own| child(own, A, "tcBdr"));
                self.stroke = borders.and_then(|borders| inside(borders, sheet));
            }
        }
    }

    /// How many columns the table has.
    pub(super) fn columns(&self) -> usize {
        self.size.1
    }

    /// Whether the first row is a header.
    pub(super) fn has_header(&self) -> bool {
        self.asked.first_row
    }

    /// The look of a cell: what the parts it is in say, the first row over the first column, both over one row
    /// in two, all over the whole table.
    pub(super) fn at(&self, row: usize, column: usize) -> Look {
        let Asked { first_row, last_row, first_column, last_column, rows, columns } = self.asked;
        let first = first_row && row == 0;
        let last = last_row && row + 1 == self.size.0;
        let left = first_column && column == 0;
        let right = last_column && column + 1 == self.size.1;
        // The rows are counted from the first that is not the header.
        let band = |at: usize, header: bool| at.checked_sub(usize::from(header)).map(|at| at % 2 == 0);
        let across = band(row, first_row).filter(|_| rows && !last);
        let down = band(column, first_column).filter(|_| columns && !right);
        let names = [
            ("nwCell", first && left),
            ("neCell", first && right),
            ("swCell", last && left),
            ("seCell", last && right),
            ("firstRow", first),
            ("lastRow", last),
            ("firstCol", left),
            ("lastCol", right),
            ("band1V", down == Some(true)),
            ("band2V", down == Some(false)),
            ("band1H", across == Some(true)),
            ("band2H", across == Some(false)),
            ("wholeTbl", true),
        ];
        names.iter().filter(|(_, is_in)| *is_in).fold(Look::default(), |look, (name, _)| {
            let part = self.parts.iter().find(|(own, _)| own == name);
            part.map_or(look, |(_, under)| look.over(*under))
        })
    }
}

/// The lines inside a table, from the borders of its style: decker has one line for all, the first of those
/// between the rows and between the columns.
fn inside(borders: Node<'_, '_>, sheet: &Sheet) -> Option<Stroke> {
    ["insideH", "insideV"].iter().find_map(|name| {
        let side = child(borders, A, name)?;
        if let Some(line) = child(side, A, "ln") {
            let color = sheet.scheme.softened(child(line, A, "solidFill")?)?;
            return Some(Stroke { dash: dash(line), ..Stroke::new(color, number(line, "w").map_or(0.75, points)) });
        }
        let reference = child(side, A, "lnRef").filter(|line| number(*line, "idx").unwrap_or(0.0) > 0.0)?;
        Some(Stroke::new(sheet.scheme.softened(reference)?, 0.75))
    })
}
