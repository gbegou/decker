//! What an edit takes at the start, in the middle and at the end of a long document, step by step:
//!
//! - **echo**: what was typed is on its page;
//! - **chapter**: the pages of its chapter are right, page breaks included, while the numbers in
//!   the other chapters may be those of before (when nothing else changes, this step is the next);
//! - **all**: everything is right.
//!
//! Nobody asks for the pages here: they come as they come to a window, so the last two include
//! the moment the session waits after a key before it typesets (`PAUSE` of `typesetting.rs`).
//! Each edit is one more: ten headings are added, not one ten times.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use decker_corpus::long::Long;
use decker_doc::edit::Command;
use decker_doc::{BlockId, BlockKind, Equation, Heading, Position};
use decker_session::{Event, Input, Request, Session};
use decker_text::{Inline, InlineKind, Text};
use decker_typeset::Engine;

use super::{blocks, cited, median, memory, since, Opened, Watched, PATIENCE, TIMES};

/// What one edit took, in milliseconds: the echo, the chapter, all.
type Steps = [f64; 3];

/// How the document is written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// Whole, all its numbers right after each key.
    Follow,
    /// Whole, its numbers waiting to be updated: the update that follows the edits of a place is
    /// measured too.
    OnDemand,
    /// The chapter of the middle in a window of its own.
    Alone,
}

/// The chapter that is opened alone.
const CHAPTER: &str = "chapters/chapter-5.md";

/// Opens a chapter as a person does who wrote in the whole before: the pages where the chapters
/// start are known. The whole is opened by another program, which leaves nothing in the memory of
/// this one.
fn chapter(long: &Long) -> Result<Opened, Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    long.write_to(folder.path())?;
    let kept = std::process::Command::new(std::env::current_exe()?).arg("whole").arg(folder.path()).status()?;
    if !kept.success() || !folder.path().join("chapters/.places").exists() {
        return Err("the whole did not say where its chapters start".into());
    }
    super::open_in(folder, CHAPTER)
}

/// Opens the whole document of a folder until its pages are there, for [`chapter`].
pub(super) fn keep(folder: &Path) -> Result<(), Box<dyn Error>> {
    let (session, _) = Session::open(folder, "speed", Arc::new(Engine::new()), |_| {})?;
    session.settle().ok_or("closed")?;
    session.close();
    Ok(())
}

/// Measures one document, given with its name.
pub(super) fn measure(name: &str, long: &Long, way: Way) -> Result<(), Box<dyn Error>> {
    let Opened { watched, pages, first, all } = if way == Way::Alone { chapter(long) } else { super::open(long) }?;
    let on_demand = way == Way::OnDemand;
    println!("{name}: {pages} pages, first pages after {first:.0} ms, all after {all:.0} ms, {} MB", memory());
    if on_demand {
        watched.session.send(Request::Run { command: Command::SetNumbersOnDemand(true), before: None });
    }
    println!(
        "{:<10}{:<8}{:>8}{:>9}{:>8}{:>9}{:>8}{:>6}",
        "edit", "where", "echo", "chapter", "all", "longest", "update", "MB"
    );
    let paragraphs = blocks(&watched.session, |kind| matches!(kind, BlockKind::Paragraph(_)));
    let last = paragraphs.len() - 1;
    let places = [("start", paragraphs[last / 20]), ("middle", paragraphs[last / 2]), ("end", paragraphs[last])];
    for (edit, make) in [("letter", letter as Make), ("heading", heading), ("formula", formula), ("citation", citation)]
    {
        for (place, block) in places {
            watched.go(block, 4);
            let steps = |rank| steps(&watched, make(block, rank));
            let took: Vec<Steps> = (0..TIMES).map(steps).collect::<Result<_, _>>()?;
            let of = |step: usize| median(took.iter().map(|steps| steps[step]));
            let longest = took.iter().map(|steps| steps[2]).fold(0.0, f64::max);
            print!("{edit:<10}{place:<8}{:>8.0}{:>9.0}{:>8.0}{longest:>9.0}", of(0), of(1), of(2));
            // In a document whose numbers follow, there is nothing to update.
            let update = if on_demand { self::steps(&watched, Request::UpdateNumbers)?[2] } else { 0.0 };
            println!("{update:>8.0}{:>6}", memory());
        }
    }
    // After a letter: the file is written, then the pages say that nothing is unsaved.
    let saves = (0..TIMES).map(|rank| save(&watched, letter(places[1].1, rank))).collect::<Result<Vec<_>, _>>()?;
    let of = |step: usize| median(saves.iter().map(|save| save[step]));
    println!("saved after {:.0} ms, the pages say so after {:.0} ms", of(0), of(1));
    watched.session.close();
    Ok(())
}

/// Writes for a while in the middle of a document, as a person does: mostly words, now and then
/// something numbered. The edits of [`measure`] are twelve kinds in a row, and what they leave in
/// the memory of Typst nobody would see.
pub(super) fn writing(name: &str, long: &Long, way: Way) -> Result<(), Box<dyn Error>> {
    let Opened { watched, pages, all, .. } = if way == Way::Alone { chapter(long) } else { super::open(long) }?;
    if way == Way::OnDemand {
        watched.session.send(Request::Run { command: Command::SetNumbersOnDemand(true), before: None });
    }
    println!("{name}: {pages} pages, all after {all:.0} ms, {} MB", memory());
    let paragraphs = blocks(&watched.session, |kind| matches!(kind, BlockKind::Paragraph(_)));
    let block = paragraphs[(paragraphs.len() - 1) / 2];
    let mut most = 0;
    for round in 0..3 {
        for (edit, make, times) in [
            ("letters", letter as Make, 14),
            ("formula", formula, 1),
            ("letters", letter, 14),
            ("citation", citation, 1),
        ] {
            watched.go(block, 4);
            let took: Vec<Steps> =
                (0..times).map(|rank| steps(&watched, make(block, round * times + rank))).collect::<Result<_, _>>()?;
            most = most.max(memory());
            let of = |step: usize| median(took.iter().map(|steps| steps[step]));
            println!("{edit:<10}{:>8.0}{:>9.0}{:>8.0}{:>6}", of(0), of(1), of(2), memory());
        }
    }
    println!("the most: {most} MB");
    watched.session.close();
    Ok(())
}

/// Makes an edit of a kind next to a block; the number is how many were made there.
type Make = fn(BlockId, usize) -> Request;

/// A letter in the paragraph.
fn letter(_: BlockId, rank: usize) -> Request {
    Request::Input(Input::Type(char::from(b'a' + rank as u8 % 26).to_string()))
}

/// A section after it: all those that follow in the chapter have another number.
fn heading(block: BlockId, rank: usize) -> Request {
    added(
        block,
        BlockKind::Heading(Heading { level: 2, text: Text::plain(&format!("New {rank}")), ..Heading::default() }),
    )
}

/// A numbered formula after it: so have all the formulas of the document that follow.
fn formula(block: BlockId, rank: usize) -> Request {
    added(block, BlockKind::Equation(Equation { source: format!("n_{rank} = 1"), ..Equation::default() }))
}

/// A block put after another.
fn added(block: BlockId, kind: BlockKind) -> Request {
    let command = Command::InsertBlock { after: Some(block), kind: Box::new(kind), continues: false };
    Request::Run { command, before: None }
}

/// A citation in the paragraph.
fn citation(block: BlockId, rank: usize) -> Request {
    let citation =
        Text::from_inlines(vec![Inline::new(InlineKind::Citation(cited(&format!("work{}", rank * 31 + 7))))]);
    let command = Command::Insert { at: Position::body(block, 4), text: citation };
    Request::Run { command, before: None }
}

/// Makes an edit, waits until all is right, and saves: when the file is written, and when the pages
/// that follow come.
fn save(watched: &Watched, edit: Request) -> Result<[f64; 2], Box<dyn Error>> {
    steps(watched, edit)?;
    let start = Instant::now();
    watched.session.send(Request::Save);
    let mut saved = None;
    loop {
        let (at, event) = watched.events.recv_timeout(PATIENCE)?;
        let took = at.duration_since(start).as_secs_f64() * 1e3;
        match (event, saved) {
            (Event::Saved, _) => saved = Some(took),
            (Event::Delta(_), Some(saved)) => return Ok([saved, took]),
            (Event::Refused(why), _) => return Err(why.into()),
            _ => {}
        }
    }
}

/// Sends an edit, and notes when each step comes.
fn steps(watched: &Watched, edit: Request) -> Result<Steps, Box<dyn Error>> {
    while watched.events.try_recv().is_ok() {}
    let start = Instant::now();
    watched.session.send(edit);
    let mut echoes = Vec::new();
    let all = loop {
        let (at, event) = watched.events.recv_timeout(PATIENCE)?;
        let took = at.duration_since(start).as_secs_f64() * 1e3;
        match event {
            Event::Echo(_) => echoes.push(took),
            Event::Delta(_) => break took,
            Event::Refused(why) => return Err(why.into()),
            _ => {}
        }
        if since(start) > PATIENCE.as_secs_f64() * 1e3 {
            return Err("the pages never came".into());
        }
    };
    Ok([echoes.first().copied().unwrap_or(all), echoes.get(1).copied().unwrap_or(all), all])
}
