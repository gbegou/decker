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
//! the groups of the first page differently, which changes its drawing, not its style.)
//!
//! A change is shown by the page of its slide **typeset alone** ([`SlideView::show_alone`]),
//! which takes the same time in a talk of ten slides and of three hundred; the whole
//! presentation follows a moment later, on another thread (`whole.rs`).
//!
//! The view also keeps what Typst refused. An element set aside stays set aside, from
//! one run to the next, as long as it is not changed: Typst is then not asked again,
//! each time, about something it refused already (each refusal costs a compilation).
//! An element that is changed is tried again. [`SlideView::forget_failed`] tries them
//! all again, for when a file they may need changed.

use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use decker_doc::{usual_of_slides, Audience, Diagnostic};
use decker_science::Values;
use decker_slides::{Container, Element, ElementId, Output, Presentation, SlideAttrs, SlideId, SlidesPdf};
use decker_typeset::slides::{
    geometry, stands_alone, typeset, typeset_after, Options, Pages, SlideGeometry, Typeset, LAYER_MARGIN,
};
use decker_typeset::{Engine, Files};

use super::shown::{printed, LayerPicture, Printed, SlideLayer, SlideLayers, SlidePage};
use super::whole::{failed_in, fingerprint, Reported, SlideJob, SlideWhole, SlidesLaid};
use crate::view::{page, PageView};
use crate::whole::State;

/// The typeset pages of a presentation, kept from one change to the next.
#[derive(Debug, Default)]
pub(crate) struct SlideView {
    /// The last pages that could be typeset, one a slide; `None` before the first run,
    /// or if none ever succeeded.
    typeset: Option<Arc<Typeset>>,
    /// The revision of the presentation those pages are of.
    placed: u64,
    /// The state of the presentation last typeset whole, refused or not.
    state: Option<State>,
    /// What the typesetter said of them.
    said: Vec<Diagnostic>,
    /// The page typeset alone last, with its slide and the revision.
    alone: Option<(SlideId, u64, Typeset)>,
    /// The slides whose page was shown alone since the last whole run, with the revision.
    shown_alone: HashMap<SlideId, u64>,
    /// The pages that changed and were not sent yet.
    fresh: Vec<SlidePage>,
    /// What was reported of the page of each slide: Typst's fingerprint of the page,
    /// and a fingerprint of its drawing.
    reported: HashMap<SlideId, Reported>,
    /// The elements Typst refused, as they were then, with what it said.
    failed: BTreeMap<ElementId, (Element, String)>,
    /// The pages of the talk, one page a click, for presenting, with the state they
    /// were typeset at: made when first asked for, and again when the presentation
    /// changed.
    clicks: Option<(PlayedOf, Typeset)>,
    /// The slides in layers, for the windows that play their builds, with the state and the
    /// output they were typeset at: made and made again as `clicks`, when a slide cannot be
    /// typeset alone.
    layers: Option<(PlayedOf, Option<Output>, Typeset)>,
    /// The slides typeset alone to be presented, at one state.
    played: Played,
    /// The preamble of the presentation at the last run: when it changes, what Typst
    /// refused is tried again, since elements may use what it defines.
    preamble: String,
    /// Where the letters of the slide last asked for are, on the pages as last typeset:
    /// read when first asked for, kept until the next run.
    letters: Option<(SlideId, SlideGeometry)>,
}

impl SlideView {
    /// What is needed to typeset the presentation whole, one page a slide, here or on
    /// another thread.
    pub fn job(&mut self, state: State, presentation: &Presentation, files: Files, options: &Options) -> SlideJob {
        let options = self.canvas_options(presentation, options);
        let (before, reported) = (self.typeset.clone(), self.reported.clone());
        SlideJob { state, presentation: presentation.clone(), files, options, before, reported }
    }

    /// Takes what came out of a job. Says no, and drops it, when the pages here are newer.
    ///
    /// When Typst refused the presentation as a whole (what is wrong is not in an element),
    /// the pages of the run before stay, and the refusal is among what is said.
    ///
    /// The person may have gone on: the page of a slide that was shown alone since is left as
    /// it is, being newer.
    pub fn take(&mut self, whole: SlideWhole) -> bool {
        if self.state.is_some_and(|state| state.revision > whole.state.revision) {
            return false;
        }
        self.state = Some(whole.state);
        self.said = whole.said;
        let Some(SlidesLaid { typeset, mut reported, pages }) = whole.laid else { return true };
        // One the window lost since has nothing newer to keep: the page of the run is sent.
        let known = &self.reported;
        self.shown_alone.retain(|slide, revision| *revision > whole.state.revision && known.contains_key(slide));
        for slide in self.shown_alone.keys() {
            if let Some(newer) = self.reported.get(slide) {
                reported.insert(*slide, newer.clone());
            }
        }
        // A page the window lost since (its slide was deleted, then came back; a window opened)
        // is one the job took for known: another run sends it.
        let count = reported.len();
        reported.retain(|slide, _| self.reported.contains_key(slide) || pages.iter().any(|page| page.slide == *slide));
        if reported.len() < count {
            self.state = None;
        }
        self.reported = reported;
        // A page of the run before that was not sent yet, and that this run found unchanged, is
        // still to be sent: the run took it for known.
        let pages: Vec<_> = pages.into_iter().filter(|page| !self.shown_alone.contains_key(&page.slide)).collect();
        self.fresh.retain(|page| pages.iter().all(|newer| newer.slide != page.slide));
        self.fresh.extend(pages);
        if whole.is_early {
            // What stands in is not refused, and another run comes.
            self.state = None;
        } else {
            self.failed = failed_in(&typeset, &whole.presentation);
        }
        self.typeset = Some(typeset);
        self.placed = whole.state.revision;
        self.letters = None;
        true
    }

    /// Typesets the page of one slide alone and notes it as shown: what a key changes, long
    /// before the whole presentation is typeset. Says no when the page would not be the one the
    /// slide has among the others, or when Typst refuses it.
    pub fn show_alone(&mut self, asked: Asked<'_>, slide: SlideId) -> bool {
        if !stands_alone(asked.presentation, slide, asked.options) {
            return false;
        }
        let Some(rank) = asked.presentation.slides().iter().position(|one| one.id == slide) else { return false };
        let options = self.canvas_options(asked.presentation, asked.options);
        let options = Options { only: Some(slide), ..options };
        let before = self.alone.as_ref().filter(|(of, ..)| *of == slide).map(|(.., done)| done);
        let done = typeset_after(asked.engine, asked.presentation, asked.files, &options, before);
        let Some(done) = done.ok().filter(|_| !asked.files.had_to_wait()) else {
            return false;
        };
        let Some(drawn) = page(&done.compiled, 0) else { return false };
        let drawing = fingerprint(&drawn.svg);
        if self.reported.get(&slide).is_none_or(|before| before.drawing != drawing) {
            self.fresh.retain(|page| page.slide != slide);
            self.fresh.push(SlidePage { slide, page: PageView { index: rank, ..drawn } });
            self.reported.insert(slide, Reported { page: 0, drawing, words: None });
        }
        self.failed.extend(failed_in(&done, asked.presentation));
        self.shown_alone.insert(slide, asked.state.revision);
        self.alone = Some((slide, asked.state.revision, done));
        self.letters = None;
        true
    }

    /// What the typesetter is told for the pages of the canvas. A change of the preamble has
    /// what Typst refused tried again.
    fn canvas_options(&mut self, presentation: &Presentation, options: &Options) -> Options {
        if self.preamble != presentation.settings.preamble {
            self.preamble.clone_from(&presentation.settings.preamble);
            self.failed.clear();
        }
        Options { pages: Pages::Slides, failed: self.still_failed(presentation), ..options.clone() }
    }

    /// The pages that changed since this was last asked, to send to a window that is told of
    /// these slides. It forgets the pages of the others, and so must this.
    pub fn fresh(&mut self, slides: &[SlideId]) -> Vec<SlidePage> {
        let there: HashSet<SlideId> = slides.iter().copied().collect();
        self.reported.retain(|slide, _| there.contains(slide));
        std::mem::take(&mut self.fresh)
    }

    /// What the typesetter said of the last whole run.
    pub fn said(&self) -> &[Diagnostic] {
        &self.said
    }

    /// What came out of the last whole typesetting; `None` before the first run.
    pub fn typeset(&self) -> Option<&Typeset> {
        self.typeset.as_deref()
    }

    /// Whether the pages are those of this state of the presentation, typeset whole.
    pub fn shows(&self, state: State) -> bool {
        self.state == Some(state)
    }

    /// The elements set aside before that are still as they were then.
    fn still_failed(&self, presentation: &Presentation) -> BTreeMap<ElementId, String> {
        let unchanged = self.failed.iter().filter(|(id, (was, _))| presentation.element(**id) == Some(was));
        unchanged.map(|(id, (_, said))| (*id, said.clone())).collect()
    }

    /// Forgets which pages were reported: the next whole run gives them
    /// all. For a window that opens on a presentation already typeset.
    pub fn forget_reported(&mut self) {
        self.reported.clear();
        self.state = None;
    }

    /// Forgets what Typst refused: every element is tried again at the next
    /// run. For when a file of the folder changed (a missing picture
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

    /// Where the letters of the elements of a slide are, on its page as last typeset, alone or
    /// with the others; `None` before the first run. Read from the page the first time it is
    /// asked for, then kept until the next run.
    pub fn letters(&mut self, slide: SlideId) -> Option<&SlideGeometry> {
        if self.letters.as_ref().is_none_or(|(of, _)| *of != slide) {
            let alone = self.alone.as_ref().filter(|(of, revision, _)| *of == slide && *revision >= self.placed);
            let done = alone.map(|(.., done)| done).or(self.typeset.as_deref())?;
            self.letters = Some((slide, geometry(done, slide)));
        }
        self.letters.as_ref().map(|(_, found)| found)
    }

    /// Whether the page of a slide, as last typeset, is that of the presentation at a revision: the lines of
    /// another end elsewhere.
    pub fn is_placed(&self, slide: SlideId, revision: u64) -> bool {
        let alone = self.alone.as_ref().is_some_and(|(of, at, _)| *of == slide && *at == revision);
        alone || (self.typeset.is_some() && self.placed == revision)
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

    /// The talk typeset one page a click, or the edition presented: kept, and made again only when the presentation
    /// changed. Only its slides are in it, numbered among
    /// themselves. The elements refused on the canvas are set aside here too.
    ///
    /// # Errors
    ///
    /// What Typst said, as a sentence, when it refused the presentation as a whole.
    pub fn clicks(&mut self, asked: Asked<'_>) -> Result<&Typeset, String> {
        let fresh = self.clicks.as_ref().is_some_and(|(at, _)| *at == asked.played());
        if !fresh {
            let failed = self.still_failed(asked.presentation);
            let output = asked.edition.output;
            let options = Options { pages: Pages::Clicks, output, failed, ..asked.options.clone() };
            self.clicks = Some((asked.played(), asked.typeset(&options)?));
        }
        // `as_ref` lends what is inside the `Option`; it was set just above if missing.
        self.clicks.as_ref().map(|(_, done)| done).ok_or_else(|| String::from("Could not typeset the builds."))
    }

    /// The pages of an output of the presentation. The talk's are those kept for presenting
    /// (made then if needed); those of every slide are the editor's; the
    /// handout's and the notes' are typeset then and not kept: they are made only on export,
    /// and their numbers differ from the editor's. So are the pages of an edition that is asked for, and those with
    /// values that are not the presentation's.
    ///
    /// The answer is a `Cow` ("clone on write"): a loan of the pages that are kept, or pages
    /// of its own.
    ///
    /// # Errors
    ///
    /// A sentence: there are no pages yet, the output has no slide, or Typst refused the
    /// presentation.
    pub fn output(
        &mut self,
        asked: Asked<'_>,
        of: SlidesPdf,
        edition: Option<&str>,
    ) -> Result<Cow<'_, Typeset>, String> {
        let Printed { presentation, pages, output } = printed(asked.presentation, of, edition)?;
        if edition.is_some() || asked.edition.values.is_some() {
            let failed = self.still_failed(&presentation);
            let options = Options { pages, output, failed, ..asked.options.clone() };
            return Asked { presentation: &presentation, ..asked }.typeset(&options).map(Cow::Owned);
        }
        match of {
            SlidesPdf::Everything if self.shows(asked.state) => {
                let kept = self.typeset.as_deref();
                kept.map(Cow::Borrowed).ok_or_else(|| String::from("The presentation has no pages yet."))
            }
            // The pages of the canvas are not all up to date: those of the PDF are made.
            SlidesPdf::Everything => {
                let options = self.canvas_options(&presentation, asked.options);
                asked.typeset(&options).map(Cow::Owned)
            }
            SlidesPdf::Talk => self.clicks(asked).map(Cow::Borrowed),
            SlidesPdf::Handout | SlidesPdf::Sheets(_) | SlidesPdf::Notes => {
                let failed = self.still_failed(&presentation);
                let options = Options { pages, output, failed, ..asked.options.clone() };
                asked.typeset(&options).map(Cow::Owned)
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
        let done = self.pages_of(asked, slide)?;
        let index = at_click(done, slide, click);
        Ok(index.and_then(|index| page(&done.compiled, index)).map(|page| SlidePage { slide, page }))
    }

    /// Pages that show a slide click by click: its own alone, when they are the same, else
    /// those of the whole talk.
    fn pages_of(&mut self, asked: Asked<'_>, slide: SlideId) -> Result<&Typeset, String> {
        if !stands_alone(asked.presentation, slide, asked.options) {
            return self.clicks(asked);
        }
        let failed = self.still_failed(asked.presentation);
        let options = Options { pages: Pages::Clicks, output: asked.edition.output, failed, ..asked.options.clone() };
        self.played.slide(asked, slide, options)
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
        let output = asked.edition.output.filter(|output| found.attrs.is_in(*output));
        let failed = self.still_failed(asked.presentation);
        let options = Options { pages: Pages::Layers, output, failed, ..asked.options.clone() };
        if stands_alone(asked.presentation, slide, asked.options) {
            return self.played.slide(asked, slide, options).map(|done| Some(layers_of(done, slide)));
        }
        let fresh = self.layers.as_ref().is_some_and(|(at, of, _)| (at, *of) == (&asked.played(), output));
        if !fresh {
            self.layers = Some((asked.played(), output, asked.typeset(&options)?));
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
        let done = self.pages_of(asked, slide)?;
        Ok(at_click(done, slide, click).and_then(|index| done.compiled.png(index, pixels)))
    }
}

/// The page of a slide at a click, or the last of the slide's pages before it.
fn at_click(done: &Typeset, slide: SlideId, click: u32) -> Option<usize> {
    let ofs = done.written.pages.iter().enumerate().filter(|(_, of)| of.slide == slide);
    ofs.take_while(|(_, of)| of.click.is_none_or(|at| at <= click)).map(|(index, _)| index).last()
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
    /// The state of the presentation.
    pub state: State,
    /// The edition presented.
    pub edition: &'a PresentedEdition,
}

/// The edition that is presented: the talk, unless another is asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PresentedEdition {
    /// Its id.
    pub id: String,
    /// Which slides of the presentation given with it are presented; `None` for all of them.
    pub output: Option<Output>,
    /// The values of its own file; `None` for those of the presentation, which its state says.
    pub values: Option<Arc<Values>>,
}

impl Default for PresentedEdition {
    fn default() -> Self {
        PresentedEdition {
            id: usual_of_slides(Audience::Watches).to_string(),
            output: Some(Output::Talk),
            values: None,
        }
    }
}

/// What the pages kept for presenting were typeset from: the state of the presentation, and the edition.
type PlayedOf = (State, PresentedEdition);

impl Asked<'_> {
    /// What pages to present are typeset from now.
    fn played(&self) -> PlayedOf {
        (self.state, self.edition.clone())
    }

    /// Typesets the presentation with these options; the error is a sentence.
    fn typeset(&self, options: &Options) -> Result<Typeset, String> {
        typeset(self.engine, self.presentation, self.files, options).map_err(|error| error.to_string())
    }
}

/// The slides typeset alone to be presented: starting a talk, or going to the next slide,
/// takes the time of one slide whatever their number. Kept while the presentation does not
/// change: a speaker goes back, and several windows ask for the same slide.
#[derive(Debug, Default)]
struct Played {
    /// What they are of.
    of: PlayedOf,
    /// Their pages, one a click or one a layer.
    slides: HashMap<(SlideId, bool), Typeset>,
}

impl Played {
    /// The pages of a slide with these options.
    fn slide(&mut self, asked: Asked<'_>, slide: SlideId, options: Options) -> Result<&Typeset, String> {
        if self.of != asked.played() {
            self.slides.clear();
            self.of = asked.played();
        }
        // `entry` finds the place of the slide once, whether it is filled or not.
        match self.slides.entry((slide, options.pages == Pages::Layers)) {
            Entry::Occupied(kept) => Ok(kept.into_mut()),
            Entry::Vacant(place) => Ok(place.insert(asked.typeset(&Options { only: Some(slide), ..options })?)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slides::{OpenPresentation, SlideInput};
    use decker_slides::edit::{Position, Selection};

    /// A presentation of six slides, all shown, with its folder.
    fn talk(engine: &Engine) -> (tempfile::TempDir, OpenPresentation) {
        let folder = tempfile::tempdir().unwrap();
        decker_corpus::talk::write_to(6, folder.path()).unwrap();
        let (mut open, _) = OpenPresentation::open(folder.path(), "Ana").unwrap();
        assert_eq!(open.refresh(engine).pages.len(), 6);
        (folder, open)
    }

    /// Types a letter on a slide, by its rank, and gives the slide.
    fn letter(open: &mut OpenPresentation, rank: usize) -> SlideId {
        let (slide, text) = {
            let slide = &open.presentation().slides()[rank];
            (slide.id, slide.elements[1].id)
        };
        open.select(&Selection::caret(Position::paragraph(text, 0, 4)));
        open.input(SlideInput::Type("x".into())).unwrap();
        slide
    }

    #[test]
    fn a_page_not_sent_yet_is_not_forgotten_when_the_next_run_finds_it_unchanged() {
        let engine = Engine::new();
        let (_folder, mut open) = talk(&engine);
        let one = letter(&mut open, 1);
        let whole = open.job().run(&engine);
        assert!(open.take(whole));
        // Nothing is shown in between: no slide is selected, and the person went on.
        let two = letter(&mut open, 2);
        let whole = open.job().run(&engine);
        assert!(open.take(whole));
        let sent: Vec<SlideId> = open.refresh(&engine).pages.iter().map(|page| page.slide).collect();
        assert_eq!(sent, [one, two]);
    }

    #[test]
    fn a_window_that_opens_while_a_run_is_on_its_way_gets_every_page() {
        let engine = Engine::new();
        let (_folder, mut open) = talk(&engine);
        letter(&mut open, 1);
        let on_its_way = open.job();
        letter(&mut open, 2);
        let text = open.presentation().slides()[1].elements[1].id;
        open.select(&Selection::caret(Position::paragraph(text, 0, 0)));
        assert_eq!(open.first(&engine).map(|delta| delta.pages.len()), Some(1));
        open.forget_reported();
        open.take(on_its_way.run(&engine));
        let mut sent: HashSet<SlideId> = HashSet::new();
        for _ in 0..2 {
            sent.extend(open.refresh(&engine).pages.iter().map(|page| page.slide));
        }
        assert_eq!(sent.len(), 6);
    }
}
