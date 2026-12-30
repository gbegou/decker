//! The named values in the formulas of a presentation, as in a document (see `decker_doc::Document::with_values`).

use std::borrow::Cow;

use decker_science::values::{For, Values};
use decker_text::language::has_decimal_comma;
use decker_text::{InlineKind, Text};

use crate::element::{Element, ElementKind};
use crate::presentation::Presentation;

impl Presentation {
    /// The presentation with the numbers in the place of the names of the values; itself without values.
    #[must_use]
    pub fn with_values(&self, values: &Values) -> Cow<'_, Presentation> {
        if values.list.is_empty() {
            return Cow::Borrowed(self);
        }
        let form = For::Files { comma: has_decimal_comma(&self.meta.language) };
        let mut presentation = self.clone();
        let mut replace = |source: &mut String| {
            if let Cow::Owned(written) = values.in_formula(source, form) {
                *source = written;
            }
        };
        for slide in presentation.slides_mut() {
            in_elements(&mut slide.elements, &mut replace);
            in_text(&mut slide.notes, &mut replace);
        }
        for layout in presentation.layouts_mut() {
            in_elements(&mut layout.elements, &mut replace);
        }
        Cow::Owned(presentation)
    }
}

/// Calls `change` for the source of each formula of the elements, groups opened.
fn in_elements(elements: &mut [Element], change: &mut dyn FnMut(&mut String)) {
    for element in elements {
        match &mut element.kind {
            ElementKind::Group(group) => in_elements(&mut group.elements, change),
            ElementKind::Formula(formula) => change(&mut formula.source),
            kind => {
                for part in kind.parts() {
                    if let Some(text) = kind.text_mut(&part) {
                        in_text(text, change);
                    }
                }
            }
        }
    }
}

/// The same for a text and its notes.
fn in_text(text: &mut Text, change: &mut dyn FnMut(&mut String)) {
    for place in 0..text.len() {
        match text.atom_at_mut(place) {
            Some(InlineKind::Math(math)) => change(&mut math.source),
            Some(InlineKind::Note(note)) => in_text(&mut note.content, change),
            _ => {}
        }
    }
}
