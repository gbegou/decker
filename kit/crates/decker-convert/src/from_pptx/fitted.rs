//! The texts that shrink to fit: whether they do, and the size PowerPoint had reached.
//!
//! A text shrinks when its box says so (`a:normAutofit`), or, when it says nothing, when its placeholder does on the
//! layout or the master. PowerPoint keeps the size it reached (`fontScale`, and `lnSpcReduction` for the lines).
//! decker does not take it: it works out the size itself, by the same steps. When it comes to another size, the
//! fonts are most likely not those of PowerPoint, and the import says so.

use std::collections::BTreeMap;

use decker_doc::{Diagnostic, Place};
use decker_slides::{Container, Element, ElementId, ElementKind, Presentation, SlideAttrs};
use decker_typeset::slides::{scales, typeset, write, Options};
use decker_typeset::{Engine, Files};
use roxmltree::Node;

use super::xml::{child, A};
use super::Imported;

/// The sizes a text goes down by, each a share of its own size: `steps-down` in `decker-typeset/template/slides.typ`.
const STEPS: [f64; 11] = [1.0, 0.925, 0.85, 0.775, 0.7, 0.625, 0.55, 0.475, 0.4, 0.325, 0.25];

/// Whether the text of a body shrinks to fit, when the body says.
pub(super) fn shrinks(body: Node<'_, '_>) -> Option<bool> {
    let properties = child(body, A, "bodyPr")?;
    let says = |name: &str| child(properties, A, name).is_some();
    if says("normAutofit") {
        return Some(true);
    }
    (says("noAutofit") || says("spAutoFit")).then_some(false)
}

/// The size a body that shrinks its text had reached in PowerPoint, as a share of its own: 1 for a text that fitted.
/// `None` for a body that does not say it.
pub(super) fn reached(body: Node<'_, '_>) -> Option<f64> {
    let fit = child(child(body, A, "bodyPr")?, A, "normAutofit")?;
    let share = |value: &str| match value.strip_suffix('%') {
        Some(percents) => percents.parse::<f64>().ok().map(|percents| percents / 100.0),
        None => value.parse::<f64>().ok().map(|thousandths| thousandths / 100_000.0),
    };
    let scale = fit.attribute("fontScale").map_or(Some(1.0), share)?;
    (scale > 0.0 && scale <= 1.0).then_some(scale)
}

/// The words of an element whose text shrinks.
fn shrunk_words(element: &Element) -> Option<String> {
    let body = match &element.kind {
        ElementKind::Text(text) => &text.body,
        ElementKind::Shape(shape) => &shape.body,
        _ => return None,
    };
    body.shrink.then(|| body.to_plain())
}

/// Finds the elements of the texts read, given by their words, with the size each had reached.
pub(super) fn found(elements: &[Element], mut read: Vec<(String, f64)>) -> Vec<(ElementId, f64)> {
    fn look(elements: &[Element], read: &mut Vec<(String, f64)>, found: &mut Vec<(ElementId, f64)>) {
        for element in elements {
            let words = shrunk_words(element);
            if let Some(at) = words.and_then(|words| read.iter().position(|(text, _)| *text == words)) {
                found.push((element.id, read.remove(at).1));
            }
            look(element.kind.children(), read, found);
        }
    }
    let mut found = Vec::new();
    if !read.is_empty() {
        look(elements, &mut read, &mut found);
    }
    found
}

/// The rank of the slide an element is on, in a group or not.
fn rank_of(presentation: &Presentation, id: ElementId) -> Option<usize> {
    let mut container = presentation.locate(id)?.0;
    while let Container::Group(group) = container {
        container = presentation.locate(group)?.0;
    }
    match container {
        Container::Slide(slide) => presentation.slide_index(slide),
        _ => None,
    }
}

/// The step nearest to a size.
fn step(scale: f64) -> usize {
    let far = |rank: &usize| (STEPS[*rank] - scale).abs();
    (0..STEPS.len()).min_by(|one, other| far(one).total_cmp(&far(other))).unwrap_or(0)
}

/// A presentation of these elements alone, on the slides and layouts they are on, and what each is there.
fn alone(whole: &Presentation, fitted: &[(ElementId, f64)]) -> (Presentation, Vec<(ElementId, ElementId)>) {
    let mut trial = Presentation::new();
    (trial.settings, trial.meta) = (whole.settings.clone(), whole.meta.clone());
    for mut theme in whole.themes().to_vec() {
        theme.elements.clear();
        trial.push_theme(theme);
    }
    for mut layout in whole.layouts().to_vec() {
        layout.elements.clear();
        trial.push_layout(layout);
    }
    let mut pairs = Vec::new();
    for (id, _) in fitted {
        let (Some(element), Some(rect)) = (whole.element(*id), whole.rect_on_slide(*id)) else { continue };
        let layout =
            rank_of(whole, *id).and_then(|rank| whole.slides().get(rank)).and_then(|slide| slide.attrs.layout.clone());
        let slide = Container::Slide(trial.push_slide(SlideAttrs { layout, ..SlideAttrs::default() }));
        let attrs = decker_slides::ElementAttrs { rect, ..Default::default() };
        if let Some(there) = trial.push_element(&slide, attrs, element.kind.clone()) {
            pairs.push((there, *id));
        }
    }
    (trial, pairs)
}

impl Imported {
    /// The sizes the texts that shrink come to here.
    fn sizes_here(&self, engine: &Engine) -> Option<BTreeMap<ElementId, f64>> {
        let (trial, pairs) = alone(&self.presentation, &self.fitted);
        let options = Options::default();
        // Nothing in a file from anybody is run here: a text with code in it is not measured.
        if !decker_typeset::surely_ends(&write(&trial, &options).source) {
            return None;
        }
        let here = scales(&typeset(engine, &trial, &Files::none(), &options).ok()?);
        Some(pairs.into_iter().map(|(there, id)| (id, here.get(&there).copied().unwrap_or(1.0))).collect())
    }

    /// Says on which slides a text that shrinks to fit is more than one step away from the size PowerPoint had
    /// reached.
    pub(crate) fn compare_sizes(&mut self, engine: &Engine) {
        if self.fitted.is_empty() {
            return;
        }
        let Some(here) = self.sizes_here(engine) else { return };
        let number = |id| rank_of(&self.presentation, id);
        let mut apart: Vec<(usize, f64, f64)> = Vec::new();
        for (id, there) in &self.fitted {
            let (Some(slide), Some(here)) = (number(*id), here.get(id)) else { continue };
            let new = apart.iter().all(|(seen, ..)| *seen != slide + 1);
            if new && step(*here).abs_diff(step(*there)) > 1 {
                apart.push((slide + 1, *here, *there));
            }
        }
        let Some(&(first, here, there)) = apart.first() else { return };
        let percents = |share: f64| (share * 100.0).round();
        let slides: Vec<String> = apart.iter().map(|(slide, ..)| slide.to_string()).collect();
        let (slides, on_the_first) = match slides.split_last() {
            Some((last, others)) if !others.is_empty() => {
                (format!("Slides {} and {last}", others.join(", ")), format!(" on slide {first}"))
            }
            _ => (format!("Slide {first}"), String::new()),
        };
        let message = format!(
            "{slides}: a text that shrinks to fit is not the size it was in PowerPoint: {} %{on_the_first}, {} % in \
             PowerPoint. The fonts are probably not the same.",
            percents(here),
            percents(there)
        );
        let hint = "Install the fonts of the presentation, or choose others for its theme, and look at these slides.";
        self.diagnostics.push(Diagnostic::note("pptx.shrunk", Place::Document, message).with_hint(hint));
    }
}
