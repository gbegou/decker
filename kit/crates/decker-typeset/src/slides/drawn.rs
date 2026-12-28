//! Elements drawn alone, for the files of programs that cannot hold them: a Typst element of a slide is a
//! picture in a PowerPoint file, and a formula has one beside it for those that do not read Office math.

use decker_slides::{Appearance, Container, ElementAttrs, ElementKind, Presentation, Rect, Size, Slide, SlideAttrs};

use super::elements::Shown;
use super::layers::LayerOf;
use super::page::Scene;
use super::{Options, Pages, Writer};
use crate::engine::{Compiled, Engine};
use crate::files::Files;
use crate::source::Content;

/// The room left around an element drawn alone on each side, in points: a line along the edge of its box is
/// drawn half outside it.
pub const DRAWN_MARGIN: u16 = 2;

impl Writer<'_> {
    /// Writes each element of a slide on a page of its own (see [`Pages::Elements`]).
    pub(super) fn write_each(&mut self, scene: &Scene, slide: &Slide, margin: f64, out: &mut Content) {
        for (rank, element) in slide.elements.iter().enumerate() {
            let mut shown = Shown::of(element, None);
            let Rect { width, height, .. } = shown.appearance.rect;
            let size = Size { width: width.max(0.0), height: height.max(0.0) };
            let rect = Rect::new(margin, margin, size.width, size.height);
            shown.appearance = Appearance { rect, rotation: 0.0, ..shown.appearance };
            let mut body = Content::new();
            self.placed(scene, element, &shown, &mut body);
            self.layer(scene, LayerOf { rank, element: Some(element.id), from: 0, size }, margin, body, out);
        }
    }
}

/// Draws an element as it looks on a slide `on` (its layout, its background) of a presentation, in a box
/// of `size`: one page, on nothing, with `margin` points around the box. All its builds are played.
///
/// ```
/// use decker_slides::{ElementKind, Presentation, Size, SlideAttrs, TypstBox};
/// use decker_typeset::slides::draw_element;
/// use decker_typeset::{Engine, Files};
///
/// let disk = ElementKind::Typst(TypstBox { source: "#circle(radius: 20pt)".into() });
/// let (presentation, size) = (Presentation::new(), Size { width: 60.0, height: 50.0 });
/// let engine = Engine::new();
/// let on = SlideAttrs::default();
/// let page = draw_element(&engine, (&presentation, &on), &disk, (size, 2), &Files::none(), &Default::default())?;
/// assert_eq!(page.page_size(0), Some((64.0, 54.0)));
/// # Ok::<(), String>(())
/// ```
///
/// # Errors
///
/// What Typst says of a source it refuses.
pub fn draw_element(
    engine: &Engine,
    (presentation, on): (&Presentation, &SlideAttrs),
    kind: &ElementKind,
    (size, margin): (Size, u16),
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
    alone.push_element(&slide, attrs, kind.clone());
    let options = Options { texts: texts.clone(), pages: Pages::Elements(margin), ..Options::default() };
    let done = super::typeset(engine, &alone, files, &options).map_err(|refused| {
        let said: Vec<&str> = refused.0.iter().map(|one| one.message.as_str()).collect();
        said.join("; ")
    })?;
    match done.failed.into_values().next() {
        Some(message) => Err(message),
        None => Ok(done.compiled),
    }
}
