//! One page: a slide, or a slide at one click.
//!
//! A page is the slide's background, then the elements of its layout (those of the
//! theme first, unless the layout hides them: see [`decker_slides::Layout::resolved`]),
//! with their variables filled in, then the slide's own elements, the first at the back.

use decker_slides::{Layout, Slide, SlideId, Theme};

use super::variables::Variables;
use super::{colour, PageOf, Pages, Writer};
use crate::source::{Call, Content, Value};

/// What an element is drawn in: which slide, at which click, with which layout.
///
/// `#[derive(Clone, Copy)]` lets a scene be copied freely: it only holds references and
/// numbers.
#[derive(Clone, Copy)]
pub(super) struct Scene<'s> {
    /// The slide.
    pub(super) slide: SlideId,
    /// The rank of the slide, from 0: where a plan is.
    pub(super) index: usize,
    /// The click the page shows; `None` for the slide with no build played.
    pub(super) click: Option<u32>,
    /// The slide's layout, put together with its theme; an empty one for a slide that
    /// names none.
    pub(super) layout: &'s Layout,
    /// The layout's theme, when it has one: the look of a placeholder the layout does
    /// not have.
    pub(super) theme: Option<&'s Theme>,
    /// The values of `{{slide}}`, `{{section}}`… while the elements of the layout are
    /// written; `None` for the slide's own elements, whose texts are written as they are.
    pub(super) variables: Option<&'s Variables>,
}

impl Writer<'_> {
    /// Writes the pages of a slide: one, or one a click (see [`Pages`]).
    pub(super) fn write_slide(&mut self, index: usize, slide: &Slide, out: &mut Content) {
        // `unwrap_or_default` gives an empty layout to a slide that names none.
        let layout = self.presentation.layout_of(slide).unwrap_or_default();
        let theme = layout.theme.as_deref().and_then(|name| self.presentation.theme(name));
        let variables = Variables::of(self.presentation, index, self.options.output);
        let clicks: Vec<Option<u32>> = match self.options.pages {
            Pages::Slides => vec![None],
            Pages::Clicks => (0..=slide.last_step()).map(Some).collect(),
        };
        let background = slide.attrs.background.or(layout.background).map_or(Value::None, colour);
        for (rank, click) in clicks.into_iter().enumerate() {
            let scene = Scene { slide: slide.id, index, click, layout: &layout, theme, variables: None };
            let mut body = Content::new();
            let of_layout = Scene { variables: Some(&variables), ..scene };
            for element in &layout.elements {
                self.element(&of_layout, element, None, &mut body);
            }
            for element in &slide.elements {
                self.element(&scene, element, None, &mut body);
            }
            // The bookmarks are given once a slide, on its first page.
            let marks = if rank == 0 { marks(slide) } else { Vec::new() };
            let call = Call::new("slides.slide").named("background", background.clone()).named("marks", marks);
            out.value(call.arg(body));
            self.pages.push(PageOf { slide: slide.id, click });
        }
    }
}

/// The headings a slide gives the PDF's bookmarks: the section and the subsection it
/// starts, and its title.
fn marks(slide: &Slide) -> Vec<Value> {
    let mark = |level: u8, title: &str| Value::dict([("level", level.into()), ("title", Value::string(title))]);
    let mut marks = Vec::new();
    if let Some(section) = &slide.attrs.section {
        marks.push(mark(1, section));
    }
    if let Some(subsection) = &slide.attrs.subsection {
        marks.push(mark(2, subsection));
    }
    let title = slide.title();
    if !title.is_empty() {
        marks.push(mark(3, &title));
    }
    marks
}
