//! Elements: what is placed on a slide.
//!
//! An element is `Element { id, attrs, kind }`, like a block of a document: `attrs` holds
//! what any element has (its rectangle, its rotation, its builds), `kind` is one of named
//! structures (`kinds.rs`, `shape.rs`). The elements of a slide are drawn in order: the
//! first is at the back.

use decker_layout::unread::Unread;
use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::animation::{Appearance, Step};
use crate::geometry::Rect;
use crate::kinds::{
    Credits, Formula, Group, Outline, PictureBox, References, SymbolList, TableBox, TextBox, TypstBox, Video,
};
use crate::reveal::Reveal;
use crate::shape::{Shape, ShapeKind};

/// The identity of an element while the presentation is open.
///
/// Operations name an element by its id, never by its rank, so that they stay right when
/// elements are added or moved around it. Ids are given by the presentation
/// ([`crate::Presentation::new_element`]), never twice, and are not saved.
///
/// `ElementId(pub u64)` is a "newtype": a number wrapped in a type of its own, so that the
/// compiler refuses an element id where a slide id or another number is expected.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
pub struct ElementId(pub u64);

/// Something placed on a slide, a layout or a theme, or inside a group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Element {
    /// Its identity.
    pub id: ElementId,
    /// What any element has.
    pub attrs: ElementAttrs,
    /// What it is, with what belongs to that kind.
    pub kind: ElementKind,
}

/// What any element has, whatever its kind.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ElementAttrs {
    /// A name of the person's choosing, shown in the list of builds (PowerPoint keeps it
    /// in its selection pane); empty for none.
    pub name: String,
    /// Where it stands and how big it is: in points on a slide, in fractions of the group
    /// inside a group (see [`Rect`]).
    pub rect: Rect,
    /// How far it is rotated clockwise about its center, in degrees.
    pub rotation: f64,
    /// How it changes as the presenter clicks, in the order of their clicks.
    pub steps: Vec<Step>,
    /// That it comes part by part (a paragraph, a row a click); `None` for all at once.
    #[serde(default)]
    pub reveal: Option<Reveal>,
    /// The language of every text of the element (its paragraphs, cells, caption) that
    /// does not say its own, as a BCP 47 tag (`fr`, `en-GB`); `None` for the
    /// presentation's. The tag `zxx` means "no language": not checked, not hyphenated.
    /// It sits here and not on the text body because tables and pictures have texts
    /// too: one field answers "language of this box" for every kind.
    pub language: Option<String>,
    /// Kept where it is: the canvas does not move, resize or rotate it; it is still
    /// selected and changed in its panel. (`serde(default)`: a window or a script that
    /// does not know the field sends none, which is "not locked".)
    #[serde(default)]
    pub locked: bool,
    /// Left out of every page and of the canvas, as if it were not there; the list of the
    /// slide's elements shows it, to bring it back.
    #[serde(default)]
    pub hidden: bool,
    /// The fields decker does not know, those of its parts by their way: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// What an element is.
///
/// Each kind is a structure of its own, so that a field added to one kind touches that
/// structure, its reading and writing in the file, and what draws it; nothing else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ElementKind {
    /// A box of text.
    Text(TextBox),
    /// A picture from a file.
    Picture(PictureBox),
    /// A video, or an animated picture.
    Video(Video),
    /// A rectangle, an ellipse, a line, an arrow, a path; it may hold text.
    Shape(Shape),
    /// A table.
    Table(TableBox),
    /// A displayed formula.
    Formula(Formula),
    /// Typst markup: a drawing or a plot made with Typst's packages.
    Typst(TypstBox),
    /// The sections of the presentation, the current one stressed.
    Outline(Outline),
    /// The list of the entries cited.
    References(References),
    /// The credits of its pictures.
    Credits(Credits),
    /// The list of the notations it uses.
    Symbols(SymbolList),
    /// Elements moved, resized and built together.
    Group(Group),
}

/// Which text of an element: a place in a presentation's text is an element, a part and
/// an offset in that text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
// In TypeScript it is `SlidePart`: a window also knows the document's `Part`, and the two
// would be written to one file.
#[ts(rename = "SlidePart")]
#[schemars(rename = "SlidePart")]
pub enum Part {
    /// A paragraph of a text box or of a shape, counting from 0.
    Paragraph(usize),
    /// The text of a cell of a table. Rows and columns count from 0.
    Cell {
        /// The row.
        row: usize,
        /// The column.
        column: usize,
    },
    /// The caption of a table or of a picture.
    Caption,
}

impl ElementKind {
    /// A text of the element; `None` when it has no such part.
    pub fn text(&self, part: &Part) -> Option<&Text> {
        match (self, part) {
            (ElementKind::Text(text_box), Part::Paragraph(at)) => Some(&text_box.body.paragraphs.get(*at)?.text),
            (ElementKind::Shape(shape), Part::Paragraph(at)) => Some(&shape.body.paragraphs.get(*at)?.text),
            (ElementKind::Table(table), Part::Cell { row, column }) => table.table.cell(*row, *column),
            (ElementKind::Table(table), Part::Caption) => Some(&table.table.caption),
            (ElementKind::Picture(picture), Part::Caption) => Some(&picture.picture.caption),
            _ => None,
        }
    }

    /// Every text of the element, in reading order: its paragraphs, the cells of a table
    /// row by row then its caption, a picture's caption. None for the other kinds.
    pub fn parts(&self) -> Vec<Part> {
        match self {
            ElementKind::Text(text_box) => (0..text_box.body.paragraphs.len()).map(Part::Paragraph).collect(),
            ElementKind::Shape(shape) => (0..shape.body.paragraphs.len()).map(Part::Paragraph).collect(),
            ElementKind::Table(table) => {
                let mut parts = Vec::new();
                for (row, cells) in table.table.rows.iter().enumerate() {
                    parts.extend((0..cells.len()).map(|column| Part::Cell { row, column }));
                }
                parts.push(Part::Caption);
                parts
            }
            ElementKind::Picture(_) => vec![Part::Caption],
            _ => Vec::new(),
        }
    }

    /// Whether the element is a surface with no paragraph yet: a shape just drawn. Typing in it
    /// makes its first one, so a caret can be there although there is no text. A line is no
    /// surface: words on it would cross it.
    pub fn is_blank(&self) -> bool {
        match self {
            ElementKind::Text(text_box) => text_box.body.paragraphs.is_empty(),
            ElementKind::Shape(shape) => {
                shape.body.paragraphs.is_empty() && !matches!(shape.kind, ShapeKind::Line | ShapeKind::Arrow)
            }
            _ => false,
        }
    }

    /// A text of the element, lent for changing; `None` when it has no such part.
    pub fn text_mut(&mut self, part: &Part) -> Option<&mut Text> {
        match (self, part) {
            (ElementKind::Text(text_box), Part::Paragraph(at)) => {
                Some(&mut text_box.body.paragraphs.get_mut(*at)?.text)
            }
            (ElementKind::Shape(shape), Part::Paragraph(at)) => Some(&mut shape.body.paragraphs.get_mut(*at)?.text),
            (ElementKind::Table(table), Part::Cell { row, column }) => table.table.cell_mut(*row, *column),
            (ElementKind::Table(table), Part::Caption) => Some(&mut table.table.caption),
            (ElementKind::Picture(picture), Part::Caption) => Some(&mut picture.picture.caption),
            _ => None,
        }
    }

    /// The elements the kind holds: those of a group; none for every other kind.
    pub fn children(&self) -> &[Element] {
        match self {
            ElementKind::Group(group) => &group.elements,
            _ => &[],
        }
    }

    /// What kind of element this is, in a word, for a label or a message.
    pub fn word(&self) -> &'static str {
        match self {
            ElementKind::Text(_) => "Text",
            ElementKind::Picture(_) => "Picture",
            ElementKind::Video(_) => "Video",
            ElementKind::Shape(_) => "Shape",
            ElementKind::Table(_) => "Table",
            ElementKind::Formula(_) => "Formula",
            ElementKind::Typst(typst) if typst.is_chart() => "Chart",
            ElementKind::Typst(_) => "Typst",
            ElementKind::Outline(_) => "Outline",
            ElementKind::References(_) => "Bibliography",
            ElementKind::Credits(_) => "Picture credits",
            ElementKind::Symbols(_) => "Symbols",
            ElementKind::Group(_) => "Group",
        }
    }
}

impl Element {
    /// The ids of this element and of every element inside it, at any depth.
    pub fn ids(&self) -> Vec<ElementId> {
        let mut ids = vec![self.id];
        for child in self.kind.children() {
            ids.extend(child.ids());
        }
        ids
    }

    /// The click of the last build of the element (its steps, its parts revealed, the
    /// builds of the elements of a group): how many clicks it takes to show it all (0
    /// when it does not change).
    pub fn last_step(&self) -> u32 {
        let own = self.attrs.steps.iter().map(|step| step.at);
        let inside = self.kind.children().iter().map(Element::last_step);
        own.chain(inside).max().unwrap_or(0).max(self.last_reveal())
    }

    /// How the element looks at a click (see [`Appearance::at`]).
    pub fn appearance_at(&self, click: u32) -> Appearance {
        Appearance::at(self.attrs.rect, self.attrs.rotation, &self.attrs.steps, click)
    }

    /// A label for a list such as the builds of a slide: the element's name, else its
    /// kind and the start of its text.
    pub fn label(&self) -> String {
        if !self.attrs.name.is_empty() {
            return self.attrs.name.clone();
        }
        let first = |body: &crate::text::TextBody| {
            body.paragraphs.first().map_or_else(String::new, |paragraph| paragraph.text.to_words())
        };
        let start = match &self.kind {
            ElementKind::Text(text_box) => first(&text_box.body),
            ElementKind::Shape(shape) => first(&shape.body),
            ElementKind::Formula(formula) => formula.source.clone(),
            _ => String::new(),
        };
        // The first line, cut at 24 characters: enough to recognize it.
        let line = start.lines().next().unwrap_or_default().trim();
        if line.is_empty() {
            return self.kind.word().to_string();
        }
        let short: String = line.chars().take(24).collect();
        let more = if short.len() < line.len() { "…" } else { "" };
        format!("{} “{short}{more}”", self.kind.word())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextBody;

    /// An element with no id that matters.
    fn element(kind: ElementKind) -> Element {
        Element { id: ElementId(1), attrs: ElementAttrs::default(), kind }
    }

    #[test]
    fn a_label_is_the_name_else_the_kind_and_the_start_of_the_text() {
        let long =
            TextBox { body: TextBody::plain(&["A title much longer than a label", "more"]), ..TextBox::default() };
        let mut text = element(ElementKind::Text(long));
        assert_eq!(text.label(), "Text “A title much longer than…”");
        text.attrs.name = "Title".into();
        assert_eq!(text.label(), "Title");
        assert_eq!(element(ElementKind::Group(Group::default())).label(), "Group");
    }

    #[test]
    fn texts_are_found_by_their_part() {
        let text = element(ElementKind::Text(TextBox { body: TextBody::plain(&["One", "Two"]), ..TextBox::default() }));
        assert_eq!(text.kind.text(&Part::Paragraph(1)).map(Text::to_plain), Some("Two".into()));
        assert_eq!(text.kind.text(&Part::Paragraph(2)), None);
        assert_eq!(text.kind.text(&Part::Caption), None);
    }
}
