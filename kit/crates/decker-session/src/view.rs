//! The pages of an open document, and what changed in them since they were last sent.
//!
//! After a change the document is typeset again. Most pages come out the same: typing a
//! word on page 3 of 40 changes page 3, sometimes the pages after it. A window should
//! not draw forty pages for that, so the view remembers a fingerprint of each page it told
//! the window of, and reports only those that differ ([`View::news`]).
//!
//! In a long document typesetting the whole takes longer than the time between two keys.
//! Between two whole typesettings (`whole.rs`), the view shows an echo of what changed on the
//! pages it has ([`View::echo`]).

use std::collections::HashMap;
use std::sync::Arc;

use decker_doc::{BlockId, Diagnostic, Document, Place};
use decker_typeset::small::SmallPictures;
use decker_typeset::{Compiled, EchoPage, Engine, Files, Geometry, Ground, Options};
use serde::Serialize;
use ts_rs::TS;

use crate::whole::{Before, Early, Laid, State, Whole};

/// The most pages a document has to be typeset whole at every key.
pub(crate) const SHORT: usize = 3;

/// One page, as a window draws it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PageView {
    /// Its rank, from 0.
    pub index: usize,
    /// Its width, in points.
    pub width: f64,
    /// Its height, in points.
    pub height: f64,
    /// The number printed on it ("iv", "12"), when it has one.
    pub label: Option<String>,
    /// The page as an SVG picture.
    pub svg: String,
}

/// A page a window knows of without its picture: nobody looks at it (see [`View::look`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct BlankPage {
    /// Its rank, from 0.
    pub index: usize,
    /// Its width, in points.
    pub width: f64,
    /// Its height, in points.
    pub height: f64,
    /// The number printed on it ("iv", "12"), when it has one.
    pub label: Option<String>,
}

/// What a window was told of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Told {
    /// The fingerprint of the page then.
    pub(crate) print: u128,
    /// Whether its picture was sent, or only its size.
    pub(crate) drawn: bool,
    /// Whether photos or plots are in it, which were made for the size it was shown at.
    pub(crate) has_pictures: bool,
}

/// The pages shown between two whole typesettings (see [`decker_typeset::Ground::echo`]).
#[derive(Debug)]
struct Shown {
    /// The pages that differ from those typeset whole, and how to draw them.
    patches: Vec<EchoPage>,
    /// Where everything is on them.
    geometry: Geometry,
}

/// The typeset pages of a document, kept from one change to the next.
#[derive(Debug, Default)]
pub struct View {
    /// The last pages typeset; `None` before the first run, or if none ever succeeded.
    ground: Option<Arc<Ground>>,
    /// The state of the document that was last typeset whole, refused or not.
    state: Option<State>,
    /// The number of the last run taken: one started before it that ends after is dropped.
    taken: u64,
    /// The first and the last block of the ground, when only a stretch of the document was typeset
    /// (see [`View::open_with`]).
    stretch: Option<(BlockId, BlockId)>,
    /// What the typesetter had to say about the last run.
    said: Vec<Diagnostic>,
    /// The fingerprint of each page of the ground.
    prints: Vec<u128>,
    /// Pictures of pages of the ground drawn ahead, by rank, until they are sent.
    drawn: HashMap<usize, String>,
    /// What was changed since on the pages; `None` when they are as typeset whole.
    echo: Option<Shown>,
    /// The revision of the document whose letters are on the pages as shown; `None` before the first run.
    placed: Option<u64>,
    /// What the window was told of each page.
    told: Vec<Told>,
    /// The pages somebody looks at, first and last; `None` for all.
    look: Option<(usize, usize)>,
    /// How large they are shown.
    size: ShownSize,
}

/// How large a window shows the pages, and what makes the photos and the plots in them for that size:
/// drawn much smaller than they are, they lose their thin lines (see [`decker_typeset::small`]).
#[derive(Debug, Clone, Default)]
pub(crate) struct ShownSize {
    /// How many pixels a point takes; `None` while no window said it: pictures are then left whole.
    scale: Option<f64>,
    /// What makes them, and remembers those it made. Shared with the runs on other threads.
    small: Arc<SmallPictures>,
}

impl ShownSize {
    /// A page, or a part of one, with its pictures made for this size.
    pub(crate) fn fitted(&self, svg: String) -> String {
        match self.scale {
            Some(scale) => self.small.shrunk(svg, scale),
            None => svg,
        }
    }

    /// The pictures of pages, by rank, for this size. Several are made at once, each on a thread: a photo takes a
    /// good part of a tenth of a second to make smaller, and a window that scrolls asks a few pages together.
    pub(crate) fn drawn(&self, compiled: &Compiled, pages: &[usize]) -> HashMap<usize, String> {
        let draw = |index: &usize| Some((*index, self.fitted(compiled.svg(*index)?)));
        if self.scale.is_none() || pages.len() < 2 {
            return pages.iter().filter_map(draw).collect();
        }
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        // `scope` ends once its threads have, so they may use what is borrowed here.
        std::thread::scope(|scope| {
            let share = |some: &'_ [usize]| some.iter().filter_map(draw).collect::<Vec<_>>();
            let shares = pages.chunks(pages.len().div_ceil(threads));
            let started: Vec<_> = shares.map(|some| scope.spawn(move || share(some))).collect();
            // One that failed gives no page: the window keeps the one it has.
            started.into_iter().filter_map(|thread| thread.join().ok()).flatten().collect()
        })
    }

    /// Whether pictures made for the other are good for this one.
    fn is_same(&self, other: &ShownSize) -> bool {
        self.scale == other.scale
    }
}

impl View {
    /// What [`Job::run`](crate::whole::Job::run) needs of the view.
    pub(crate) fn before(&self) -> Before {
        Before { ground: self.ground.clone(), told: self.told.clone(), look: self.look, size: self.size.clone() }
    }

    /// Takes the pages of a run in the place of those there were. Gives whether they were
    /// taken: they are not when a run started later came first.
    ///
    /// When Typst refused the document as a whole (which setting failing blocks aside makes
    /// rare), the pages of the run before stay, and the refusal is a diagnostic.
    pub(crate) fn take(&mut self, whole: Whole) -> bool {
        if whole.number < self.taken {
            return false;
        }
        self.taken = whole.number;
        self.state = Some(whole.state);
        self.said = whole.said;
        if let Some(laid) = whole.laid {
            self.put(laid, whole.state.revision);
        }
        true
    }

    /// Takes pages that are not all right yet, until those of the same run come. The document
    /// does not count as typeset. Gives whether they were taken, as [`View::take`].
    pub(crate) fn take_early(&mut self, early: Early) -> bool {
        // A run that is done has the number `taken`.
        let news = early.number > self.taken;
        if news {
            self.put(early.laid, early.revision);
        }
        news
    }

    /// Puts new pages under everything: those of the document at a revision.
    fn put(&mut self, laid: Laid, revision: u64) {
        self.placed = Some(revision);
        let old = self.ground.replace(laid.ground);
        self.prints = laid.prints;
        // Drawn ahead for the size there was when the run started: another one draws them again.
        self.drawn = if laid.size.is_same(&self.size) { laid.drawn } else { HashMap::new() };
        self.echo = None;
        self.stretch = None;
        // Giving back the memory of a long document takes a moment, and nobody waits for it.
        if let Some(old) = old.filter(|old| old.typeset().compiled.page_count() > SHORT) {
            std::thread::spawn(move || drop(old));
        }
    }

    /// Shows a few pages while the whole is being typeset for the first time: `laid` is the document
    /// from one block to another, at a revision.
    pub(crate) fn open_with(&mut self, laid: Laid, revision: u64, ends: (BlockId, BlockId)) {
        self.put(laid, revision);
        self.stretch = Some(ends);
    }

    /// The first and the last block of the pages there are, when they are only a stretch of the
    /// document.
    pub(crate) fn stretch(&self) -> Option<(BlockId, BlockId)> {
        self.stretch
    }

    /// Whether a block starts on one of the pages that are shown.
    pub(crate) fn has(&self, block: BlockId) -> bool {
        let page = self.geometry().and_then(|geometry| Some(geometry.block(block)?.boxes.first()?.page));
        page.is_some_and(|page| page < self.prints.len())
    }

    /// Shows what changed on the pages there are, without typesetting the whole: `document` is the
    /// stretch of it that is shown, at a revision. Gives whether it could be: when not, the pages stay as they
    /// were.
    pub(crate) fn echo(&mut self, engine: &Engine, of: (&Document, u64), files: &Files, options: &Options) -> bool {
        let (document, revision) = of;
        let Some(ground) = &self.ground else { return false };
        let Some(echo) = ground.echo(engine, document, files, options) else { return false };
        // The last page of a stretch is not shown: it is not full.
        let patches = echo.pages.into_iter().filter(|page| page.index < self.prints.len()).collect();
        self.echo = Some(Shown { patches, geometry: echo.geometry });
        self.placed = Some(revision);
        true
    }

    /// The pages that differ from those typeset whole, and how to draw them.
    pub(crate) fn patches(&self) -> Vec<EchoPage> {
        let mut patches = self.echo.as_ref().map(|echo| echo.patches.clone()).unwrap_or_default();
        for strip in patches.iter_mut().flat_map(|patch| &mut patch.strips) {
            // `take` leaves an empty text in its place, until the fitted one is put there.
            strip.svg = self.size.fitted(std::mem::take(&mut strip.svg));
        }
        patches
    }

    /// The pages the window does not know as they are, by rank, each with whether it needs its picture.
    fn unknown(&self) -> Vec<(usize, bool)> {
        let of = |(index, print): (usize, &u128)| {
            // A page with something new on it is needed whole under it.
            let patched = self.echo.iter().flat_map(|echo| &echo.patches).any(|patch| patch.index == index);
            let drawn = patched || looked(self.look, index);
            let known = self.told.get(index).is_some_and(|told| told.print == *print && (told.drawn || !drawn));
            (!known).then_some((index, drawn))
        };
        self.prints.iter().enumerate().filter_map(of).collect()
    }

    /// What the window does not know yet of the pages: the pictures of those looked at, the
    /// sizes of the others. It is then taken as known.
    pub(crate) fn news(&mut self) -> (Vec<PageView>, Vec<BlankPage>) {
        let Some(ground) = self.ground.clone() else { return Default::default() };
        let compiled = &ground.typeset().compiled;
        let (mut pages, mut blank) = (Vec::new(), Vec::new());
        self.told.truncate(self.prints.len());
        let news = self.unknown();
        let missing = news.iter().filter(|(index, drawn)| *drawn && !self.drawn.contains_key(index));
        let missing: Vec<usize> = missing.map(|(index, _)| *index).collect();
        let made = self.size.drawn(compiled, &missing);
        self.drawn.extend(made);
        for (index, drawn) in news {
            let mut has_pictures = false;
            if drawn {
                let svg = self.drawn.remove(&index);
                has_pictures = svg.as_ref().is_some_and(|svg| svg.contains("<image"));
                pages.extend(svg.and_then(|svg| framed(compiled, index, svg)));
            } else if let Some((width, height)) = compiled.page_size(index) {
                blank.push(BlankPage { index, width, height, label: compiled.page_label(index) });
            }
            let told = Told { print: self.prints[index], drawn, has_pictures };
            match self.told.get_mut(index) {
                Some(place) => *place = told,
                None => self.told.push(told),
            }
        }
        (pages, blank)
    }

    /// Says which pages somebody looks at, first and last; `None` for all of them, which is
    /// how a view starts. The pictures of the others are made when they are looked at: in a
    /// long document most never are.
    pub fn look(&mut self, pages: Option<(usize, usize)>) {
        self.look = pages;
    }

    /// Says how many pixels a point of the pages takes in the window, zoom and sharpness of the screen
    /// included; `None` for pages with their pictures whole. At another size than before, the pages
    /// that have pictures are sent again, each when it is looked at.
    pub fn show_at(&mut self, scale: Option<f64>) {
        if self.size.scale == scale {
            return;
        }
        self.size.scale = scale;
        self.drawn.clear();
        for told in self.told.iter_mut().filter(|told| told.has_pictures) {
            told.drawn = false;
        }
    }

    /// Forgets what the window was told: all is said again. For a window that opens on a
    /// document already typeset.
    pub fn forget_reported(&mut self) {
        self.told.clear();
    }

    /// Whether the pages are those of this state of the document, typeset whole.
    pub(crate) fn shows(&self, state: State) -> bool {
        self.state == Some(state)
    }

    /// The state of the document last typeset whole.
    pub(crate) fn state(&self) -> Option<State> {
        self.state
    }

    /// What the typesetter had to say about the last run.
    pub(crate) fn said(&self) -> &[Diagnostic] {
        &self.said
    }

    /// How many pages there are.
    pub fn page_count(&self) -> usize {
        self.prints.len()
    }

    /// Whether the document is so short that it is typeset whole at every key: it takes no
    /// longer than an echo.
    pub(crate) fn is_short(&self) -> bool {
        self.stretch.is_none() && self.ground.is_some() && self.page_count() <= SHORT
    }

    /// Where everything is on the pages as they are shown; `None` before the first run.
    pub fn geometry(&self) -> Option<&Geometry> {
        let whole = || self.ground.as_ref().map(|ground| ground.geometry());
        self.echo.as_ref().map(|echo| &echo.geometry).or_else(whole)
    }

    /// Where the lines of the text are, for the keys that go by lines. `None` when the pages are those of
    /// another revision than this one: their lines do not end where those of the text do.
    pub(crate) fn lines(&self, revision: u64) -> Option<&Geometry> {
        self.geometry().filter(|_| self.placed == Some(revision))
    }

    /// Whether the compiled pages are made for a window only: numbers that wait to be updated are
    /// written in them, or chapters still have old ones.
    pub(crate) fn has_waiting_numbers(&self) -> bool {
        let typeset = self.ground.as_ref().map(|ground| ground.typeset());
        typeset.is_some_and(|typeset| typeset.held || typeset.compiled.has_old_numbers())
    }

    /// The document the compiled pages show; `None` before the first run.
    pub(crate) fn document(&self) -> Option<&Document> {
        self.ground.as_ref().map(|ground| ground.document())
    }

    /// What came out of the last whole typesetting; `None` before the first run.
    pub(crate) fn typeset(&self) -> Option<&decker_typeset::Typeset> {
        self.ground.as_ref().map(|ground| ground.typeset())
    }

    /// The compiled pages, for an export to PDF; `None` before the first run. They are those
    /// last typeset whole: what is typed since is not on them.
    pub fn compiled(&self) -> Option<&Compiled> {
        self.ground.as_ref().map(|ground| &ground.typeset().compiled)
    }
}

/// Whether a page is one of those looked at.
pub(crate) fn looked(look: Option<(usize, usize)>, index: usize) -> bool {
    look.is_none_or(|(first, last)| (first..=last).contains(&index))
}

/// One page of compiled pages, drawn.
pub(crate) fn page(compiled: &Compiled, index: usize) -> Option<PageView> {
    framed(compiled, index, compiled.svg(index)?)
}

/// One page of compiled pages, from its picture.
fn framed(compiled: &Compiled, index: usize, svg: String) -> Option<PageView> {
    let (width, height) = compiled.page_size(index)?;
    Some(PageView { index, width, height, label: compiled.page_label(index), svg })
}

/// A file of the document that Typst refused (its definitions, its template), as a
/// diagnostic at its line.
pub(crate) fn file_problem(problem: &decker_typeset::FileProblem) -> Diagnostic {
    let place = Place::File { name: problem.file.clone(), line: problem.line };
    let message = format!("Could not use {}: {}.", problem.file, problem.message);
    decker_typeset::left_out("typeset.file", place, &problem.message, message)
        .with_hint("The document is shown without this file.")
}

/// The diagnostics for fonts a layout names that are not there.
pub(crate) fn missing_font_diagnostics(missing: &[decker_typeset::MissingFont]) -> Vec<Diagnostic> {
    let place = || Place::File { name: decker_typeset::FONTS_FOLDER.to_string(), line: None };
    missing.iter().map(|font| Diagnostic::warning("typeset.font-missing", place(), font.message())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whole::Job;
    use std::collections::BTreeSet;

    /// Typesets a text whole and gives the ranks of the pages with a picture, of those without,
    /// and the codes of the diagnostics.
    fn refreshed(view: &mut View, engine: &Engine, text: &str) -> (Vec<usize>, Vec<usize>, Vec<&'static str>) {
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let job = Job {
            number: 0,
            state: State::default(),
            document,
            files: Files::none(),
            options: Options::default(),
            before: view.before(),
        };
        view.take(job.run(engine));
        let (pages, blank) = view.news();
        let said = view.said().iter().map(|one| one.code).collect();
        (pages.iter().map(|page| page.index).collect(), blank.iter().map(|page| page.index).collect(), said)
    }

    #[test]
    fn only_the_pages_that_changed_are_reported() {
        let engine = Engine::new();
        let mut view = View::default();
        let two_pages = "First page.\n\n\\newpage\n\nSecond page.\n";
        assert_eq!(refreshed(&mut view, &engine, two_pages).0, [0, 1], "all of them the first time");
        assert_eq!(view.page_count(), 2);

        assert_eq!(refreshed(&mut view, &engine, two_pages).0, [] as [usize; 0], "nothing changed");
        assert_eq!(refreshed(&mut view, &engine, &two_pages.replace("Second", "Last")).0, [1]);

        view.forget_reported();
        assert_eq!(refreshed(&mut view, &engine, two_pages).0.len(), 2);
    }

    #[test]
    fn a_page_nobody_looks_at_is_told_without_its_picture_until_it_is_looked_at() {
        let engine = Engine::new();
        let mut view = View::default();
        view.look(Some((0, 0)));
        let three = "One.\n\n\\newpage\n\nTwo.\n\n\\newpage\n\nThree.\n";
        let (pages, blank, _) = refreshed(&mut view, &engine, three);
        assert_eq!((pages, blank), (vec![0], vec![1, 2]));
        view.look(Some((1, 1)));
        let (pages, blank) = view.news();
        assert_eq!((pages.len(), pages[0].index, blank.len()), (1, 1, 0));
        // A page seen before that changes out of sight is told, and drawn when it is back.
        let (pages, blank, _) = refreshed(&mut view, &engine, &three.replace("One", "First"));
        assert_eq!((pages.len(), blank), (0, vec![0]));
        view.look(None);
        assert_eq!(view.news().0.iter().map(|page| page.index).collect::<Vec<_>>(), [0, 2]);
    }

    #[test]
    fn a_formula_typst_refuses_is_a_diagnostic_and_the_pages_are_still_there() {
        let engine = Engine::new();
        let mut view = View::default();
        let (pages, _, said) = refreshed(&mut view, &engine, "Sound.\n\nThe speed $speed = 1$.\n");
        assert_eq!((pages, said), (vec![0], vec!["typeset.formula"]));
        assert!(view.geometry().is_some() && view.compiled().is_some());
    }
}
