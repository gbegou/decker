//! Typst run by hand, so that each part of a run can be timed and what it starts from chosen.
//!
//! It is the loop of `src/compile.rs`, with a clock between its steps and one more freedom:
//! [`Bench::part`] lays out a part of a document against the numbers and places of all of it.

use std::collections::HashMap;
use std::time::Instant;

use comemo::{Track, Tracked};
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Bytes, Content, Datetime, StyleChain, Target, TargetElem};
use typst::introspection::Introspector;
use typst::layout::PagedDocument;
use typst::syntax::{FileId, Source, VirtualPath};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, ROUTINES};

/// The most times a document is laid out, as in `src/compile.rs`.
const MOST_RUNS: usize = 5;

/// The time each part of a run took, in milliseconds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Phases {
    /// Reading the source and evaluating it.
    pub eval: f64,
    /// The first layout, from the numbers of before.
    pub first: f64,
    /// The layouts after it, from the numbers of the pages just made.
    pub again: f64,
    /// Asking whether the numbers still hold.
    pub check: f64,
    /// How many layouts there were.
    pub rounds: usize,
}

impl Phases {
    /// The whole run.
    pub fn total(&self) -> f64 {
        self.eval + self.first + self.again + self.check
    }
}

/// Pages, with the source they were made from.
pub struct Pages {
    /// Typst's document.
    pub document: PagedDocument,
    /// The source, whose pieces keep their numbers from one run to the next.
    pub source: Source,
    /// How long it took.
    pub phases: Phases,
}

/// The files, the fonts and the library Typst works with.
pub struct Bench {
    /// Typst's functions.
    library: LazyHash<Library>,
    /// The list of the fonts.
    book: LazyHash<FontBook>,
    /// The fonts.
    fonts: Vec<Font>,
    /// The files the source reads, by name: pictures, the bibliography, the templates.
    files: HashMap<String, Bytes>,
}

/// Milliseconds since a moment.
pub fn since(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

impl Bench {
    /// A bench with these files.
    pub fn new(files: Vec<(String, Vec<u8>)>) -> Bench {
        let fonts: Vec<Font> = typst_assets::fonts().flat_map(|data| Font::iter(Bytes::new(data))).collect();
        Bench {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            files: files.into_iter().map(|(name, data)| (name, Bytes::new(data))).collect(),
        }
    }

    /// Typesets a whole source, from the pages of a moment ago, as decker does today.
    pub fn whole(&self, name: &str, text: &str, before: Option<&Pages>) -> Result<Pages, String> {
        let nothing = Introspector::default();
        let known = before.map_or(&nothing, |pages| &pages.document.introspector);
        self.run(name, text, before.map(|pages| &pages.source), known, |document| document.introspector.clone())
    }

    /// Typesets a part of a document. `known` holds the numbers and places of the whole
    /// document; `placed` puts the pages just made among them.
    pub fn part(
        &self,
        name: &str,
        text: &str,
        before: Option<&Pages>,
        known: &Introspector,
        placed: impl Fn(&PagedDocument) -> Introspector,
    ) -> Result<Pages, String> {
        self.run(name, text, before.map(|pages| &pages.source), known, placed)
    }

    /// Lays a part of a document out once, with the numbers and places given; gives what it read
    /// of them, which can be asked whether other numbers would do as well.
    pub fn once(
        &self,
        name: &str,
        text: &str,
        before: Option<&Source>,
        known: &Introspector,
    ) -> Result<(PagedDocument, Source, Read), String> {
        let source = edited(name, text, before);
        let world = Desk { bench: self, main: source.clone() };
        let world: &dyn World = &world;
        let content = evaluate(world.track(), &source)?;
        let read = Read::new();
        let document = lay_out(world.track(), &content, known.track_with(&read))?;
        Ok((document, source, read))
    }

    /// A run: evaluates the source, then lays it out until the numbers hold.
    fn run(
        &self,
        name: &str,
        text: &str,
        before: Option<&Source>,
        known: &Introspector,
        placed: impl Fn(&PagedDocument) -> Introspector,
    ) -> Result<Pages, String> {
        let mut phases = Phases::default();
        let start = Instant::now();
        let source = edited(name, text, before);
        let world = Desk { bench: self, main: source.clone() };
        let world: &dyn World = &world;
        let content = evaluate(world.track(), &source)?;
        phases.eval = since(start);

        // What the last layout started from, when it is not `known`.
        let mut found: Option<Introspector> = None;
        let document = loop {
            let constraint = comemo::Constraint::new();
            let clock = Instant::now();
            let from = found.as_ref().unwrap_or(known);
            let document = lay_out(world.track(), &content, from.track_with(&constraint))?;
            let next = placed(&document);
            phases.rounds += 1;
            *(if phases.rounds == 1 { &mut phases.first } else { &mut phases.again }) += since(clock);
            let clock = Instant::now();
            let holds = constraint.validate(&next);
            phases.check += since(clock);
            if holds || phases.rounds >= MOST_RUNS {
                break document;
            }
            found = Some(next);
        };
        Ok(Pages { document, source, phases })
    }
}

/// What a layout read of the numbers and places it was given.
pub type Read = comemo::Constraint<<Introspector as Track>::Call>;

/// A source, made from the one before so that its pieces keep the numbers Typst knows them by.
///
/// decker replaces the stretch from the first difference to the last (`src/engine.rs`), which is
/// one paragraph after a key. When numbers are written in the source, one more formula changes
/// lines from end to end, and everything between them would be new to Typst: each line that
/// differs by its numbers only is then replaced alone.
fn edited(name: &str, text: &str, before: Option<&Source>) -> Source {
    let Some(before) = before else {
        return Source::new(FileId::new(None, VirtualPath::new(name)), text.to_string());
    };
    let mut source = before.clone();
    let old: Vec<&str> = before.text().split_inclusive('\n').collect();
    let new: Vec<&str> = text.split_inclusive('\n').collect();
    let alike = |(one, other): &(&&str, &&str)| one == other || without_numbers(one) == without_numbers(other);
    let start = old.iter().zip(&new).take_while(alike).count();
    let most = old.len().min(new.len()) - start;
    let end = old.iter().rev().zip(new.iter().rev()).take(most).take_while(alike).count();
    // From the last line to the first, so that the places of those still to replace hold.
    let mut place = before.text().len();
    for (one, other) in old.iter().rev().zip(new.iter().rev()).take(end) {
        place -= one.len();
        if one != other {
            source.edit(place..place + one.len(), other);
        }
    }
    let length: usize = old[start..old.len() - end].iter().map(|line| line.len()).sum();
    place -= length;
    source.edit(place..place + length, &new[start..new.len() - end].concat());
    for (one, other) in old[..start].iter().rev().zip(new[..start].iter().rev()) {
        place -= one.len();
        if one != other {
            source.edit(place..place + one.len(), other);
        }
    }
    source
}

/// A line without its digits, nor the mark of what has no number yet.
fn without_numbers(line: &str) -> String {
    line.chars().filter(|letter| !letter.is_ascii_digit() && *letter != '•').collect()
}

/// What Typst says of a source it refuses.
fn said(errors: impl IntoIterator<Item = SourceDiagnostic>) -> String {
    errors.into_iter().map(|error| error.message.to_string()).collect::<Vec<_>>().join("; ")
}

/// Evaluates a source to content.
fn evaluate(world: Tracked<dyn World + '_>, main: &Source) -> Result<Content, String> {
    let (traced, mut sink) = (Traced::default(), Sink::new());
    let route = Route::default();
    let module = typst_eval::eval(&ROUTINES, world, traced.track(), sink.track_mut(), route.track(), main);
    module.map(typst::foundations::Module::content).map_err(said)
}

/// Lays content out once, with the numbers and places given.
fn lay_out(
    world: Tracked<dyn World + '_>,
    content: &Content,
    introspector: Tracked<Introspector>,
) -> Result<PagedDocument, String> {
    let library = world.library();
    let base = StyleChain::new(&library.styles);
    let target = TargetElem::target.set(Target::Paged).wrap();
    let (traced, mut sink) = (Traced::default(), Sink::new());
    let mut engine = Engine {
        world,
        introspector,
        traced: traced.track(),
        sink: sink.track_mut(),
        route: Route::default(),
        routines: &ROUTINES,
    };
    typst_layout::layout_document(&mut engine, content, base.chain(&target)).map_err(said)
}

/// What Typst sees of the bench during one run.
struct Desk<'a> {
    /// The bench.
    bench: &'a Bench,
    /// The source being typeset.
    main: Source,
}

impl World for Desk<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.bench.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.bench.book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            return Ok(self.main.clone());
        }
        let text = self.file(id)?;
        let text = std::str::from_utf8(&text).map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text.to_string()))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let path = id.vpath().as_rootless_path();
        self.bench.files.get(&*path.to_string_lossy()).cloned().ok_or_else(|| FileError::NotFound(path.into()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.bench.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<i64>) -> Option<Datetime> {
        None
    }
}
