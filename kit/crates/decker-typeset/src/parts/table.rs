//! What a part shares with the others, by the inside of Typst.
//!
//! **This is the file to read again when Typst is upgraded**, with `compile.rs`. It is written
//! for Typst 0.14 and rests on these facts, none of which Typst promises:
//!
//! 1. All that a page takes from elsewhere (a number, a page, the entries cited) is asked of one
//!    table, the *introspector*, which is made by looking through the pages
//!    (`introspect_pages` in `typst-layout/src/pages/mod.rs`; [`of`] follows it line by line).
//! 2. The table is given to the layout from outside, *tracked*: what was asked of it is noted
//!    and can be asked again of another table ([`Reads`]). `typst::compile` ends its loop so.
//! 3. An element is known by its *location*, a number worked out from what it is and from how
//!    many equal ones came before it **in the same run**. Two parts give the same numbers to
//!    equal elements, so those of the others are put in the table under other names ([`named`]).
//!    What a part asks about its own elements is asked under the names it gave.
//! 4. Counters and states are worked out from the elements in the order of the table: the
//!    chapters before one need not be laid out with it for its number to be right.
//! 5. A chapter printed on both sides starts on an odd page, so the margins of its pages, which
//!    change sides with the number of the page, are right when it is laid out from page 1.
//! 6. A page carries its number (`Page::number`), which Typst counts from the first page of the
//!    run: [`joined`] counts again.
//! 7. A span says which file it is of: those of two parts are never the same.
//!
//! `tests/parts.rs` fails when one of them is no longer true: it compares the pages with those
//! of the whole build, drawing by drawing.

use std::fmt;
use std::num::NonZeroUsize;
use std::sync::{Arc, OnceLock};

use comemo::Track;
use typst::engine::Sink;
use typst::foundations::Content;
use typst::introspection::{Introspector, IntrospectorBuilder, Location};
use typst::layout::{Frame, Page, PagedDocument, Position, Transform};
use typst::syntax::Source;
use typst::World;

use crate::compile;
use crate::engine::{CompileError, Desk, Diagnostic};
use crate::geometry::span_starts;

/// An element and its place, its page counted from the first of its part.
type Placed = (Content, Position);

/// A part laid out.
#[derive(Debug)]
pub(super) struct Laid {
    /// Its source.
    pub(super) source: Source,
    /// Its pages.
    pages: Vec<Page>,
    /// Its elements, under names no other part uses.
    named: Vec<Placed>,
    /// What it was made from besides its source.
    pub(super) reads: Reads,
    /// What Typst warned about.
    pub(super) warnings: Vec<Diagnostic>,
    /// What is wrong if the numbers are right: a reference to a label that is nowhere.
    pub(super) errors: Vec<Diagnostic>,
    /// Where the nodes of its source start, once asked.
    starts: OnceLock<Vec<(u64, usize)>>,
}

impl Laid {
    /// Where the nodes of its source start (see [`span_starts`]).
    pub(super) fn starts(&self) -> &[(u64, usize)] {
        self.starts.get_or_init(|| span_starts(&self.source))
    }
}

/// What a layout asked, with what it was answered.
pub(super) struct Reads {
    /// Of the table.
    table: comemo::Constraint<<Introspector as Track>::Call>,
    /// Of the files: the pictures, the entries, the modules, the fonts.
    files: comemo::Constraint<<dyn World as Track>::Call>,
}

impl fmt::Debug for Reads {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Reads")
    }
}

impl Reads {
    /// Whether a layout made from this table would be the same.
    pub(super) fn hold(&self, table: &Introspector) -> bool {
        self.table.validate(table)
    }

    /// Whether the files are those the part was laid out from.
    pub(super) fn same_files(&self, desk: &Desk<'_>, source: &Source) -> bool {
        let world = desk.world(source.clone());
        let world: &dyn World = &world;
        self.files.validate(world)
    }
}

/// Lays a part out once, with a table. `key` is the number the part is known by.
pub(super) fn lay(desk: &Desk<'_>, source: Source, key: u64, known: &Introspector) -> Result<Laid, CompileError> {
    let world = desk.world(source.clone());
    let reads = Reads { table: comemo::Constraint::new(), files: comemo::Constraint::new() };
    let mut said = Sink::new();
    let done = {
        let world: &dyn World = &world;
        let world = world.track_with(&reads.files);
        compile::evaluate(world, &source, &mut said)
            .and_then(|content| compile::lay_out(world, &content, known.track_with(&reads.table), &mut said))
    };
    let told = |found: &[typst::diag::SourceDiagnostic]| found.iter().map(|one| world.told(one)).collect::<Vec<_>>();
    let pages = match done {
        Ok(document) => document.pages,
        Err(errors) => return Err(CompileError(told(&errors))),
    };
    let errors = told(&said.delayed());
    let warnings = told(&said.warnings());
    let named = named(&pages, key);
    Ok(Laid { source, pages, named, reads, warnings, errors, starts: OnceLock::new() })
}

/// The elements of the pages of a part, in order, under names made from the number of the part.
fn named(pages: &[Page], key: u64) -> Vec<Placed> {
    let mut builder = IntrospectorBuilder::new();
    let mut found = Vec::new();
    for (rank, page) in pages.iter().enumerate() {
        builder.discover_in_frame(&mut found, &page.frame, number(rank), Transform::identity());
    }
    // It is the table that puts what is out of the flow (a note, a figure at the top of a page)
    // where it is in the text.
    let table = builder.finalize(found);
    let renamed = table.all().filter_map(|element| {
        let place = element.location()?;
        let mut element = element.clone();
        element.set_location(Location::new(typst::utils::hash128(&(key, place.hash()))));
        Some((element, table.position(place)))
    });
    renamed.collect()
}

/// The table for the part of rank `own`: its own elements under the names its layout gives them,
/// those of the others under their other names.
pub(super) fn of(parts: &[Option<Arc<Laid>>], own: usize, odd: bool) -> Introspector {
    let mut builder = IntrospectorBuilder::new();
    let mut all: Vec<Placed> = Vec::new();
    let mut last: Option<&Page> = None;
    for (rank, part) in parts.iter().enumerate() {
        let Some(part) = part else { continue };
        if let Some(blank) = last.filter(|_| odd && builder.pages % 2 == 1) {
            builder.pages += 1;
            builder.page_numberings.push(blank.numbering.clone());
            builder.page_supplements.push(blank.supplement.clone());
        }
        let first = builder.pages;
        for (at, page) in part.pages.iter().enumerate() {
            builder.page_numberings.push(page.numbering.clone());
            builder.page_supplements.push(page.supplement.clone());
            if rank == own {
                builder.discover_in_frame(&mut all, &page.frame, number(first + at), Transform::identity());
            }
        }
        if rank != own {
            all.extend(part.named.iter().map(|(element, place)| {
                (element.clone(), Position { page: number(first + place.page.get() - 1), point: place.point })
            }));
        }
        builder.pages += part.pages.len();
        last = part.pages.last();
    }
    builder.finalize(all)
}

/// The pages of the parts, one after the other, each with its number, and the blank ones that
/// bring a chapter to a page on the right. `true` beside a part: its first page is page 1.
pub(super) fn joined<'a>(parts: impl Iterator<Item = (&'a Laid, bool)>, odd: bool) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    let mut count = 0;
    for (part, restarts) in parts {
        if let Some(blank) = pages.last().filter(|_| odd && pages.len() % 2 == 1).map(blank_after) {
            count += 1;
            pages.push(blank);
        }
        if restarts {
            count = 0;
        }
        for (rank, page) in part.pages.iter().enumerate() {
            count += 1;
            // Typst counted from 1 in the part: a jump is where the main matter starts.
            if rank > 0 && page.number != part.pages[rank - 1].number + 1 {
                count = page.number;
            }
            pages.push(Page { number: count, ..page.clone() });
        }
    }
    pages
}

/// The page with nothing on it after a page.
fn blank_after(page: &Page) -> Page {
    let frame = Frame::hard(page.frame.size());
    Page {
        frame,
        fill: page.fill.clone(),
        numbering: page.numbering.clone(),
        supplement: page.supplement.clone(),
        number: page.number + 1,
    }
}

/// A document without pages.
pub(super) fn nothing() -> PagedDocument {
    PagedDocument {
        pages: Vec::new(),
        info: typst::model::DocumentInfo::default(),
        introspector: Introspector::default(),
    }
}

/// A page number of Typst, from 1, for a rank from 0.
fn number(rank: usize) -> NonZeroUsize {
    NonZeroUsize::MIN.saturating_add(rank)
}
