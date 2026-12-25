//! How a text looks when it says nothing itself: from its placeholder, its shape, its layout.
//!
//! In decker a paragraph on the left and a text at the top yield to the placeholder, and the text of a shape
//! is centered unless it says otherwise (see `decker-typeset`, `slides/text.rs`). PowerPoint takes every
//! alignment written as asked for, so what decker works out is written.

use decker_doc::Align;
use decker_slides::{Colors, Layout, PlaceholderStyle, Slide, TextBody, VerticalAlign};
use decker_text::{Paint, Role};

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

    /// The colors of the slides of a layout put together with its theme, when they are not those of the
    /// master: what is painted with a role of the theme is written with the colors themselves, as the
    /// file has one master.
    pub(super) fn apart(&self, resolved: &Layout) -> Option<Colors> {
        let colors = self.presentation.colors_of(resolved);
        (colors != self.colors).then_some(colors)
    }

    /// The colors of the slide being written; the master's in a layout.
    fn colors_here(&self, part: &Part) -> Option<Colors> {
        let slide: &Slide = self.presentation.slides().get(part.slide?)?;
        self.apart(&self.presentation.layout_of(slide).unwrap_or_default())
    }

    /// The color that stands out where the element is: the header of a table, the current section.
    pub(super) fn accent(&self, part: &Part) -> Paint {
        self.colors_here(part).map_or(Paint::Theme(Role::Accent), |colors| Paint::Fixed(colors.accent))
    }

    /// The color of a text on that one.
    pub(super) fn on_accent(&self, part: &Part) -> Paint {
        Paint::Fixed(self.colors_here(part).unwrap_or_else(|| self.colors.clone()).on_accent())
    }
}
