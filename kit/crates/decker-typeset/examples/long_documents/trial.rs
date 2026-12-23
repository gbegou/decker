//! One way of settling a document after an edit, tried on a document that is being edited.

use std::ops::Range;
use std::time::Instant;

use decker_doc::{BlockKind, Document};
use decker_typeset::{write, Options, Written};
use typst::introspection::Introspector;
use typst::layout::Page;

use crate::chapter::{page_of, Rest};
use crate::edits::chapters;
use crate::numbers::{cited, fixed, unseen_citations, Numbers, Scope};
use crate::world::{since, Bench, Pages, Phases};

/// How many runs Typst keeps what did not serve, as in `src/engine.rs`.
pub const RUNS_REMEMBERED: usize = 10;

/// The ways tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// The whole document, Typst counting: decker today.
    Whole,
    /// The whole document, with the numbers of the last whole build as fixed text.
    Held,
    /// The whole document, with the numbers worked out beforehand, right at each run.
    Counted,
    /// A chapter alone, laid out against the numbers and places of the whole document.
    Chapter,
    /// A chapter alone, with what it names of the others written as fixed text.
    ChapterText,
}

impl Way {
    /// All of them, with their names on the command line.
    pub const ALL: [(&'static str, Way); 5] = [
        ("whole", Way::Whole),
        ("held", Way::Held),
        ("counted", Way::Counted),
        ("chapter", Way::Chapter),
        ("chapter-text", Way::ChapterText),
    ];

    /// Whether only a chapter is typeset.
    pub fn alone(self) -> bool {
        matches!(self, Way::Chapter | Way::ChapterText)
    }
}

/// The time an edit took to settle, in milliseconds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Took {
    /// Writing the source.
    pub write: f64,
    /// Typst.
    pub typst: Phases,
    /// Finding which pages changed.
    pub prints: f64,
    /// All of it.
    pub total: f64,
}

/// A chapter being written.
struct Live {
    /// Its rank.
    rank: usize,
    /// What is around it.
    rest: Rest,
    /// Its pages.
    pages: Pages,
    /// The table of the document with these pages in it.
    known: Introspector,
}

/// A document being edited, and what the last runs left.
pub struct Trial {
    /// Typst.
    bench: Bench,
    /// What the writer is told.
    options: Options,
    /// How it is settled.
    way: Way,
    /// How many runs Typst keeps what did not serve.
    remember: usize,
    /// The document.
    pub document: Document,
    /// Its pages, last time it was built whole.
    pub whole: Pages,
    /// The numbers of the last whole build.
    numbers: Numbers,
    /// The chapter being written.
    live: Option<Live>,
}

/// The start of a source, up to its first block.
fn preamble(written: &Written) -> &str {
    let first = written.blocks.first().map_or(written.source.len(), |(range, _)| range.start);
    &written.source[..first]
}

/// Has every page looked at, as decker does to know which to draw again.
fn prints(pages: &[Page]) -> u128 {
    pages.iter().map(typst::utils::hash128).fold(0, |all, one| all ^ one)
}

impl Trial {
    /// Opens a document: builds it whole.
    pub fn open(
        bench: Bench,
        options: Options,
        way: Way,
        remember: usize,
        document: Document,
    ) -> Result<Trial, String> {
        let numbers = Numbers::count(&document);
        let source = whole_source(&document, &options, way, &numbers);
        let whole = bench.whole("main.typ", &source, None)?;
        Ok(Trial { bench, options, way, remember, document, whole, numbers, live: None })
    }

    /// Builds the document whole, which brings every number up to date, and forgets the chapter
    /// that was being written.
    pub fn build_whole(&mut self) -> Result<Took, String> {
        self.live = None;
        self.numbers = Numbers::count(&self.document);
        self.all()
    }

    /// Typesets the whole document with the numbers there are.
    fn all(&mut self) -> Result<Took, String> {
        let start = Instant::now();
        let source = whole_source(&self.document, &self.options, self.way, &self.numbers);
        let write = since(start);
        self.whole = self.bench.whole("main.typ", &source, Some(&self.whole))?;
        comemo::evict(self.remember);
        let clock = Instant::now();
        std::hint::black_box(prints(&self.whole.document.pages));
        Ok(Took { write, typst: self.whole.phases, prints: since(clock), total: since(start) })
    }

    /// Typesets a chapter alone for the first time since the last whole build.
    pub fn enter(&mut self, rank: usize) -> Result<Took, String> {
        let start = Instant::now();
        let pages = self.chapter_pages(rank)?;
        let rest = Rest::around(&self.whole.document, pages.clone());
        let known = rest.with(&self.whole.document.pages[pages]);
        let mut took = self.chapter(rank, rest, known, None)?;
        took.total = since(start);
        Ok(took)
    }

    /// Changes the document and settles what the way settles.
    pub fn settle(&mut self, document: Document) -> Result<Took, String> {
        self.document = document;
        if let Some(live) = self.live.take() {
            return self.chapter(live.rank, live.rest, live.known, Some(live.pages));
        }
        if self.way == Way::Counted {
            let start = Instant::now();
            self.numbers = Numbers::count(&self.document);
            let counting = since(start);
            let mut took = self.all()?;
            took.write += counting;
            took.total += counting;
            return Ok(took);
        }
        self.all()
    }

    /// The pages of the chapter typeset alone, and the first of them in the document.
    pub fn alone(&self) -> Option<(&[Page], usize)> {
        self.live.as_ref().map(|live| (live.pages.document.pages.as_slice(), live.rest.pages.start))
    }

    /// The pages of a chapter in the last whole build, from 0.
    fn chapter_pages(&self, rank: usize) -> Result<Range<usize>, String> {
        let blocks = self.document.blocks();
        let found = chapters(&self.document);
        let page = |range: &Range<usize>| page_of(&self.whole.document, blocks[range.start].attrs.label.as_deref()?);
        let first = found.get(rank).and_then(page).ok_or("a chapter without a page")?;
        let last = match found.get(rank + 1) {
            Some(next) => page(next).ok_or("a chapter without a page")?,
            None => self.list_page(),
        };
        Ok(first..last)
    }

    /// The page the list of works starts on: that of the last title.
    fn list_page(&self) -> usize {
        let table = &self.whole.document.introspector;
        let title = table.all().filter(|element| element.is::<typst::model::HeadingElem>()).last();
        title.and_then(|title| title.location()).map_or(0, |place| table.page(place).get() - 1)
    }

    /// Typesets a chapter alone.
    fn chapter(&mut self, rank: usize, rest: Rest, known: Introspector, before: Option<Pages>) -> Result<Took, String> {
        let start = Instant::now();
        let range = chapters(&self.document).get(rank).cloned().ok_or("no such chapter")?;
        let source = self.chapter_source(&range, &rest);
        let write = since(start);
        let name = "chapter.typ";
        let pages = if self.way == Way::Chapter {
            self.bench.part(name, &source, before.as_ref(), &known, |made| rest.with(&made.pages))?
        } else {
            self.bench.whole(name, &source, before.as_ref())?
        };
        let known = if self.way == Way::Chapter { rest.with(&pages.document.pages) } else { known };
        let clock = Instant::now();
        std::hint::black_box(prints(&pages.document.pages));
        let took = Took { write, typst: pages.phases, prints: since(clock), total: since(start) };
        self.live = Some(Live { rank, rest, pages, known });
        Ok(took)
    }

    /// The source of a chapter alone.
    fn chapter_source(&self, range: &Range<usize>, rest: &Rest) -> String {
        let written = write(&self.document, &self.options);
        // The title of the document is not printed again.
        let mut source = preamble(&written).replacen("own-template: false", "own-template: true", 1);
        if self.way == Way::Chapter {
            let blocks = &self.document.blocks()[range.clone()];
            let place = |wanted| written.blocks.iter().find(|(_, id)| *id == wanted).map(|(place, _)| place.clone());
            let from = blocks.first().and_then(|block| place(block.id)).map_or(0, |place| place.start);
            let until = blocks.last().and_then(|block| place(block.id)).map_or(from, |place| place.end);
            source.push_str(&written.source[from..until]);
            return source;
        }
        source.push_str(&self.counters(range.start, rest.pages.start));
        // What is new outside the chapter cannot be there: only the chapter is edited.
        source.push_str(&fixed(&self.document, &written, range, &self.numbers, Scope::Outside));
        source
    }

    /// The Typst that sets the counters to what they are before a block.
    fn counters(&self, end: usize, pages: usize) -> String {
        let before = &self.document.blocks()[..end];
        let count = |wanted: fn(&BlockKind) -> bool| before.iter().filter(|block| wanted(&block.kind)).count();
        let chapters = count(|kind| matches!(kind, BlockKind::Heading(heading) if heading.level == 1));
        let equations = count(|kind| matches!(kind, BlockKind::Equation(equation) if equation.numbered));
        let figures = count(|kind| matches!(kind, BlockKind::Figure(_)));
        let tables = count(|kind| matches!(kind, BlockKind::Table(_)));
        let notes = cited(before).1;
        format!(
            "#counter(page).update({})\n#counter(heading).update({chapters})\n#counter(footnote).update({notes})\n\
             #counter(math.equation).update({equations})\n#counter(figure.where(kind: image)).update({figures})\n\
             #counter(figure.where(kind: table)).update({tables})\n",
            pages + 1
        )
    }
}

/// The source of the whole document for a way of settling it.
fn whole_source(document: &Document, options: &Options, way: Way, numbers: &Numbers) -> String {
    let written = write(document, options);
    if !matches!(way, Way::Held | Way::Counted) {
        return unwrapped(&written.source);
    }
    let mut source = preamble(&written).replacen("#import \"decker.typ\"", "#import \"fixed.typ\" as decker", 1);
    let everything = 0..document.blocks().len();
    source.push_str(&fixed(document, &written, &everything, numbers, Scope::Everything));
    let list = "#block(bibliography(";
    unwrapped(&source.replacen(list, &format!("{}{list}", unseen_citations(numbers)), 1))
}

/// A source whose lists stand by themselves, not in a box. Their title is a title of level 1:
/// in a document with chapters it starts a page, which Typst refuses in a box (decker then shows
/// the table of contents and the list of works as blocks that cannot be typeset).
fn unwrapped(source: &str) -> String {
    let out = source.replacen("#block(decker.listing(\"contents\"", "#decker.bare(decker.listing(\"contents\"", 1);
    out.replacen("#block(bibliography(", "#decker.bare(bibliography(", 1)
}

/// The template as the trials use it: decker's, with the function [`unwrapped`] writes.
pub fn plain_template() -> String {
    format!("{}\n#let bare(body) = body\n", decker_typeset::template())
}
