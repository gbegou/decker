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
use std::time::Instant;

use decker_corpus::long::Long;
use decker_doc::edit::Command;
use decker_doc::{BlockId, BlockKind, Equation, Heading, Position};
use decker_session::{Event, Input, Request};
use decker_text::{Inline, InlineKind, Text};

use super::{blocks, cited, median, memory, since, Opened, Watched, PATIENCE, TIMES};

/// What one edit took, in milliseconds: the echo, the chapter, all.
type Steps = [f64; 3];

/// Measures one document, given with its name. `on_demand`: its numbers wait to be updated, and the
/// update that follows the edits of a place is measured too.
pub(super) fn measure(name: &str, long: &Long, on_demand: bool) -> Result<(), Box<dyn Error>> {
    let Opened { watched, pages, first, all } = super::open(long)?;
    println!("{name}: {pages} pages, first pages after {first:.0} ms, all after {all:.0} ms");
    if on_demand {
        watched.session.send(Request::Run { command: Command::SetNumbersOnDemand(true), before: None });
    }
    println!("{:<10}{:<8}{:>8}{:>9}{:>8}{:>9}{:>8}", "edit", "where", "echo", "chapter", "all", "longest", "update");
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
            println!("{:>8.0}", if on_demand { self::steps(&watched, Request::UpdateNumbers)?[2] } else { 0.0 });
        }
    }
    println!("memory: {} MB", memory());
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
