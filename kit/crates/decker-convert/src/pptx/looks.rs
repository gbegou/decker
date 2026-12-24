//! How a text looks when it says nothing itself: from its placeholder, its shape, its layout.
//!
//! In decker a paragraph on the left and a text at the top yield to the placeholder, and the text of a shape
//! is centered unless it says otherwise (see `decker-typeset`, `slides/text.rs`). PowerPoint takes every
//! alignment written as asked for, so what decker works out is written.

use decker_doc::Align;
use decker_slides::{Layout, PlaceholderStyle, Slide, TextBody, VerticalAlign};
use decker_text::Color;

use super::{Part, Writer};

/// What stands out in a theme without an accent, as in the PDF.
pub(crate) const DEFAULT_ACCENT: Color = Color { red: 0x1f, green: 0x4e, blue: 0x8c };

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

    /// The color that stands out where the element is: the header of a table, the current section.
    pub(super) fn accent(&self, part: &Part) -> Color {
        let of_theme = || self.presentation.themes().first().and_then(|theme| theme.style.accent);
        let of_slide = self.layout_here(part).map(|layout| layout.style.accent);
        of_slide.unwrap_or_else(of_theme).unwrap_or(DEFAULT_ACCENT)
    }
}
