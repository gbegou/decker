//! The pages of an open presentation, and which of them changed since they were last
//! sent.
//!
//! The document's view (`view.rs`) reports pages by their rank. A presentation's pages
//! are reported by **slide**: each slide has one page (the presentation is typeset
//! with [`Pages::Slides`]), and the fingerprint of that page is kept under the slide's
//! id. A slide that is edited is sent again; a slide that is only moved in the sorter
//! keeps its fingerprint and is not. In a talk of a hundred slides, typing in a title
//! sends one page.
//!
//! Typst's fingerprint of a page
//! ([`Compiled::page_fingerprint`](decker_typeset::Compiled::page_fingerprint)) is quick, but it also covers what is not drawn (where the page's bookmarks are among all of them),
//! and changes on every page when a slide is added. So when it changes, the page is
//! drawn, and sent only if the drawing differs from the one sent before. Each page is
//! drawn at most once a refresh, and only when Typst says something about it moved.
//! (A slide moved to or from the first rank is sent again all the same: Typst nests
//! the groups of the first page differently, which changes its drawing, not its look.)
//!
//! The view also keeps what Typst refused. An element set aside stays set aside, from
//! one run to the next, as long as it is not changed: Typst is then not asked again,
//! each time, about something it refused already (each refusal costs a compilation).
//! An element that is changed is tried again. [`SlideView::forget_failed`] tries them
//! all again, for when a file they may need changed.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use decker_doc::{Diagnostic, Place};
use decker_slides::{slide_count, Container, Element, ElementId, Output, Presentation, SlideAttrs, SlideId};
use decker_typeset::slides::{geometry, typeset, Options, PageOf, Pages, SlideGeometry, Typeset, LAYER_MARGIN};
use decker_typeset::{Engine, Files};

use super::shown::{LayerPicture, SlideLayer, SlideLayers, SlidePage, SlidesPdf};
use crate::view::{page, PageView};

/// The typeset pages of a presentation, kept from one change to the next.
#[derive(Debug, Default)]
pub(crate) struct SlideView {
    /// The last pages that could be typeset, one a slide; `None` before the first run,
    /// or if none ever succeeded.
    typeset: Option<Typeset>,
    /// What was reported of the page of each slide: Typst's fingerprint of the page,
    /// and a fingerprint of its drawing.
    reported: HashMap<SlideId, Reported>,
    /// The elements Typst refused, as they were then, with what it said.
    failed: BTreeMap<ElementId, (Element, String)>,
    /// The pages of the talk, one page a click, for presenting, with the revision they
    /// were typeset at: made when first asked for, and again when the presentation
    /// changed.
    clicks: Option<(u64, Typeset)>,
    /// The slides in layers, for the windows that play their builds, with the revision
    /// and the output they were typeset at: made and made again as `clicks`.
    layers: Option<(u64, Option<Output>, Typeset)>,
    /// The preamble of the presentation at the last run: when it changes, what Typst
    /// refused is tried again, since elements may use what it defines.
    preamble: String,
    /// Where the letters of the slide last asked for are, on the pages as last typeset:
    /// read when first asked for, kept until the next run.
    letters: Option<(SlideId, SlideGeometry)>,
}

impl SlideView {
    /// Typesets the presentation, one page a slide, and gives the pages of the slides
    /// that differ from those reported before, with what the typesetter has to say.
    ///
    /// When Typst refuses the presentation as a whole (what is wrong is not in an
    /// element), the pages of the run before stay, no page is reported, and the refusal
    /// is a diagnostic.
    pub fn refresh(
        &mut self,
        engine: &Engine,
        presentation: &Presentation,
        files: &Files,
        options: &Options,
    ) -> (Vec<SlidePage>, Vec<Diagnostic>) {
        if self.preamble != presentation.settings.preamble {
            self.preamble.clone_from(&presentation.settings.preamble);
            self.failed.clear();
        }
        let options = Options { pages: Pages::Slides, failed: self.still_failed(presentation), ..options.clone() };
        let done = match typeset(engine, presentation, files, &options) {
            Ok(done) => done,
            Err(error) => {
                let said: Vec<&str> = error.0.iter().map(|one| one.message.as_str()).collect();
                let message = format!("The presentation cannot be typeset: {}.", said.join("; "));
                let refusal = Diagnostic::error("typeset.refused", Place::Document, message)
                    .with_hint("The slides shown are those from before the change.");
                return (Vec::new(), vec![refusal]);
            }
        };
        let mut reported = HashMap::new();
        let mut pages = Vec::new();
        for (index, PageOf { slide, .. }) in done.written.pages.iter().enumerate() {
            let Some(page_print) = done.compiled.page_fingerprint(index) else { continue };
            let before = self.reported.get(slide).copied();
            // Typst says nothing moved: the page is the one reported.
            if let Some(same) = before.filter(|before| before.page == page_print) {
                reported.insert(*slide, same);
                continue;
            }
            let Some(drawn) = page(&done.compiled, index) else { continue };
            let drawing = fingerprint(&drawn.svg);
            if before.is_none_or(|before| before.drawing != drawing) {
                pages.push(SlidePage { slide: *slide, page: drawn });
            }
            reported.insert(*slide, Reported { page: page_print, drawing });
        }
        self.reported = reported;
        self.failed = done
            .failed
            .iter()
            .filter_map(|(id, said)| Some((*id, (presentation.element(*id)?.clone(), said.clone()))))
            .collect();
        let mut diagnostics = done.diagnostics(presentation);
        diagnostics.extend(crate::view::missing_font_diagnostics(&decker_typeset::missing_presentation_fonts(
            engine,
            files,
            presentation,
        )));
        self.typeset = Some(done);
        self.letters = None;
        (pages, diagnostics)
    }

    /// The elements set aside before that are still as they were then.
    fn still_failed(&self, presentation: &Presentation) -> BTreeMap<ElementId, String> {
        let unchanged = self.failed.iter().filter(|(id, (was, _))| presentation.element(**id) == Some(was));
        unchanged.map(|(id, (_, said))| (*id, said.clone())).collect()
    }

    /// Forgets which pages were reported: the next [`SlideView::refresh`] gives them
    /// all. For a window that opens on a presentation already typeset.
    pub fn forget_reported(&mut self) {
        self.reported.clear();
    }

    /// Forgets what Typst refused: every element is tried again at the next
    /// [`SlideView::refresh`]. For when a file of the folder changed (a missing picture
    /// may be there now), or the preamble, which elements may use.
    pub fn forget_failed(&mut self) {
        self.failed.clear();
    }

    /// The elements set aside at the last run, with what Typst said.
    pub fn failed(&self) -> impl Iterator<Item = (ElementId, &str)> {
        self.failed.iter().map(|(id, (_, said))| (*id, said.as_str()))
    }

    /// How many pages there are: one a slide.
    pub fn page_count(&self) -> usize {
        self.typeset.as_ref().map_or(0, |done| done.compiled.page_count())
    }

    /// Where the letters of the elements of a slide are, on the pages as last typeset;
    /// `None` before the first run. Read from the page the first time it is asked for,
    /// then kept until the next run.
    pub fn letters(&mut self, slide: SlideId) -> Option<&SlideGeometry> {
        let done = self.typeset.as_ref()?;
        if self.letters.as_ref().is_none_or(|(of, _)| *of != slide) {
            self.letters = Some((slide, geometry(done, slide)));
        }
        self.letters.as_ref().map(|(_, found)| found)
    }

    /// The page of a layout or a theme, as the canvas shows it while it is edited: the
    /// page of a slide that uses it and has nothing of its own. `None` for a slide or a
    /// group, or when Typst refuses it.
    ///
    /// It is typeset apart, as a presentation of that one slide (with the same themes,
    /// layouts and settings): the slides' own pages are not touched.
    pub fn design_page(asked: &Asked<'_>, container: &Container) -> Option<PageView> {
        let name = match container {
            Container::Layout(name) | Container::Theme(name) => name.clone(),
            Container::Slide(_) | Container::Group(_) => return None,
        };
        let source = asked.presentation;
        let mut design = Presentation::new();
        design.meta = source.meta.clone();
        design.settings = source.settings.clone();
        for theme in source.themes() {
            design.push_theme(theme.clone());
        }
        for layout in source.layouts() {
            design.push_layout(layout.clone());
        }
        design.push_slide(SlideAttrs { layout: Some(name), ..SlideAttrs::default() });
        let options = Options { pages: Pages::Slides, ..asked.options.clone() };
        let done = typeset(asked.engine, &design, asked.files, &options).ok()?;
        page(&done.compiled, 0)
    }

    /// The talk typeset one page a click, at `revision`: kept, and made again only when
    /// the revision moved. Only the slides of the talk are in it, numbered among
    /// themselves. The elements refused on the canvas are set aside here too.
    ///
    /// # Errors
    ///
    /// What Typst said, as a sentence, when it refused the presentation as a whole.
    pub fn clicks(
        &mut self,
        engine: &Engine,
        presentation: &Presentation,
        files: &Files,
        options: &Options,
        revision: u64,
    ) -> Result<&Typeset, String> {
        let fresh = self.clicks.as_ref().is_some_and(|(at, _)| *at == revision);
        if !fresh {
            let failed = self.still_failed(presentation);
            let options = Options { pages: Pages::Clicks, output: Some(Output::Talk), failed, ..options.clone() };
            let done = typeset(engine, presentation, files, &options).map_err(|error| error.to_string())?;
            self.clicks = Some((revision, done));
        }
        // `as_ref` lends what is inside the `Option`; it was set just above if missing.
        self.clicks.as_ref().map(|(_, done)| done).ok_or_else(|| String::from("The clicks were not typeset."))
    }

    /// The pages of an output of the presentation. The talk's are those kept for presenting
    /// (made then if needed); those of every slide are the editor's, as last typeset; the
    /// handout's and the notes' are typeset then and not kept: they are made only on export,
    /// and their numbers differ from the editor's.
    ///
    /// The answer is a `Cow` ("clone on write"): a loan of the pages that are kept, or pages
    /// of its own.
    ///
    /// # Errors
    ///
    /// A sentence: there are no pages yet, the output has no slide, or Typst refused the
    /// presentation.
    pub fn output(&mut self, asked: Asked<'_>, of: SlidesPdf) -> Result<Cow<'_, Typeset>, String> {
        let presentation = asked.presentation;
        let (pages, output) = of.typesetting();
        // An output of no slide would still be one empty page: Typst always makes one.
        match output {
            Some(Output::Talk) if slide_count(presentation.slides(), Output::Talk) == 0 => {
                return Err(String::from("No slide is in the talk: each is a draft or in the handout only."));
            }
            Some(Output::Handout) if slide_count(presentation.slides(), Output::Handout) == 0 => {
                return Err(String::from("No slide is in the handout: each is a draft or in the talk only."));
            }
            _ => {}
        }
        match of {
            SlidesPdf::Everything => {
                let kept = self.typeset.as_ref();
                kept.map(Cow::Borrowed).ok_or_else(|| String::from("The presentation has no pages yet."))
            }
            SlidesPdf::Talk => {
                self.clicks(asked.engine, presentation, asked.files, asked.options, asked.revision).map(Cow::Borrowed)
            }
            SlidesPdf::Handout | SlidesPdf::Notes => {
                let failed = self.still_failed(presentation);
                let options = Options { pages, output, failed, ..asked.options.clone() };
                let made = typeset(asked.engine, presentation, asked.files, &options);
                made.map(Cow::Owned).map_err(|error| error.to_string())
            }
        }
    }

    /// The page that shows a slide at a click, to present: the slide as first shown at
    /// click 0, then with its builds played up to the click. A click past the slide's
    /// last gives its last page. `Ok(None)` when there is no such slide in the talk.
    ///
    /// # Errors
    ///
    /// As [`SlideView::clicks`].
    pub fn presented(&mut self, asked: Asked<'_>, slide: SlideId, click: u32) -> Result<Option<SlidePage>, String> {
        let done = self.clicks(asked.engine, asked.presentation, asked.files, asked.options, asked.revision)?;
        let ofs = done.written.pages.iter().enumerate().filter(|(_, of)| of.slide == slide);
        // The page of the click, or the last of the slide's pages before it.
        let index = ofs.take_while(|(_, of)| of.click.is_none_or(|at| at <= click)).map(|(index, _)| index).last();
        Ok(index.and_then(|index| page(&done.compiled, index)).map(|page| SlidePage { slide, page }))
    }

    /// The layers of a slide, to play its builds: typeset when first asked for, then kept
    /// until the next change. `Ok(None)` when the slide has no builds, or does not exist.
    ///
    /// The numbers are those of the talk; a slide that is not in the talk (a draft whose
    /// builds are being made) is typeset with every slide, as the editor's pages are.
    ///
    /// # Errors
    ///
    /// As [`SlideView::clicks`].
    pub fn layers(&mut self, asked: Asked<'_>, slide: SlideId) -> Result<Option<SlideLayers>, String> {
        let Some(found) = asked.presentation.slide(slide).filter(|slide| slide.last_step() > 0) else {
            return Ok(None);
        };
        let output = Some(Output::Talk).filter(|talk| found.attrs.visibility.is_in(*talk));
        let fresh = self.layers.as_ref().is_some_and(|(at, of, _)| (*at, *of) == (asked.revision, output));
        if !fresh {
            let failed = self.still_failed(asked.presentation);
            let options = Options { pages: Pages::Layers, output, failed, ..asked.options.clone() };
            let done =
                typeset(asked.engine, asked.presentation, asked.files, &options).map_err(|error| error.to_string())?;
            self.layers = Some((asked.revision, output, done));
        }
        Ok(self.layers.as_ref().map(|(_, _, done)| layers_of(done, slide)))
    }

    /// The same page as [`SlideView::presented`], as a PNG picture `pixels` pixels to the
    /// point; `Ok(None)` when there is no such slide.
    ///
    /// # Errors
    ///
    /// As [`SlideView::clicks`].
    pub fn presented_png(
        &mut self,
        asked: Asked<'_>,
        slide: SlideId,
        click: u32,
        pixels: f32,
    ) -> Result<Option<Vec<u8>>, String> {
        let done = self.clicks(asked.engine, asked.presentation, asked.files, asked.options, asked.revision)?;
        let ofs = done.written.pages.iter().enumerate().filter(|(_, of)| of.slide == slide);
        let index = ofs.take_while(|(_, of)| of.click.is_none_or(|at| at <= click)).map(|(index, _)| index).last();
        Ok(index.and_then(|index| done.compiled.png(index, pixels)))
    }
}

/// The layers of a slide out of the pages typeset, back to front.
fn layers_of(done: &Typeset, slide: SlideId) -> SlideLayers {
    let mut layers: Vec<SlideLayer> = Vec::new();
    for (index, of) in done.written.pages.iter().enumerate().filter(|(_, of)| of.slide == slide) {
        let (Some(layer), Some(page)) = (of.layer, page(&done.compiled, index)) else { continue };
        // The pictures of a layer follow each other; a rank not met yet starts the next.
        if layers.len() <= layer.rank {
            let margin = if layer.element.is_some() { LAYER_MARGIN } else { 0.0 };
            layers.push(SlideLayer { element: layer.element, margin, pictures: Vec::new() });
        }
        if let Some(last) = layers.last_mut() {
            last.pictures.push(LayerPicture { from: layer.from, size: layer.size, svg: page.svg });
        }
    }
    SlideLayers { slide, layers }
}

/// What was reported of the page of a slide.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Reported {
    /// Typst's fingerprint of the page.
    page: u128,
    /// A fingerprint of its drawing (the SVG sent).
    drawing: u64,
}

/// A number worked out from the drawing of a page, the same for equal drawings (a
/// "hash").
///
/// The labels Typst writes in the drawing (`data-typst-label="decker-t-12"`) are left
/// out: they number the texts of the whole presentation, so adding a text box on one
/// slide renumbers those of every slide after it, which look the same. No window reads
/// them (where texts are is worked out on this side).
fn fingerprint(svg: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    const LABEL: &str = " data-typst-label=\"";
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut rest = svg;
    // Each turn hashes what comes before the next label, and skips the label.
    while let Some(start) = rest.find(LABEL) {
        rest[..start].hash(&mut hasher);
        let after = &rest[start + LABEL.len()..];
        rest = after.find('"').map_or("", |end| &after[end + 1..]);
    }
    rest.hash(&mut hasher);
    hasher.finish()
}

/// What typesetting the clicks needs, gathered so that the calls stay short.
///
/// `'a` (a lifetime) says that it only lends what it gathers, for the time of one call.
#[derive(Clone, Copy)]
pub(crate) struct Asked<'a> {
    /// The typesetter.
    pub engine: &'a Engine,
    /// The presentation.
    pub presentation: &'a Presentation,
    /// The files of its folder.
    pub files: &'a Files,
    /// What the typesetter is told of the companions.
    pub options: &'a Options,
    /// The revision of the presentation.
    pub revision: u64,
}
