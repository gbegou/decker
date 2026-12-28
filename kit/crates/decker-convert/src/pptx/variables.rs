//! What a theme or a layout writes from the slide: `{{section}}`, `{{slides}}`, `{{title}}`.
//!
//! PowerPoint fills the number of the slide in a layout, and nothing else. So the values that are the
//! same everywhere (how many slides, the title of the presentation, its date) are written in the layout,
//! and an element that says the section or the title of its slide is taken out of the layout and written on
//! each slide, under the slide's own elements.
//!
//! PowerPoint counts the slides it hides. When some are, its numbers would not be those of the PDF: the
//! number of each slide is then written on it, as text.
//!
//! On a slide with a background of its own that turns the texts another color, all of them are written on the
//! slide: PowerPoint has them in the colors of the master, which would not be read there.

use decker_slides::{slide_count, slide_label, Element, ElementKind, Presentation, Slide, TextBody};
use decker_typeset::slides::Variables;

use super::Writer;

/// Whether PowerPoint counts the slides of a presentation as decker does.
pub(super) fn counted_alike(presentation: &Presentation) -> bool {
    let count = presentation.slides().len();
    let mut ranks = 0..count;
    ranks.all(|rank| slide_label(presentation, rank, None) == Some((rank + 1).to_string()))
        && slide_count(presentation, 0, None) == count
}

impl Writer<'_> {
    /// The values for the slide of rank `rank`; for a layout (`None`), those that no slide changes. The
    /// number of the slide is left, as it is a field of PowerPoint's.
    pub(super) fn variables(&self, rank: Option<usize>) -> Variables {
        let of_slide = Variables::of(self.presentation, rank.unwrap_or(0), None);
        let blank = |value: String| if rank.is_some() { value } else { String::new() };
        Variables {
            section: blank(of_slide.section),
            subsection: blank(of_slide.subsection),
            title: blank(of_slide.title),
            credits: blank(of_slide.credits),
            keeps_slide: true,
            slides: slide_count(self.presentation, rank.unwrap_or(0), None),
            ..of_slide
        }
    }

    /// Whether an element of a theme or a layout is written on each slide.
    fn varies(&self, element: &Element) -> bool {
        let says_the_number = || {
            filled(element, &Variables::default())
                != filled(element, &Variables { slide: "x".into(), ..Variables::default() })
        };
        varies(element) || (!self.counted_alike && says_the_number())
    }

    /// The elements of a theme or a layout that every slide shows alike, with their values.
    pub(super) fn constant(&self, elements: &[Element]) -> Vec<Element> {
        let variables = self.variables(None);
        elements.iter().filter(|element| !self.varies(element)).map(|element| filled(element, &variables)).collect()
    }

    /// The elements of the theme and the layout of a slide that are written on the slide, with their values:
    /// those that say something of it, or all of them where PowerPoint would not have them read.
    pub(super) fn varying(&mut self, rank: usize, slide: &Slide) -> Vec<Element> {
        let look = self.presentation.look_of(slide);
        let (layout, here) = (look.layout, look.colors);
        let variables = self.variables(Some(rank));
        let all = self.has_other_text(slide);
        let found: Vec<Element> =
            layout.elements.iter().filter(|own| all || self.varies(own)).map(|own| filled(own, &variables)).collect();
        if layout.elements.iter().any(varies) {
            let message = "PowerPoint cannot show the section or the title of a slide from a layout: these texts were \
                           written on each slide.";
            self.once("pptx.variables", message);
        }
        if layout.elements.iter().any(|own| self.varies(own) && !varies(own)) {
            let message =
                "PowerPoint counts hidden slides too: the slide numbers were written as text, to be those of \
                           the PDF.";
            self.once("pptx.numbers", message);
        }
        self.fitted_slide(&here, &Slide { elements: found, ..slide.clone() }).elements
    }
}

/// The text of an element, or of those inside it, changed by `change`.
fn change_bodies(element: &mut Element, change: &mut dyn FnMut(&mut TextBody)) {
    match &mut element.kind {
        ElementKind::Text(text_box) => change(&mut text_box.body),
        ElementKind::Shape(shape) => change(&mut shape.body),
        ElementKind::Group(group) => group.elements.iter_mut().for_each(|child| change_bodies(child, change)),
        _ => {}
    }
}

/// An element with the variables of its texts filled in.
fn filled(element: &Element, variables: &Variables) -> Element {
    let mut element = element.clone();
    change_bodies(&mut element, &mut |body| {
        for paragraph in &mut body.paragraphs {
            paragraph.text = variables.text(&paragraph.text);
        }
    });
    element
}

/// Whether an element says something that changes from slide to slide, besides its number.
fn varies(element: &Element) -> bool {
    let word = String::from("x");
    let of_a_slide = Variables {
        section: word.clone(),
        subsection: word.clone(),
        title: word.clone(),
        credits: word,
        ..Variables::default()
    };
    filled(element, &Variables::default()) != filled(element, &of_a_slide)
}
