//! Elements drawn alone, for the files of programs that cannot hold them: a Typst element of a slide is a
//! picture in a PowerPoint file.

use decker_slides::{
    Appearance, Container, ElementAttrs, ElementKind, Presentation, Rect, Size, Slide, SlideAttrs, TypstBox,
};

use super::elements::Shown;
use super::layers::LayerOf;
use super::page::Scene;
use super::{Options, Pages, Writer};
use crate::engine::{Compiled, Engine};
use crate::files::Files;
use crate::source::Content;

/// The room left around an element drawn alone on each side, in points: a line along the edge of its box is
/// drawn half outside it.
pub const DRAWN_MARGIN: f64 = 2.0;

impl Writer<'_> {
    /// Writes each element of a slide on a page of its own (see [`Pages::Elements`]).
    pub(super) fn write_each(&mut self, scene: &Scene, slide: &Slide, out: &mut Content) {
        for (rank, element) in slide.elements.iter().enumerate() {
            let mut shown = Shown::of(element, None);
            let Rect { width, height, .. } = shown.appearance.rect;
            let size = Size { width: width.max(0.0), height: height.max(0.0) };
            let rect = Rect::new(DRAWN_MARGIN, DRAWN_MARGIN, size.width, size.height);
            shown.appearance = Appearance { rect, rotation: 0.0, ..shown.appearance };
            let mut body = Content::new();
            self.placed(scene, element, &shown, &mut body);
            self.layer(scene, LayerOf { rank, element: Some(element.id), from: 0, size }, DRAWN_MARGIN, body, out);
        }
    }
}

/// Draws a Typst element as it looks on a slide `on` (its layout, its background) of a presentation, in a box
/// of `size`: one page, on nothing, with [`DRAWN_MARGIN`] around the box. All its steps are there.
///
/// ```
/// use decker_slides::{Presentation, Size, SlideAttrs, TypstBox};
/// use decker_typeset::slides::draw_typst;
/// use decker_typeset::{Engine, Files};
///
/// let disk = TypstBox { source: "#circle(radius: 20pt)".into() };
/// let (presentation, size) = (Presentation::new(), Size { width: 60.0, height: 50.0 });
/// let engine = Engine::new();
/// let page = draw_typst(&engine, &presentation, &SlideAttrs::default(), &disk, size, &Files::none(), &Default::default())?;
/// assert_eq!(page.page_size(0), Some((64.0, 54.0)));
/// # Ok::<(), String>(())
/// ```
///
/// # Errors
///
/// What Typst says of a source it refuses.
pub fn draw_typst(
    engine: &Engine,
    presentation: &Presentation,
    on: &SlideAttrs,
    typst: &TypstBox,
    size: Size,
    files: &Files,
    texts: &crate::Options,
) -> Result<Compiled, String> {
    // What a page takes its looks from, and one slide with the element alone.
    let mut alone = Presentation::new();
    alone.meta = presentation.meta.clone();
    alone.settings = presentation.settings.clone();
    presentation.themes().iter().for_each(|theme| alone.push_theme(theme.clone()));
    presentation.layouts().iter().for_each(|layout| alone.push_layout(layout.clone()));
    let slide = Container::Slide(alone.push_slide(on.clone()));
    let attrs = ElementAttrs { rect: Rect::of_size(size), ..ElementAttrs::default() };
    alone.push_element(&slide, attrs, ElementKind::Typst(typst.clone()));
    let options = Options { texts: texts.clone(), pages: Pages::Elements, ..Options::default() };
    let done = super::typeset(engine, &alone, files, &options).map_err(|refused| {
        let said: Vec<&str> = refused.0.iter().map(|one| one.message.as_str()).collect();
        said.join("; ")
    })?;
    match done.failed.into_values().next() {
        Some(message) => Err(message),
        None => Ok(done.compiled),
    }
}
