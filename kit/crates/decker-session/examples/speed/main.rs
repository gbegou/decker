//! How long it takes from a key to its page, on long documents.
//!
//! ```text
//! cargo run --release -p decker-session --example speed                       every document
//! cargo run --release -p decker-session --example speed -- thesis 300         one of them
//! cargo run --release -p decker-session --example speed -- thesis 300 symbols   its formulas use notations
//! cargo run --release -p decker-session --example speed -- thesis 300 links     and link to the list of symbols
//! cargo run --release -p decker-session --example speed -- places chapters 270   where the edit is
//! cargo run --release -p decker-session --example speed -- places chapters 270 on-demand   its numbers wait
//! cargo run --release -p decker-session --example speed -- places book-files 300 alone   one chapter, open alone
//! cargo run --release -p decker-session --example speed -- writing book 300   words, then a formula, more words…: the memory
//! cargo run --release -p decker-session --example speed -- talk 200           a talk of 200 slides
//! cargo run --release -p decker-session --example speed -- write thesis 300 folder
//! ```
//!
//! With `DECKER=target/release/decker`, the Typst code of the documents that have some (`thesis-own`,
//! `chapters-own`, `chapters-ask`) runs first in a process of its own, as in the apps.
//!
//! What is measured is what a window sees of a session: a key is sent, and the time is taken
//! when the first pages come back (**visible**) and when everything is right, numbers and page
//! breaks included (**settled**). Each action is done several times and the median is printed.
//! **cpu** is the time the processor worked until then, on all its cores together: other programs
//! change it much less than the time on the clock, so two versions are compared by it.
//! `write` only writes a document in a folder, for the measure in the browser
//! (`apps/write/e2e/speed.mjs`). How to read the table: `docs/dev/speed.md`.

use std::error::Error;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use decker_corpus::long::{Filling, Long};
use decker_doc::{BlockId, BlockKind, Position};
use decker_host::typesetter::Typesetters;
use decker_session::{Event, Input, Request, Selection, Session};
use decker_text::{Citation, CitationForm, CitationItem, Inline, InlineKind, Text};
use decker_typeset::Engine;

mod places;
mod slides;
mod symbols;

/// How many times each action is done.
const TIMES: usize = 7;

/// The most an answer is waited for.
const PATIENCE: Duration = Duration::from_secs(300);

/// What typesets. With a program of decker in the variable `DECKER`, the Typst code of a document runs first in
/// a process of its own, as in the apps.
fn engine() -> Arc<Engine> {
    let engine = Engine::new();
    Arc::new(match std::env::var_os("DECKER") {
        Some(program) => engine.rehearsed_by(Box::new(Typesetters::new(Path::new(&program)))),
        None => engine,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = given.iter().map(String::as_str).collect();
    let long = |name: &str, pages: &str| -> Result<Long, Box<dyn Error>> {
        let filling = Filling::named(name)
            .ok_or("plain, formulas, figures, citations, notations, thesis, chapters, thesis-own, chapters-own, chapters-ask, book, book-files or talk")?;
        Ok(Long { filling, pages: pages.parse()? })
    };
    if let ["write", "talk", slides, folder] = words[..] {
        std::fs::create_dir_all(folder)?;
        return Ok(decker_corpus::talk::write_to(slides.parse()?, Path::new(folder))?);
    }
    if let ["write", name, pages, folder] = words[..] {
        std::fs::create_dir_all(folder)?;
        return Ok(long(name, pages)?.write_to(Path::new(folder))?);
    }
    if let [what @ ("places" | "writing"), name, pages, ref way @ ..] = words[..] {
        let way = match way {
            [] => places::Way::Follow,
            ["on-demand"] => places::Way::OnDemand,
            ["alone"] => places::Way::Alone,
            _ => return Err("on-demand, alone or nothing".into()),
        };
        let run = if what == "places" { places::measure } else { places::writing };
        return run(name, &long(name, pages)?, way);
    }
    if let ["whole", folder] = words[..] {
        return places::keep(Path::new(folder));
    }
    println!(
        "{:<11}{:>6}{:>8}{:>8}  {:<11}{:>9}{:>9}{:>9}{:>9}{:>7}",
        "document", "pages", "first", "all", "action", "visible", "settled", "cpu", "worst", "MB"
    );
    if let ["talk", slides] = words[..] {
        return slides::measure(slides.parse()?);
    }
    if let [name, pages, links @ ("symbols" | "links")] = words[..] {
        let folder = tempfile::tempdir()?;
        symbols::write_to(&long(name, pages)?, folder.path(), links == "links")?;
        return measure(name, long(name, pages)?, folder);
    }
    if let [name, pages] = words[..] {
        return measure_as_is(name, long(name, pages)?);
    }
    for pages in ["10", "100", "300"] {
        for (name, _) in Filling::ALL {
            measure_as_is(name, long(name, pages)?)?;
        }
    }
    slides::measure(200)
}

/// A session, and what it says.
struct Watched {
    /// The session.
    session: Session,
    /// Its events, each with the moment it came.
    events: Receiver<(Instant, Event)>,
    /// Where the document is, until it is closed.
    _folder: tempfile::TempDir,
}

/// What an action took, in milliseconds.
struct Took {
    /// Until the first page that shows it.
    visible: f64,
    /// Until everything is right.
    settled: f64,
    /// What the processor worked until then.
    cpu: f64,
}

/// How long the processor has worked for this program, in milliseconds, where the system says it (Linux);
/// 0 elsewhere.
fn cpu() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // The fields after the name, which is in brackets: the 12th is the time in the program, the 13th in the
    // system for it, in hundredths of a second.
    let fields = stat.rsplit(')').next().unwrap_or_default().split_whitespace();
    fields.skip(11).take(2).filter_map(|field| field.parse::<f64>().ok()).sum::<f64>() * 10.0
}

/// Milliseconds since a moment.
fn since(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

impl Watched {
    /// Sends something and waits for the first pages, then until all is settled.
    fn time(&self, input: Input) -> Result<Took, Box<dyn Error>> {
        while self.events.try_recv().is_ok() {}
        let (start, worked) = (Instant::now(), cpu());
        self.session.send(Request::Input(input));
        let visible = loop {
            let (at, event) = self.events.recv_timeout(PATIENCE)?;
            let shows = match &event {
                Event::Delta(delta) => !delta.pages.is_empty(),
                Event::Echo(echo) => !echo.pages.is_empty() || !echo.patches.is_empty(),
                _ => false,
            };
            if shows {
                break at.duration_since(start).as_secs_f64() * 1e3;
            }
        };
        self.session.settle().ok_or("the session is closed")?;
        Ok(Took { visible, settled: since(start), cpu: cpu() - worked })
    }

    /// Puts the caret somewhere.
    fn go(&self, block: BlockId, offset: usize) {
        self.session.send(Request::Input(Input::Select(Selection::caret(Position::body(block, offset)))));
        self.session.settle();
        // The window scrolls there.
        let at = Position::body(block, offset);
        let page = self.session.ask(move |open| Some(open.view().geometry()?.caret(&at)?.page)).flatten().unwrap_or(0);
        self.session.send(Request::Look { first: page.saturating_sub(1), last: page + 1, scale: None });
    }
}

/// The blocks of a kind, in order.
fn blocks(session: &Session, wanted: fn(&BlockKind) -> bool) -> Vec<BlockId> {
    let found = session.ask(move |open| {
        open.document().blocks().iter().filter(|block| wanted(&block.kind)).map(|block| block.id).collect()
    });
    found.unwrap_or_default()
}

/// A document just opened.
struct Opened {
    /// It, open.
    watched: Watched,
    /// How many pages it has.
    pages: usize,
    /// The time until the first of them, in milliseconds.
    first: f64,
    /// The time until all of them.
    all: f64,
}

/// Opens a document as a window does.
fn open(long: &Long) -> Result<Opened, Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    long.write_to(folder.path())?;
    open_in(folder, "")
}

/// Opens a document of a folder, or the chapter of a file in it.
fn open_in(folder: tempfile::TempDir, file: &str) -> Result<Opened, Box<dyn Error>> {
    // The fonts are read before: an app does it once, while its window opens.
    let engine = engine();
    let (says, events) = channel();
    let start = Instant::now();
    let (session, _) = Session::open(&folder.path().join(file), "speed", engine, move |event| {
        let _ = says.send((Instant::now(), event));
    })?;
    // A window shows two pages or so.
    session.send(Request::Look { first: 0, last: 2, scale: None });
    let watched = Watched { session, events, _folder: folder };
    let (at, _) = watched.events.recv_timeout(PATIENCE)?;
    let first = at.duration_since(start).as_secs_f64() * 1e3;
    let pages = watched.session.settle().ok_or("closed")?.page_count;
    Ok(Opened { watched, pages, first, all: since(start) })
}

/// Measures one document.
fn measure_as_is(name: &str, long: Long) -> Result<(), Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    long.write_to(folder.path())?;
    measure(name, long, folder)
}

/// Measures the document written in a folder.
fn measure(name: &str, long: Long, folder: tempfile::TempDir) -> Result<(), Box<dyn Error>> {
    let Opened { watched, pages, first, all } = open_in(folder, "")?;
    print(&format!("{name:<11}{pages:>6}{first:>8.0}{all:>8.0}"), &actions(&watched, long.filling)?);
    watched.session.close();
    Ok(())
}

/// Prints what was timed, after the head of the document.
fn print(head: &str, timed: &[Timed]) {
    let mut head = head.to_string();
    for (action, took) in timed {
        println!(
            "{head}  {action:<11}{:>9.1}{:>9.1}{:>9.1}{:>9.1}{:>7}",
            median(took.iter().map(|one| one.visible)),
            median(took.iter().map(|one| one.settled)),
            median(took.iter().map(|one| one.cpu)),
            took.iter().map(|one| one.visible).fold(0.0, f64::max),
            memory()
        );
        head = " ".repeat(33);
    }
}

/// What is timed under a name: the same action several times.
type Timed = (&'static str, Vec<Took>);

/// Does everything that is measured.
fn actions(watched: &Watched, filling: Filling) -> Result<Vec<Timed>, Box<dyn Error>> {
    let paragraphs = blocks(&watched.session, |kind| matches!(kind, BlockKind::Paragraph(_)));
    let headings = blocks(&watched.session, |kind| matches!(kind, BlockKind::Heading(_)));
    let middle = paragraphs[paragraphs.len() / 2];
    let mut done: Vec<Timed> = Vec::new();
    // Keys one after the other: the time of each, as a person who types slowly has it.
    let typed = |block, offset| -> Result<Vec<Took>, Box<dyn Error>> {
        watched.go(block, offset);
        "depths of".chars().take(TIMES).map(|letter| watched.time(Input::Type(letter.to_string()))).collect()
    };
    done.push(("start", typed(paragraphs[1], 4)?));
    done.push(("middle", typed(middle, 4)?));
    done.push(("end", typed(paragraphs[paragraphs.len() - 1], 4)?));
    done.push(("heading", typed(headings[headings.len() / 2], 4)?));
    watched.go(middle, 4);
    let formula = |rank: usize| Text::from_inlines(vec![Inline::math(&format!("x_{rank}"))]);
    done.push(("formula", (0..TIMES).map(|rank| watched.time(Input::Put(formula(rank)))).collect::<Result<_, _>>()?));
    if matches!(filling, Filling::Citations | Filling::Thesis | Filling::ThesisOwn | Filling::Chapters | Filling::Book)
    {
        let cite = |rank: usize| {
            let citation = cited(&format!("work{}", rank * 31 + 7));
            Text::from_inlines(vec![Inline::new(InlineKind::Citation(citation))])
        };
        done.push(("citation", (0..TIMES).map(|rank| watched.time(Input::Put(cite(rank)))).collect::<Result<_, _>>()?));
    }
    let enter = Input::Key { key: decker_session::Key::Enter, extend: false, word: false };
    done.push(("paragraph", (0..TIMES).map(|_| watched.time(enter.clone())).collect::<Result<_, _>>()?));
    Ok(done)
}

/// The value in the middle of some.
fn median(values: impl Iterator<Item = f64>) -> f64 {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
}

/// The memory the program takes, in megabytes, where the system says it (Linux); 0 elsewhere.
fn memory() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    line.and_then(|line| line.split_whitespace().next()?.parse::<u64>().ok()).map_or(0, |kilobytes| kilobytes / 1024)
}

/// A citation of one entry.
fn cited(key: &str) -> Citation {
    let item = CitationItem { key: key.to_string(), ..CitationItem::default() };
    Citation { items: vec![item], form: CitationForm::Parenthetical }
}
