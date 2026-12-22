//! New elements: the Insert menu.
//!
//! Each kind of element comes with a content and a rectangle that suit it, as the old
//! editor gave them, in fractions of the slide so that they suit any size of slide. A
//! window that knows better (a picture dropped at a point, a box drawn with the mouse)
//! gives its own rectangle.

use decker_doc::{Picture, Table};
use decker_text::{Color, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{transaction, Change, EditError, Editor, Position, Selection};
use crate::element::{ElementAttrs, ElementKind};
use crate::geometry::{Point, Rect, Size};
use crate::kinds::{Formula, Outline, PictureBox, References, TableBox, TextBox, TypstBox, Video};
use crate::operation::Operation;
use crate::presentation::{Container, Presentation};
use crate::shape::{PathNode, Polygon, Shape, ShapeKind};
use crate::style::Stroke;
use crate::text::{Paragraph, TextBody};

/// The colour of a new shape when the theme has no accent: a calm blue.
const BLUE: Color = Color { red: 0x3F, green: 0x74, blue: 0xE0 };

/// The most rows and columns a new table is given: more is a table for a document.
const LARGEST_TABLE: (usize, usize) = (30, 12);

/// What kind of element to add.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum NewElement {
    /// A text box with one empty paragraph; the caret is put in it.
    Text,
    /// A shape of a kind, in the accent colour of the slide's theme.
    Shape(ShapeKind),
    /// A ready-made outline (a triangle, a star, a callout), as a closed path in the
    /// accent colour.
    Polygon(Polygon),
    /// A table, its first row a header row naming the columns.
    Table {
        /// How many rows, from 1 to 30.
        rows: usize,
        /// How many columns, from 1 to 12.
        columns: usize,
    },
    /// A picture from a file of the presentation's folder.
    Picture {
        /// The file, relative to the folder.
        source: String,
    },
    /// A video from a file of the presentation's folder.
    Video {
        /// The file, relative to the folder.
        source: String,
    },
    /// A formula, in Typst's math.
    Formula {
        /// The formula; empty to start from nothing.
        source: String,
    },
    /// Typst markup.
    Typst {
        /// The markup.
        source: String,
    },
    /// A plan of the sections.
    Outline,
    /// The list of the works cited.
    References,
    /// Any content, as given: a path just drawn, an element from a picker. Boxed (kept
    /// behind a pointer) because a content is large and would make every value as large.
    Kind(Box<ElementKind>),
}

/// A rectangle in fractions of a slide, put in points.
fn part_of(size: Size, x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect::new(x * size.width, y * size.height, width * size.width, height * size.height)
}

/// The colour that stands out on a slide: its theme's accent, else blue.
pub(super) fn accent(presentation: &Presentation, container: &Container) -> Color {
    let layout = match container {
        Container::Slide(slide) => presentation.slide(*slide).and_then(|slide| presentation.layout_of(slide)),
        _ => None,
    };
    layout.and_then(|layout| layout.style.accent).unwrap_or(BLUE)
}

/// A shape of a kind: filled for a surface, a line for a line. A path starts as a
/// triangle, to be reshaped.
fn shape(kind: ShapeKind, size: Size, color: Color) -> (Rect, ElementKind) {
    let filled = Shape { kind, fill: Some(color), ..Shape::default() };
    let (rect, shape) = match kind {
        ShapeKind::Rectangle => (part_of(size, 0.35, 0.35, 0.3, 0.3), filled),
        ShapeKind::Ellipse => (part_of(size, 0.4, 0.35, 0.2, 0.3), filled),
        ShapeKind::Line | ShapeKind::Arrow => {
            let line = Shape { kind, stroke: Some(Stroke { color, width: 3.0 }), ..Shape::default() };
            (part_of(size, 0.35, 0.5, 0.3, 0.0), line)
        }
        ShapeKind::Path => {
            let corner = |x: f64, y: f64| PathNode { point: Point { x, y }, ..PathNode::default() };
            let path = vec![corner(0.5, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)];
            (part_of(size, 0.4, 0.35, 0.2, 0.3), Shape { path, closed: true, ..filled })
        }
    };
    (rect, ElementKind::Shape(shape))
}

/// A table with its first row naming the columns, as tall as its rows need.
fn table(rows: usize, columns: usize, size: Size) -> (Rect, ElementKind) {
    let rows = rows.clamp(1, LARGEST_TABLE.0);
    let columns = columns.clamp(1, LARGEST_TABLE.1);
    let mut table = Table::new(rows, columns);
    for (column, cell) in table.rows[0].iter_mut().enumerate() {
        *cell = Text::plain(&format!("Column {}", column + 1));
    }
    table.header_rows = 1;
    // 36 points a row, up to most of the slide.
    let height = (rows as f64 * 36.0).min(size.height * 0.7);
    let rect = Rect::new(size.width * 0.15, (size.height - height) / 2.0, size.width * 0.7, height);
    (rect, ElementKind::Table(TableBox { table, ..TableBox::default() }))
}

/// The content of a new element and the rectangle it suits on a slide of a size.
fn made(what: NewElement, size: Size, color: Color) -> (Rect, ElementKind) {
    match what {
        NewElement::Text => {
            let body = TextBody { paragraphs: vec![Paragraph::default()], ..TextBody::default() };
            (part_of(size, 0.1, 0.4, 0.8, 0.15), ElementKind::Text(TextBox { body, ..TextBox::default() }))
        }
        NewElement::Shape(kind) => shape(kind, size, color),
        NewElement::Polygon(polygon) => {
            let outline = Shape {
                kind: ShapeKind::Path,
                path: polygon.path(),
                closed: true,
                fill: Some(color),
                ..Shape::default()
            };
            // A callout and an arrow are wider than tall; the others fit a square.
            let wide = matches!(polygon, Polygon::Callout | Polygon::BlockArrow);
            let (width, height) = if wide { (0.3, 0.25) } else { (0.2 * size.height / size.width, 0.2) };
            (part_of(size, 0.5 - width / 2.0, 0.4, width, height), ElementKind::Shape(outline))
        }
        NewElement::Table { rows, columns } => table(rows, columns, size),
        NewElement::Picture { source } => {
            let picture = Picture { source, ..Picture::default() };
            (part_of(size, 0.25, 0.2, 0.5, 0.6), ElementKind::Picture(PictureBox { picture, ..PictureBox::default() }))
        }
        NewElement::Video { source } => {
            // Half the slide across, at the 16:9 of most videos, in the middle.
            let (width, height) = (size.width * 0.5, size.width * 0.5 * 9.0 / 16.0);
            let rect = Rect::new((size.width - width) / 2.0, (size.height - height) / 2.0, width, height);
            (rect, ElementKind::Video(Video { source, ..Video::default() }))
        }
        NewElement::Formula { source } => {
            (part_of(size, 0.25, 0.4, 0.5, 0.2), ElementKind::Formula(Formula { source, ..Formula::default() }))
        }
        NewElement::Typst { source } => (part_of(size, 0.2, 0.2, 0.6, 0.6), ElementKind::Typst(TypstBox { source })),
        NewElement::Outline => {
            let outline = Outline { size: Some(28.0), ..Outline::default() };
            (part_of(size, 0.15, 0.2, 0.7, 0.65), ElementKind::Outline(outline))
        }
        NewElement::References => {
            (part_of(size, 0.08, 0.22, 0.84, 0.7), ElementKind::References(References::default()))
        }
        NewElement::Kind(kind) => (part_of(size, 0.25, 0.25, 0.5, 0.5), *kind),
    }
}

impl Editor<'_> {
    /// Adds an element in front of the others of the slide shown (or the layout, or the
    /// theme), at `rect` or where its kind suits. The new element is selected after; a
    /// new text box gets the caret.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no slide is shown.
    pub fn insert_element(
        &mut self,
        selection: &Selection,
        what: NewElement,
        rect: Option<Rect>,
    ) -> Result<Change, EditError> {
        let container = selection.container(self.presentation).ok_or(EditError::Unfit("a slide to be shown"))?;
        let index = self.presentation.elements(&container).map_or(0, <[_]>::len);
        let is_text = what == NewElement::Text;
        let color = accent(self.presentation, &container);
        let (suited, kind) = made(what, self.presentation.settings.size, color);
        let attrs = ElementAttrs { rect: rect.unwrap_or(suited), ..ElementAttrs::default() };
        let element = self.presentation.new_element(attrs, kind);
        let id = element.id;
        let name = format!("Insert {}", element.kind.word().to_lowercase());
        let after = if is_text {
            Selection::caret(Position::paragraph(id, 0, 0))
        } else {
            Selection::elements(container.clone(), vec![id])
        };
        let operations = vec![Operation::InsertElement { container, index, element }];
        self.commit(transaction(&name, operations), after)
    }
}
