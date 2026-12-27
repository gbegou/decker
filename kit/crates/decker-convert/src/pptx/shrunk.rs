//! The boxes that shrink their text to fit: how much smaller it is, said in the file.
//!
//! PowerPoint works out the size of such a text only when somebody types in the box. Until then it shows what the file
//! says (`fontScale`, `lnSpcReduction`), and the text in full size, past its box, when the file says nothing. So the
//! presentation is typeset once, and what decker shows is written. decker goes down by the steps of PowerPoint
//! (`shrunk`, in `decker-typeset/template/slides.typ`): once typed in, the text keeps about that size.

use std::collections::BTreeMap;

use decker_slides::{Element, ElementId, ElementKind, Presentation};
use decker_typeset::slides::{scales, typeset, Options};
use decker_typeset::{Engine, Files};

use super::Writer;

/// From this size on, the lines of a text made smaller are a tenth closer; under it, a fifth.
const LITTLE: f64 = 0.9;

impl Writer<'_> {
    /// How much smaller each text that does not fit in its box is, on all slides.
    pub(super) fn scales_of_texts(&mut self) -> BTreeMap<ElementId, f64> {
        let shrinks = |presentation: &Presentation| {
            presentation.slides().iter().any(|slide| slide.elements.iter().any(shrinks_inside))
        };
        if !shrinks(self.presentation) {
            return BTreeMap::new();
        }
        let options = Options { texts: self.texts_drawn().clone(), ..Options::default() };
        let engine = self.engine.get_or_insert_with(Engine::new);
        let typeset = typeset(engine, self.presentation, &Files::folder(self.folder), &options);
        typeset.map(|typeset| scales(&typeset)).unwrap_or_default()
    }

    /// The room a text takes in its box (`a:normAutofit`), when it shrinks to fit.
    pub(super) fn autofit(&self) -> String {
        match self.scale {
            Some(scale) => {
                let share = |part: f64| (part * 1000.0).round() * 100.0;
                let closer = if scale > LITTLE { 0.1 } else { 0.2 };
                format!("<a:normAutofit fontScale=\"{}\" lnSpcReduction=\"{}\"/>", share(scale), share(closer))
            }
            None => String::from("<a:normAutofit/>"),
        }
    }
}

/// Whether an element, or one inside it, shrinks its text.
fn shrinks_inside(element: &Element) -> bool {
    match &element.kind {
        ElementKind::Text(text) => text.body.shrink,
        ElementKind::Shape(shape) => shape.body.shrink,
        kind => kind.children().iter().any(shrinks_inside),
    }
}
