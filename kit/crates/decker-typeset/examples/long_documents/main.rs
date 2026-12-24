//! What settling a long document costs, today and by the ways it could be made cheaper.
//!
//! ```text
//! cargo run --release -p decker-typeset --example long_documents -- turns 300 40
//! cargo run --release -p decker-typeset --example long_documents -- check 300 40
//! cargo run --release -p decker-typeset --example long_documents -- run 300 40 chapter
//! ```
//!
//! - `turns`: every way in a program of its own, by turns, three times; the medians.
//! - `check`: the pages each way gives, compared with those of the whole build.
//! - `run`: one way, once, line by line (what `turns` reads).
//!
//! The first number is the length asked of the thesis of `decker-corpus`, in pages (300 gives
//! some 225), the second the length asked of its chapters; 0 for the sections of a paper. With
//! `by-chapter` after them, formulas, figures and tables are numbered within each chapter;
//! `with=two-sided` and the like (see `edits.rs`) add what a thesis may have besides;
//! `remember=2` has Typst forget sooner, `beside=6` has six runs in another document between two
//! edits, `place=middle` tries one place; names of ways (`whole`, `held`, `counted`, `chapter`,
//! `chapter-text`, `parts`: see [`Way`]) try only these.
//! What was found: `docs/dev/audits/2026-12-long-documents.md`.

mod chapter;
mod check;
mod compare;
mod edits;
mod numbers;
mod parts;
mod run;
mod trial;
mod world;

use edits::Extra;
use trial::{Way, RUNS_REMEMBERED};

/// What is asked for on the command line.
#[derive(Debug, Clone)]
pub struct Asked {
    /// The length of the thesis, in pages of the generator.
    pub pages: usize,
    /// The length of a chapter, in the same; 0 for none.
    pub chapter: usize,
    /// Whether formulas, figures and tables are numbered within each chapter.
    pub by_chapter: bool,
    /// What the document has besides: names of [`edits::Extra`].
    pub extras: Vec<Extra>,
    /// How many runs Typst keeps what did not serve.
    pub remember: usize,
    /// How many times another document, short, is typeset between two edits: decker is one
    /// program, and its windows share what Typst remembers.
    pub beside: usize,
    /// The place to edit, by its name; every place when it is empty.
    pub place: String,
    /// The ways to try, with their names.
    pub ways: Vec<(&'static str, Way)>,
    /// The words that say it all, to call the program again.
    pub words: Vec<String>,
}

/// How the program is called.
const USAGE: &str =
    "turns|check|run pages chapter [by-chapter] [with=extra] [remember=10] [beside=0] [place=start] [ways]";

/// Reads what is asked for, after the name of the command.
fn asked(words: &[String]) -> Result<Asked, Box<dyn std::error::Error>> {
    let [pages, chapter, rest @ ..] = words else { return Err(USAGE.into()) };
    let (pages, chapter) = (pages.parse()?, chapter.parse()?);
    let mut asked = Asked {
        pages,
        chapter,
        by_chapter: false,
        extras: Vec::new(),
        remember: RUNS_REMEMBERED,
        beside: 0,
        place: String::new(),
        ways: Vec::new(),
        words: Vec::new(),
    };
    asked.words = vec![words[0].clone(), words[1].clone()];
    for word in rest {
        if let Some(way) = Way::ALL.iter().find(|(name, _)| name == word) {
            asked.ways.push(*way);
            continue;
        }
        if let Some(runs) = word.strip_prefix("beside=") {
            asked.beside = runs.parse()?;
            asked.words.push(word.clone());
            continue;
        }
        if let Some(place) = word.strip_prefix("place=") {
            asked.place = place.to_string();
            continue;
        }
        asked.words.push(word.clone());
        if word == "by-chapter" {
            asked.by_chapter = true;
        } else if let Some(runs) = word.strip_prefix("remember=") {
            asked.remember = runs.parse()?;
        } else {
            let extra = word.strip_prefix("with=").and_then(Extra::named).ok_or(USAGE)?;
            asked.extras.push(extra);
        }
    }
    if asked.ways.is_empty() {
        // Without chapters, none can be typeset alone.
        asked.ways =
            Way::ALL.into_iter().filter(|(_, way)| chapter > 0 || !(way.alone() || *way == Way::Parts)).collect();
    }
    Ok(asked)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest) = words.split_first().ok_or(USAGE)?;
    let asked = asked(rest)?;
    match command.as_str() {
        "turns" => run::turns(&asked),
        "check" => Ok(check::check(&asked)?),
        "run" => Ok(asked.ways.iter().try_for_each(|(_, way)| run::run(*way, &asked))?),
        _ => Err(USAGE.into()),
    }
}
