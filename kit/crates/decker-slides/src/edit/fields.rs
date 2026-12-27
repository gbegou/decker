//! The fields of a footer: the slide number, the date, a line of words, put on every slide
//! that shares a layout, as PowerPoint's "Header and footer" does.
//!
//! A field is a text box of the layout (or theme) holding a variable (`{{slide}}`,
//! `{{date}}`): the typesetter fills the variables of a layout's texts for each slide
//! (`decker-typeset/src/slides/variables.rs`). A slide's own texts are printed as typed,
//! so a field always goes to the layout.

use decker_doc::Align;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{ElementAttrs, ElementKind};
use crate::geometry::Rect;
use crate::kinds::TextBox;
use crate::operation::Operation;
use crate::presentation::{Container, Presentation};
use crate::text::{Paragraph, TextBody, VerticalAlign};

/// A field of the footer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Field {
    /// The number of the slide and how many there are, at the bottom right.
    SlideNumber,
    /// The date of the presentation, at the bottom left.
    Date,
    /// Words of the person's choosing, in the middle of the bottom (the title of the
    /// presentation when empty).
    Footer(String),
}

impl Field {
    /// What the box says, with its variables.
    fn words(&self) -> String {
        match self {
            Field::SlideNumber => "{{slide}} / {{slides}}".to_string(),
            Field::Date => "{{date}}".to_string(),
            Field::Footer(words) if words.trim().is_empty() => "{{presentation}}".to_string(),
            Field::Footer(words) => words.clone(),
        }
    }

    /// Where it goes along the bottom of the slide, in fractions of its width, and how
    /// its lines are aligned.
    fn place(&self) -> (f64, f64, Align) {
        match self {
            Field::SlideNumber => (0.78, 0.18, Align::Right),
            Field::Date => (0.04, 0.18, Align::Left),
            Field::Footer(_) => (0.25, 0.5, Align::Center),
        }
    }
}

/// The layout (or theme) the fields of a selection go to: the one shown in the design
/// view, else the one of the slide shown.
fn design_of(presentation: &Presentation, selection: &Selection) -> Result<Container, EditError> {
    match selection.container(presentation) {
        Some(design @ (Container::Layout(_) | Container::Theme(_))) => Ok(design),
        Some(Container::Slide(id)) => {
            let slide = presentation.slide(id).ok_or(EditError::NoSlide(id))?;
            let name = slide.attrs.layout.clone().ok_or(EditError::Unfit(
                "This slide has no layout. Apply a layout \
             first.",
            ))?;
            Ok(if presentation.layout(&name).is_some() { Container::Layout(name) } else { Container::Theme(name) })
        }
        _ => Err(EditError::Unfit("Open a slide first.")),
    }
}

impl Editor<'_> {
    /// Adds a field to the footer of the layout of the slide shown (or of the layout or
    /// theme shown): every slide of that layout shows it. The selection stays.
    ///
    /// # Errors
    ///
    /// [`EditError::Unfit`] when no slide is shown, the slide uses no layout, or the
    /// layout has a box with these words already.
    pub fn add_field(&mut self, selection: &Selection, field: &Field) -> Result<Change, EditError> {
        let container = design_of(self.presentation, selection)?;
        let words = field.words();
        let elements = self.presentation.elements(&container).unwrap_or_default();
        let there = elements.iter().any(|element| match &element.kind {
            ElementKind::Text(text_box) => text_box.body.to_plain().contains(&words),
            _ => false,
        });
        if there {
            return Err(EditError::Unfit("The layout already has this field."));
        }
        let index = elements.len();
        let size = self.presentation.settings.size;
        let (x, width, align) = field.place();
        let rect = Rect::new(x * size.width, size.height * 0.92, width * size.width, size.height * 0.06);
        // The left is where a text stands anyway.
        let align = Some(align).filter(|align| *align != Align::Left);
        let paragraph = Paragraph { align, size: Some(14.0), ..Paragraph::plain(&words) };
        let body = TextBody { paragraphs: vec![paragraph], align: Some(VerticalAlign::Middle), ..TextBody::default() };
        let kind = ElementKind::Text(TextBox { body, ..TextBox::default() });
        let element = self.presentation.new_element(ElementAttrs { rect, ..ElementAttrs::default() }, kind);
        let operations = vec![Operation::InsertElement { container, index, element }];
        self.commit(transaction("Insert field", operations), selection.clone())
    }
}
