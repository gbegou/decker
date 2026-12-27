//! The elements nobody sees: outside the slide at every click, or with no size.
//!
//! Such an element is what a wrong number in a file written by hand gives, or one lost outside the
//! canvas. One that comes in at a click is seen; one that was hidden on purpose needs no word.

use decker_doc::{Diagnostic, Place};
use decker_slides::{Element, ElementKind, Presentation, Rect, ShapeKind, Size};

/// Notes on the elements of the slides that are never seen.
pub(super) fn unseen(presentation: &Presentation) -> Vec<Diagnostic> {
    let size = presentation.settings.size;
    let mut found = Vec::new();
    for slide in presentation.slides() {
        for element in slide.elements.iter().filter(|element| !element.attrs.hidden) {
            let said = |code, message: &str, hint: &str| {
                let place = Place::Slide { slide: slide.id.0, element: Some(element.id.0) };
                Diagnostic::note(code, place, message).with_hint(hint)
            };
            let (width, height) = (element.attrs.rect.width, element.attrs.rect.height);
            if width <= 0.0 && height <= 0.0 || (width <= 0.0 || height <= 0.0) && !is_line(element) {
                let hint = "Give it a width and a height in the panel of the element.";
                found.push(said("slides.no-size", "This element has no size: it is not seen.", hint));
            } else if places(element).all(|rect| is_outside(&rect, size)) {
                let hint = "Move it onto the slide, or hide it to keep it for later.";
                found.push(said("slides.outside", "This element is outside the slide: it is not seen.", hint));
            }
        }
    }
    found
}

/// Whether an element may be flat: a line, a path, or a group, which may be of lines.
fn is_line(element: &Element) -> bool {
    match &element.kind {
        ElementKind::Shape(shape) => matches!(shape.kind, ShapeKind::Line | ShapeKind::Arrow | ShapeKind::Path),
        ElementKind::Group(_) => true,
        _ => false,
    }
}

/// Where an element is, and where its builds take it.
fn places(element: &Element) -> impl Iterator<Item = Rect> + '_ {
    let moved = element.attrs.steps.iter().filter_map(|step| step.changes.rect);
    std::iter::once(element.attrs.rect).chain(moved)
}

/// Whether a rectangle is outside the slide, however it is rotated.
fn is_outside(rect: &Rect, size: Size) -> bool {
    let reach = rect.width.hypot(rect.height) / 2.0;
    let (across, down) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    across + reach < 0.0 || down + reach < 0.0 || across - reach > size.width || down - reach > size.height
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// The codes of what is said of a slide with one element.
    fn codes(element: &str) -> Vec<&'static str> {
        let text = format!("[[slides]]\n[[slides.elements]]\ntype = \"shape\"\n{element}\n");
        let presentation = decker_slides::format::read(&text, &BTreeSet::new()).expect("a presentation");
        unseen(&presentation).iter().map(|one| one.code).collect()
    }

    #[test]
    fn an_element_nobody_sees_is_noted() {
        assert_eq!(codes("rect = [2000, 10, 50, 50]"), ["slides.outside"]);
        assert_eq!(codes("rect = [0, 0, 0, 0]"), ["slides.no-size"]);
        assert_eq!(codes("rect = [10, 10, 100, 0]"), ["slides.no-size"]);
    }

    #[test]
    fn what_is_seen_comes_in_or_is_hidden_is_not() {
        assert_eq!(codes("rect = [10, 10, 50, 50]"), [""; 0]);
        assert_eq!(codes("rect = [-20, 10, 50, 50]"), [""; 0]);
        assert_eq!(codes("shape = \"Line\"\nrect = [10, 10, 100, 0]"), [""; 0]);
        assert_eq!(codes("rect = [2000, 10, 50, 50]\nhidden = true"), [""; 0]);
        assert_eq!(codes("rect = [2000, 10, 50, 50]\nsteps = [{ at = 1, rect = [10, 10, 50, 50] }]"), [""; 0]);
    }
}
