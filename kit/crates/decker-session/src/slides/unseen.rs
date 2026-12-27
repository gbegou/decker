//! The elements nobody sees: outside the slide at every click, or with no size.
//!
//! Such an element is what a wrong number in a file written by hand gives, or one lost outside the
//! canvas. One that comes in at a click is seen; one that was hidden on purpose needs no word.

use decker_doc::{Diagnostic, ElementsOn, Place};
use decker_slides::{Element, ElementKind, Presentation, Rect, ShapeKind, Size, Slide};

/// Notes on the elements of the slides that are never seen: one for all those outside, one for all
/// those with no size, since an imported talk may have dozens.
pub(super) fn unseen(presentation: &Presentation) -> Vec<Diagnostic> {
    let size = presentation.settings.size;
    let flat = found(presentation, has_no_size);
    let outside =
        found(presentation, |element| !has_no_size(element) && places(element).all(|rect| is_outside(&rect, size)));
    let mut said = Vec::new();
    let mut say = |on: Vec<ElementsOn>, code, are: &str, hint: &str| {
        let count: usize = on.iter().map(|one| one.elements.len()).sum();
        if count > 0 {
            let (what, are) =
                if count == 1 { ("element", are.replace("are ", "is ")) } else { ("elements", are.into()) };
            said.push(Diagnostic::note(code, Place::Elements(on), format!("{count} {what} {are}")).with_hint(hint));
        }
    };
    let hint = "Give a width and a height in the panel of the element.";
    say(flat, "slides.no-size", "with no size are not seen.", hint);
    let hint = "Move onto the slide what is to be seen, or hide what is kept for later.";
    say(outside, "slides.outside", "outside the slide are not seen.", hint);
    said
}

/// The elements of each slide that are as asked, those hidden on purpose left out.
fn found(presentation: &Presentation, asked: impl Fn(&Element) -> bool) -> Vec<ElementsOn> {
    let of = |slide: &Slide| {
        let those = slide.elements.iter().filter(|element| !element.attrs.hidden && asked(element));
        ElementsOn { slide: slide.id.0, elements: those.map(|element| element.id.0).collect() }
    };
    presentation.slides().iter().map(of).filter(|on| !on.elements.is_empty()).collect()
}

/// Whether an element has no size: a line may be flat, nothing may be a point.
fn has_no_size(element: &Element) -> bool {
    let (width, height) = (element.attrs.rect.width, element.attrs.rect.height);
    width <= 0.0 && height <= 0.0 || (width <= 0.0 || height <= 0.0) && !is_line(element)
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

    #[test]
    fn many_are_said_once_with_where_they_are() {
        let away = "[[slides.elements]]\ntype = \"shape\"\nrect = [2000, 10, 50, 50]\n";
        let text = format!("[[slides]]\n{away}{away}[[slides]]\n[[slides]]\n{away}");
        let presentation = decker_slides::format::read(&text, &BTreeSet::new()).expect("a presentation");
        let said = unseen(&presentation);
        assert_eq!((said.len(), said[0].message.as_str()), (1, "3 elements outside the slide are not seen."));
        let Place::Elements(on) = &said[0].place else { panic!("{:?}", said[0].place) };
        let counts: Vec<usize> = on.iter().map(|one| one.elements.len()).collect();
        assert_eq!((counts, on[1].slide), (vec![2, 1], presentation.slides()[2].id.0));
    }
}
