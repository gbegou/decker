//! One way of settling a document after an edit, tried on a document that is being edited.

use std::ops::Range;
use std::time::Instant;

use decker_doc::{BlockKind, Document};
use decker_typeset::{write, Options, Written};
use typst::foundations::StyleChain;
use typst::introspection::Introspector;
use typst::layout::Page;
use typst::model::HeadingElem;
use typst::syntax::Source;

use crate::chapter::{page_of, Rest};
use crate::edits::chapters;
use crate::numbers::{cited, fixed, unseen_citations, Numbers, Scope};
use crate::parts::Parts;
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
    /// Every chapter apart, the one being written first, then those whose numbers it changed.
    Parts,
}

impl Way {
    /// All of them, with their names on the command line.
    pub const ALL: [(&'static str, Way); 6] = [
        ("whole", Way::Whole),
        ("held", Way::Held),
        ("counted", Way::Counted),
        ("chapter", Way::Chapter),
        ("chapter-text", Way::ChapterText),
        ("parts", Way::Parts),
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
    /// Until the chapter being written is right, when it is typeset before the others.
    pub live: f64,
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
    /// Its parts, when each is typeset apart.
    parts: Option<Parts>,
}

/// The start of a source, up to its first block.
pub fn preamble(written: &Written) -> &str {
    let first = written.blocks.first().map_or(written.source.len(), |(range, _)| range.start);
    &written.source[..first]
}

/// Has every page looked at, as decker does to know which to draw again.
pub fn prints(pages: &[Page]) -> u128 {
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
        let mut parts = None;
        let whole = if way == Way::Parts {
            let made = parts.insert(Parts::default());
            let took = made.settle(&bench, &document, &options)?;
            Pages { document: made.joined(), source: Source::detached(""), phases: took.typst }
        } else {
            bench.whole("main.typ", &whole_source(&document, &options, way, &numbers), None)?
        };
        Ok(Trial { bench, options, way, remember, document, whole, numbers, live: None, parts })
    }

    /// Builds the document whole, which brings every number up to date, and forgets the chapter
    /// that was being written.
    pub fn build_whole(&mut self) -> Result<Took, String> {
        self.live = None;
        self.numbers = Numbers::count(&self.document);
        if self.parts.is_some() {
            return self.settle(self.document.clone());
        }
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
        Ok(Took { write, typst: self.whole.phases, prints: since(clock), total: since(start), live: 0.0 })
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
        if let Some(parts) = &mut self.parts {
            let took = parts.settle(&self.bench, &self.document, &self.options)?;
            comemo::evict(self.remember);
            return Ok(took);
        }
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

    /// The pages of all the document.
    pub fn pages(&self) -> Vec<Page> {
        self.parts.as_ref().map_or_else(|| self.whole.document.pages.clone(), |parts| parts.joined().pages)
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
            None => self.lists_page(first),
        };
        Ok(first..last)
    }

    /// The page after the last chapter, which starts on page `last`: that of the first list after
    /// it (entries, index), whose title is of level 1 too.
    fn lists_page(&self, last: usize) -> usize {
        let table = &self.whole.document.introspector;
        let mut titles = table.all().filter_map(|element| {
            let level = element.to_packed::<HeadingElem>()?.resolve_level(StyleChain::default());
            let page = table.page(element.location()?).get() - 1;
            (level.get() == 1).then_some(page)
        });
        titles.find(|page| *page > last).unwrap_or(self.whole.document.pages.len())
    }

    /// Typesets a chapter alone.
    fn chapter(&mut self, rank: usize, rest: Rest, known: Introspector, before: Option<Pages>) -> Result<Took, String> {
        let start = Instant::now();
        let range = chapters(&self.document).get(rank).cloned().ok_or("no such chapter")?;
        let source = self.chapter_source(&range, &rest);
        let write = since(start);
        let name = "chapter.typ";
        let mut pages = if self.way == Way::Chapter {
            let blank = blank(&rest);
            let mut pages =
                self.bench.part(name, &source, before.as_ref(), &known, |made| rest.with(&made.pages[blank..]))?;
            pages.document.pages.drain(..blank);
            pages
        } else {
            self.bench.whole(name, &source, before.as_ref())?
        };
        // The number a page is known by in the window and in the PDF; what is printed comes from
        // the table.
        let first = self.whole.document.pages[rest.pages.start].number;
        for (page, number) in pages.document.pages.iter_mut().zip(first..) {
            page.number = number;
        }
        let known = if self.way == Way::Chapter { rest.with(&pages.document.pages) } else { known };
        let clock = Instant::now();
        std::hint::black_box(prints(&pages.document.pages));
        let took = Took { write, typst: pages.phases, prints: since(clock), total: since(start), live: 0.0 };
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
            if blank(rest) > 0 {
                source.push_str("#pagebreak()\n");
            }
            source.push_str(&rules(&written, from));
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

/// How many blank pages are laid out before a chapter alone, and thrown away: the margins of a
/// page printed on both sides depend on whether it is odd.
fn blank(rest: &Rest) -> usize {
    rest.pages.start % 2
}

/// The rules in force where a chapter starts: those written between the blocks before it. One
/// that starts there is written as it is; one that started before also sets a counter, which the
/// table of the document has already, and only its style is written.
pub fn rules(written: &Written, from: usize) -> String {
    let mut out = String::new();
    let mut end = 0;
    for (range, _) in written.blocks.iter().take_while(|(range, _)| range.start <= from) {
        // The blocks inside another are inside its range.
        if range.start < end {
            continue;
        }
        let between = if end == 0 { "" } else { &written.source[end..range.start] };
        end = range.end;
        for (rule, look) in [
            ("#show: decker.main-matter", "#set page(numbering: \"1\")\n"),
            ("#show: decker.appendices", "#set heading(numbering: \"A.1\")\n"),
        ] {
            if between.contains(rule) {
                out.push_str(if range.start == from { between } else { look });
            }
        }
    }
    out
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
/// the table of contents and the list of entries as blocks that cannot be typeset).
pub fn unwrapped(source: &str) -> String {
    let out = source.replace("#block(decker.listing(", "#decker.bare(decker.listing(");
    out.replacen("#block(bibliography(", "#decker.bare(bibliography(", 1)
}

/// The template as the trials use it: decker's, with the function [`unwrapped`] writes.
pub fn plain_template() -> String {
    format!("{}\n#let bare(body) = body\n", decker_typeset::template())
}
