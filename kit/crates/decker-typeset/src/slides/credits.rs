//! The credits printed on a slide away from their pictures: small in its corner, or at its foot. Also
//! the lists a slide can have of what the others show: the credits, the notations.
//!
//! They are gathered from the pictures the slide shows, those of its layout too, each credit once however
//! many pictures it is of. The foot is where the layout says `{{credits}}`; a layout that does not gets
//! them in the middle of the lower edge. A picture that comes at a click has its credit there from the
//! start: the line is of the slide, not of the element.

use decker_doc::{Credit, CreditPlace};
use decker_slides::{
    picture_credits, shown_notations, Credits, Element, ElementKind, Layout, Presentation, Slide, SymbolList,
};

use super::page::{background, Scene};
use super::{color, Writer};
use crate::source::{Call, Content, Value};
use crate::write::{credit_line, listed};

/// The size of these credits, as a share of the height of the slide: 10 points on a usual one.
const SHARE: f64 = 10.0 / 540.0;

/// The size of the text of the list, in points, when it says none.
const LIST_SIZE: f64 = 18.0;

/// Between two credits on one line.
const BETWEEN: &str = " · ";

/// Adds the credits of the pictures among some elements that are printed at a place.
fn gather<'p>(presentation: &'p Presentation, elements: &[Element], place: CreditPlace, found: &mut Vec<&'p Credit>) {
    for element in elements.iter().filter(|element| !element.attrs.hidden) {
        if let ElementKind::Picture(picture) = &element.kind {
            let credit = presentation.meta.credit(&picture.picture.source).filter(|_| picture.picture.credit == place);
            found.extend(credit.filter(|credit| !found.contains(credit)));
        }
        gather(presentation, element.kind.children(), place, found);
    }
}

/// The credits of a slide printed at its foot, on one line, for the variable of the layouts.
pub(super) fn slide_credits(presentation: &Presentation, slide: &Slide) -> String {
    let mut found = Vec::new();
    gather(presentation, &slide.elements, CreditPlace::Footer, &mut found);
    found.into_iter().map(Credit::line).collect::<Vec<_>>().join(BETWEEN)
}

/// Whether a layout says itself where the credits go.
fn has_variable(elements: &[Element]) -> bool {
    let says = |text: &decker_text::Text| {
        let words = text.to_plain();
        words.contains("{{") && words.contains("credits")
    };
    elements.iter().any(|element| {
        element.kind.parts().iter().filter_map(|part| element.kind.text(part)).any(says)
            || has_variable(element.kind.children())
    })
}

/// The credits a slide prints away from their pictures: those of its corner, those of its foot (none when the
/// `layout`, that of the slide put together with its theme, says itself where they go).
pub fn credits_away<'p>(presentation: &'p Presentation, layout: &Layout, slide: &Slide) -> [Vec<&'p Credit>; 2] {
    let at = |place: CreditPlace| {
        let mut found = Vec::new();
        for elements in [&layout.elements, &slide.elements] {
            gather(presentation, elements, place, &mut found);
        }
        found
    };
    let footer = if has_variable(&layout.elements) { Vec::new() } else { at(CreditPlace::Footer) };
    [at(CreditPlace::Corner), footer]
}

/// What the credits of the corner need above the lower edge of a slide, and from its right side, as shares of its size.
const CORNER: (f64, f64) = (0.045, 0.25);

/// The highest a text of the foot may be, as a share of the slide: a taller one is not a foot.
const FOOT: f64 = 0.12;

/// How high above the lower edge of a slide the credits of its corner start, in points: 0, or over the slide number or
/// what else is written in that corner.
pub fn corner_height(presentation: &Presentation, layout: &Layout, slide: &Slide) -> f64 {
    let page = presentation.settings.size;
    let written = |element: &&Element| {
        let words =
            element.kind.parts().iter().any(|part| element.kind.text(part).is_some_and(|text| !text.is_empty()));
        words && !element.attrs.hidden && matches!(element.kind, ElementKind::Text(_))
    };
    let tops = layout.elements.iter().chain(&slide.elements).filter(written).filter_map(|element| {
        let place = element.attrs.rect;
        let in_corner = place.x + place.width > page.width * (1.0 - CORNER.1)
            && place.x < page.width
            && place.y + place.height > page.height * (1.0 - CORNER.0)
            && place.y >= page.height * (1.0 - FOOT);
        in_corner.then_some(page.height - place.y)
    });
    tops.fold(0.0, f64::max)
}

impl Writer<'_> {
    /// Writes the list of the credits of the pictures of the presentation.
    pub(super) fn credits_list(&self, scene: &Scene, credits: &Credits) -> Content {
        let entries = picture_credits(self.presentation, self.options.output);
        let mut out = Content::new();
        let mut call = Call::new("slides.picture-credits")
            .arg(Value::Array(entries.iter().map(listed).collect()))
            .named("size", Value::Pt(credits.size.unwrap_or(LIST_SIZE)));
        if let Some(chosen) = scene.layout.style.color {
            call = call.named("color", color(chosen));
        }
        out.value(call);
        out
    }

    /// Writes the list of the notations that the slides use.
    pub(super) fn symbols_list(&self, scene: &Scene, symbols: &SymbolList) -> Content {
        let texts = &self.options.texts;
        let known = |name: &str| texts.notations.is_some() && texts.symbols.contains(name);
        let used = shown_notations(self.presentation, self.options.output, &known);
        let list = if used.is_empty() {
            Value::None
        } else {
            let names = used.iter().map(|name| Value::string(name)).collect();
            let list =
                Call::new("notation-nomenclature").named("title", Value::None).named("only", Value::Array(names));
            Value::Call(list)
        };
        let mut out = Content::new();
        // On the page of the editor, an empty list says what comes there.
        let mut call = Call::new("slides.symbols")
            .arg(list)
            .named("size", Value::Pt(symbols.size.unwrap_or(LIST_SIZE)))
            .named("explained", self.options.output.is_none());
        if let Some(chosen) = scene.layout.style.color {
            call = call.named("color", color(chosen));
        }
        out.value(call);
        out
    }

    /// Writes the credits printed in the corner and at the foot of a slide, in front of the rest;
    /// nothing when it has none there. Gives whether something was written.
    pub(super) fn foot_credits(&self, scene: &Scene, slide: &Slide, out: &mut Content) -> bool {
        let [corner, footer] = credits_away(self.presentation, scene.layout, slide);
        if corner.is_empty() && footer.is_empty() {
            return false;
        }
        let lines = |credits: Vec<&Credit>| Value::Array(credits.into_iter().map(credit_line).collect());
        let mut call = Call::new("slides.foot-credits")
            .named("corner", lines(corner))
            .named("footer", lines(footer))
            .named("size", Value::Pt(self.presentation.settings.size.height * SHARE));
        let over = corner_height(self.presentation, scene.layout, slide);
        if over > 0.0 {
            call = call.named("over", Value::Pt(over));
        }
        if let Some(chosen) = scene.layout.style.color {
            call = call.named("color", color(chosen));
        }
        let behind = background(scene, slide);
        if behind != Value::None {
            call = call.named("background", behind);
        }
        out.value(call);
        true
    }
}
