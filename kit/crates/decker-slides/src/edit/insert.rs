//! New elements: the Insert menu.
//!
//! Each kind of element comes with a content and a rectangle that suit it, as the old
//! editor gave them, in fractions of the slide so that they suit any size of slide. A
//! window that knows better (a picture dropped at a point, a box drawn with the mouse)
//! gives its own rectangle.

use decker_doc::{Picture, Table};
use decker_text::{Paint, Role};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::room::room;
use super::{transaction, Change, EditError, Editor, Position, Selection};
use crate::element::{ElementAttrs, ElementKind, Part};
use crate::geometry::{Point, Rect, Size};
use crate::kinds::{Credits, Formula, Outline, PictureBox, References, SymbolList, TableBox, TextBox, TypstBox, Video};
use crate::operation::Operation;
use crate::shape::{ellipse_area, PathNode, Polygon, Shape, ShapeKind};
use crate::style::Stroke;
use crate::text::{Paragraph, TextBody, VerticalAlign};

/// The most rows and columns a new table is given: more is a table for a document.
const LARGEST_TABLE: (usize, usize) = (30, 12);

/// What kind of element to add.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum NewElement {
    /// A text box with one empty paragraph; the caret is put in it.
    Text,
    /// A shape of a kind, in the accent color of the slide's theme, or a tone of it that is seen on the
    /// background.
    Shape(ShapeKind),
    /// A ready-made outline (a triangle, a star, a callout), as a closed path in the
    /// same color.
    Polygon(Polygon),
    /// A table of empty cells, its first row a header row; the caret is put in its first cell.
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
        /// The size of the picture itself, so that its box has its proportions. The program
        /// that has the files fills it in; `None` when nobody could tell.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        size: Option<Size>,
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
    /// An outline of the sections.
    Outline,
    /// The list of the entries cited.
    References,
    /// The list of the credits of the pictures.
    Credits,
    /// The list of the notations used.
    Symbols,
    /// Any content, as given: a path just drawn, an element from a picker. Boxed (kept
    /// behind a pointer) because a content is large and would make every value as large.
    Kind(Box<ElementKind>),
}

/// A rectangle in fractions of a slide, put in points.
fn part_of(size: Size, x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect::new(x * size.width, y * size.height, width * size.width, height * size.height)
}

/// A body with no words yet, whose words will be half way down.
fn in_the_middle() -> TextBody {
    TextBody { align: Some(VerticalAlign::Middle), ..TextBody::default() }
}

/// A shape of a kind: filled for a surface, with its words in the middle, a line for a line, of a color.
/// A path starts as a triangle, to be reshaped.
fn shape(kind: ShapeKind, size: Size, paint: Paint) -> (Rect, ElementKind) {
    let filled = Shape { kind, fill: Some(paint), body: in_the_middle(), ..Shape::default() };
    let (rect, shape) = match kind {
        ShapeKind::Rectangle => (part_of(size, 0.35, 0.35, 0.3, 0.3), filled),
        ShapeKind::Ellipse => (part_of(size, 0.4, 0.35, 0.2, 0.3), Shape { area: Some(ellipse_area()), ..filled }),
        ShapeKind::Line | ShapeKind::Arrow => {
            let line = Shape { kind, stroke: Some(Stroke::new(paint, 3.0)), ..Shape::default() };
            (part_of(size, 0.35, 0.5, 0.3, 0.0), line)
        }
        ShapeKind::Path => {
            let corner = |x: f64, y: f64| PathNode { point: Point { x, y }, ..PathNode::default() };
            let path = vec![corner(0.5, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)];
            (
                part_of(size, 0.4, 0.35, 0.2, 0.3),
                Shape { path, closed: true, area: Some(Polygon::Triangle.area()), ..filled },
            )
        }
    };
    (rect, ElementKind::Shape(shape))
}

/// A table with its first row naming the columns, as tall as its rows need.
fn table(rows: usize, columns: usize, size: Size) -> (Rect, ElementKind) {
    let rows = rows.clamp(1, LARGEST_TABLE.0);
    let columns = columns.clamp(1, LARGEST_TABLE.1);
    let mut table = Table::new(rows, columns);
    table.header_rows = 1;
    // 36 points a row, up to most of the slide.
    let height = (rows as f64 * 36.0).min(size.height * 0.7);
    let rect = Rect::new(size.width * 0.15, (size.height - height) / 2.0, size.width * 0.7, height);
    (rect, ElementKind::Table(TableBox { table, ..TableBox::default() }))
}

/// The content of a new element and the rectangle it suits on a slide of a size. `paint`: the color of a shape.
fn made(what: NewElement, size: Size, paint: Paint) -> (Rect, ElementKind) {
    match what {
        NewElement::Text => {
            let body = TextBody { paragraphs: vec![Paragraph::default()], ..TextBody::default() };
            (part_of(size, 0.1, 0.4, 0.8, 0.15), ElementKind::Text(TextBox { body, ..TextBox::default() }))
        }
        NewElement::Shape(kind) => shape(kind, size, paint),
        NewElement::Polygon(polygon) => {
            let outline = Shape {
                kind: ShapeKind::Path,
                path: polygon.path(),
                closed: true,
                area: Some(polygon.area()),
                fill: Some(paint),
                body: in_the_middle(),
                ..Shape::default()
            };
            // A callout and an arrow are wider than tall; the others fit a square.
            let wide = matches!(polygon, Polygon::Callout | Polygon::BlockArrow);
            let (width, height) = if wide { (0.3, 0.25) } else { (0.2 * size.height / size.width, 0.2) };
            (part_of(size, 0.5 - width / 2.0, 0.4, width, height), ElementKind::Shape(outline))
        }
        NewElement::Table { rows, columns } => table(rows, columns, size),
        NewElement::Picture { source, size: own } => {
            let picture = Picture { source, ..Picture::default() };
            (picture_rect(own, size), ElementKind::Picture(PictureBox { picture, ..PictureBox::default() }))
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
        NewElement::Credits => (part_of(size, 0.08, 0.22, 0.84, 0.7), ElementKind::Credits(Credits::default())),
        NewElement::Symbols => (part_of(size, 0.08, 0.22, 0.84, 0.7), ElementKind::Symbols(SymbolList::default())),
        NewElement::Kind(kind) => {
            let place = match &*kind {
                // As a new one of as many rows.
                ElementKind::Table(own) => table(own.table.rows.len(), own.table.columns.len(), size).0,
                _ => part_of(size, 0.25, 0.25, 0.5, 0.5),
            };
            (place, *kind)
        }
    }
}

/// Where an element of a kind stands on a slide when nobody said where: as one just inserted, a
/// bare line across the middle.
pub(crate) fn usual_place(kind: &ElementKind, size: Size) -> Rect {
    let as_new = match kind {
        ElementKind::Text(_) => NewElement::Text,
        ElementKind::Shape(own) => NewElement::Shape(own.kind),
        ElementKind::Table(own) => NewElement::Table { rows: own.table.rows.len(), columns: own.table.columns.len() },
        ElementKind::Picture(_) => NewElement::Picture { source: String::new(), size: None },
        ElementKind::Video(_) => NewElement::Video { source: String::new() },
        ElementKind::Formula(_) => NewElement::Formula { source: String::new() },
        ElementKind::Typst(_) => NewElement::Typst { source: String::new() },
        ElementKind::Outline(_) => NewElement::Outline,
        ElementKind::References(_) => NewElement::References,
        ElementKind::Credits(_) => NewElement::Credits,
        ElementKind::Symbols(_) => NewElement::Symbols,
        ElementKind::Group(_) => return part_of(size, 0.25, 0.25, 0.5, 0.5),
    };
    made(as_new, size, Paint::Theme(Role::Accent)).0
}

/// The rectangle of a picture in the middle of a slide: its own size, made smaller to take
/// at most half the width and six tenths of the height.
fn picture_rect(own: Option<Size>, slide: Size) -> Rect {
    let most = part_of(slide, 0.25, 0.2, 0.5, 0.6);
    let Some(own) = own.filter(|own| own.width > 0.0 && own.height > 0.0) else { return most };
    let scale = (most.width / own.width).min(most.height / own.height).min(1.0);
    let (width, height) = (own.width * scale, own.height * scale);
    Rect::new((slide.width - width) / 2.0, (slide.height - height) / 2.0, width, height)
}

impl Editor<'_> {
    /// Adds an element in front of the others of the slide shown (or the layout, or the
    /// theme), at `rect` or where there is room for it near where its kind suits (see
    /// `room.rs`): a picture or a table takes the empty text place of the slide. The new element is selected after; a
    /// new text box gets the caret, and a new table in its first cell.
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
        let container = selection.container(self.presentation).ok_or(EditError::Unfit("Open a slide first."))?;
        let typed_in = match &what {
            NewElement::Text => Some(Part::Paragraph(0)),
            NewElement::Table { .. } => Some(Part::Cell { row: 0, column: 0 }),
            _ => None,
        };
        let (suited, kind) = made(what, self.presentation.settings.size, self.presentation.accent_on(&container));
        // A person or a program that chose a place gets it; else the new element looks for one.
        let (place, taken) =
            rect.map_or_else(|| room(self.presentation, &container, &kind, suited), |rect| (rect, None));
        let attrs = ElementAttrs { rect: place, ..ElementAttrs::default() };
        let element = self.presentation.new_element(attrs, kind);
        let id = element.id;
        let name = match &element.kind {
            // Typst is a name.
            ElementKind::Typst(typst) if !typst.is_chart() => "Insert Typst drawing".to_string(),
            kind => format!("Insert {}", kind.word().to_lowercase()),
        };
        let after = match typed_in {
            Some(part) => Selection::caret(Position { element: id, part, offset: 0 }),
            None => Selection::elements(container.clone(), vec![id]),
        };
        let mut operations: Vec<Operation> =
            taken.into_iter().map(|element| Operation::RemoveElement { element }).collect();
        let index = self.presentation.elements(&container).map_or(0, <[_]>::len) - operations.len();
        operations.push(Operation::InsertElement { container, index, element });
        self.commit(transaction(&name, operations), after)
    }
}
