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
use crate::element::{Element, ElementAttrs, ElementKind};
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

/// Whether a text has one of the variables of a name between its braces, alone or joined with others:
/// `{{presentation}} — {{slide}}`, `{{section, " | ", slide}}`.
fn has_variable(text: &str, name: &str) -> bool {
    // What follows each `{{`, up to its `}}`.
    let inside = text.split("{{").skip(1).filter_map(|rest| rest.split_once("}}"));
    inside.flat_map(|(names, _)| names.split(',')).any(|one| one.trim() == name)
}

/// Whether one of these elements, or one grouped in them, says what a field would say. The variable is looked for
/// and not the exact words: a foot that prints "On tides — 3 / 12" has the number of the slide.
fn say_already(elements: &[Element], field: &Field) -> bool {
    let says = |body: &TextBody| {
        let text = body.to_plain();
        match field {
            Field::SlideNumber => has_variable(&text, "slide"),
            Field::Date => has_variable(&text, "date"),
            Field::Footer(_) => text.contains(&field.words()),
        }
    };
    elements.iter().any(|element| match &element.kind {
        ElementKind::Text(text_box) => says(&text_box.body),
        ElementKind::Shape(shape) => says(&shape.body),
        ElementKind::Group(group) => say_already(&group.elements, field),
        _ => false,
    })
}

/// What keeps a field from being added to a design, as a sentence for the person: it is printed there already, and
/// a second one would be over it or beside it. `None` when nothing does.
fn printed_already(
    presentation: &Presentation,
    selection: &Selection,
    design: &Container,
    field: &Field,
) -> Option<&'static str> {
    if presentation.elements(design).is_some_and(|own| say_already(own, field)) {
        return Some("The layout already has this field.");
    }
    // A layout prints what its theme prints, too.
    if let Container::Layout(name) = design {
        if presentation.layout_named(name).is_some_and(|whole| say_already(&whole.elements, field)) {
            return Some("The theme of this layout already has this field.");
        }
    }
    // Presentations of PowerPoint have the number on each slide, in the place its layout has for it.
    let Some(Container::Slide(id)) = selection.container(presentation) else { return None };
    let in_number = |element: &&Element| match &element.kind {
        ElementKind::Text(text_box) => text_box.placeholder.as_deref() == Some("number"),
        _ => false,
    };
    let own = presentation.slide(id)?.elements.iter().filter(in_number).cloned().collect::<Vec<_>>();
    say_already(&own, field).then_some("The slide already has this field.")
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
    /// [`EditError::Unfit`] when no slide is shown, the slide uses no layout, or the slides
    /// of the layout print this already: by the layout, its theme, or a box of their own.
    pub fn add_field(&mut self, selection: &Selection, field: &Field) -> Result<Change, EditError> {
        let container = design_of(self.presentation, selection)?;
        let words = field.words();
        if let Some(why) = printed_already(self.presentation, selection, &container, field) {
            return Err(EditError::Unfit(why));
        }
        let index = self.presentation.elements(&container).map_or(0, <[_]>::len);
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
