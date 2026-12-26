//! How a text looks when it says nothing itself: from its placeholder, its shape, its layout.
//!
//! In decker a paragraph on the left and a text at the top yield to the placeholder, and the text of a shape
//! is centered unless it says otherwise (see `decker-typeset`, `slides/text.rs`). PowerPoint takes every
//! alignment written as asked for, so what decker works out is written.

use decker_doc::Align;
use decker_slides::{Colors, Layout, Look, PlaceholderStyle, Slide, TextBody, VerticalAlign};
use decker_text::{Color, Paint, Role};

use super::{Part, Writer};

/// A body with the alignments it does not give itself.
pub(super) fn aligned(body: &TextBody, align: Option<Align>, vertical: Option<VerticalAlign>) -> TextBody {
    let mut body = body.clone();
    if body.paragraphs.is_empty() {
        return body;
    }
    if body.align == VerticalAlign::Top {
        body.align = vertical.unwrap_or_default();
    }
    for paragraph in body.paragraphs.iter_mut().filter(|paragraph| paragraph.align == Align::Left) {
        paragraph.align = align.unwrap_or_default();
    }
    body
}

impl Writer<'_> {
    /// The layout of the slide being written, put together with its theme; `None` in a layout.
    pub(super) fn layout_here(&self, part: &Part) -> Option<Layout> {
        let slide: &Slide = self.presentation.slides().get(part.slide?)?;
        self.presentation.layout_of(slide)
    }

    /// The style of the placeholder a text box of the slide fills: the layout's, else the theme's of its kind.
    pub(super) fn placeholder_style(&self, part: &Part, name: &str) -> PlaceholderStyle {
        let Some(layout) = self.layout_here(part) else { return PlaceholderStyle::default() };
        let of_theme = || self.presentation.theme(layout.theme.as_deref()?)?.placeholder_for(name);
        layout.placeholder(name).or_else(of_theme).map(|found| found.style.clone()).unwrap_or_default()
    }

    /// A color as this slide has it: a color of the theme stays one when it is the master's here too, else
    /// it is written as the color itself, since the file has one master.
    pub(super) fn fitted(&self, here: &Colors, paint: Paint) -> Paint {
        if let Paint::Blend(blend) = paint {
            return Paint::Blend(blend.map(|end| self.fitted(here, end)));
        }
        let color = here.color(paint);
        if color == self.colors.color(paint) {
            paint
        } else {
            Paint::Fixed(color)
        }
    }

    /// How the slides of a layout look, or of a theme used as one, by its name; those of no layout when
    /// nothing has the name.
    pub(super) fn look_named(&self, name: &str) -> Look {
        self.presentation.look_on(self.presentation.layout_named(name).unwrap_or_default(), None)
    }

    /// A layout put together with its theme or not, with its colors written as [`Writer::fitted`] says.
    pub(super) fn fitted_layout(&self, here: &Colors, mut layout: Layout) -> Layout {
        layout.each_paint(&mut |paint| *paint = self.fitted(here, *paint));
        layout
    }

    /// A slide with its colors written as [`Writer::fitted`] says.
    pub(super) fn fitted_slide(&self, here: &Colors, slide: &Slide) -> Slide {
        let mut slide = slide.clone();
        slide.each_paint(&mut |paint| *paint = self.fitted(here, *paint));
        slide
    }

    /// The color of the texts that have none, when it is not the master's: that of a layout with a color
    /// of its own, or white on a dark one where the theme's would not be read.
    pub(super) fn text_apart(&self, here: &Colors) -> Option<Color> {
        (here.text != self.colors.text).then_some(here.text)
    }

    /// The color of the texts of a slide that fill a placeholder, when they do not have it from their
    /// layout: on a slide with a background of its own.
    pub(super) fn placeholder_text(&self, part: &Part, name: &str) -> Option<Color> {
        let slide = self.presentation.slides().get(part.slide?)?;
        let here = self.presentation.look_of(slide).text_in(name);
        (here != self.look_of_layout(slide).text_in(name)).then_some(here)
    }

    /// How the layout of a slide looks on its own background: what the slide would have from it.
    fn look_of_layout(&self, slide: &Slide) -> Look {
        self.presentation.look_on(self.presentation.layout_of(slide).unwrap_or_default(), None)
    }

    /// Whether the texts the theme and the layout draw on a slide have another color than on the layout: its
    /// own background is dark and the layout's light, or the reverse.
    pub(super) fn has_other_text(&self, slide: &Slide) -> bool {
        let (here, usual) = (self.presentation.look_of(slide), self.look_of_layout(slide));
        here.colors.text != usual.colors.text || here.layout.elements != usual.layout.elements
    }

    /// The colors of the slide being written; the master's in a layout.
    fn colors_here(&self, part: &Part) -> Colors {
        let slide = part.slide.and_then(|rank| self.presentation.slides().get(rank));
        slide.map_or_else(|| self.colors.clone(), |slide| self.presentation.look_of(slide).colors)
    }

    /// The color that stands out where the element is: the header of a table, the current section.
    pub(super) fn accent(&self, part: &Part) -> Paint {
        self.fitted(&self.colors_here(part), Paint::Theme(Role::Accent))
    }

    /// The color of a text on that one.
    pub(super) fn on_accent(&self, part: &Part) -> Paint {
        Paint::Fixed(self.colors_here(part).on_accent())
    }
}
