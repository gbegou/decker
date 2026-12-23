//! Every chapter typeset apart, against one table of the numbers and places of all of them.
//!
//! It is the same trial as `chapter.rs`, carried to its end. A layout says what it read of the
//! table it was given; after an edit, the chapter it is in is laid out first, then only the
//! chapters for which the new table answers otherwise, until the table suits every one. Where
//! this ends is where Typst's own loop over the whole document ends: each chapter was laid out
//! with the numbers its document has.

use std::ops::Range;
use std::time::Instant;

use decker_doc::Document;
use decker_typeset::{write, Options, Written};
use rayon::prelude::*;
use typst::introspection::{Introspector, IntrospectorBuilder};
use typst::layout::{Page, PagedDocument, Position, Transform};
use typst::syntax::Source;

use crate::chapter::{elements, number, Placed};
use crate::edits::chapters;
use crate::trial::{preamble, prints, rules, unwrapped, Took};
use crate::world::{since, Bench, Read};

/// The most times the parts are gone through, as the layouts of a whole document.
const MOST_ROUNDS: usize = 5;

/// A part laid out.
struct Laid {
    /// Its pages.
    pages: Vec<Page>,
    /// Its source.
    source: Source,
    /// What the layout read of the table.
    read: Read,
    /// Its elements under names no other part uses, their pages counted from its first.
    named: Vec<Placed>,
}

/// The parts of a document: what is before the chapters, the chapters, the lists after them.
#[derive(Default)]
pub struct Parts {
    /// What each showed last.
    laid: Vec<Laid>,
}

/// The blocks of each part.
fn stretches(document: &Document) -> Vec<Range<usize>> {
    let chapters = chapters(document);
    let first = chapters.first().map_or(0, |range| range.start);
    let last = chapters.last().map_or(0, |range| range.end);
    let after = last..document.blocks().len();
    std::iter::once(0..first).chain(chapters).chain(std::iter::once(after)).collect()
}

/// The source of a part. The first has the title of the document.
fn source(document: &Document, written: &Written, range: &Range<usize>) -> String {
    let start = preamble(written);
    if range.start == 0 {
        let end = document.blocks().get(range.end).map_or(written.source.len(), |block| place(written, block.id).start);
        // The rule before the next part is the next part's.
        let end =
            written.source[..end].rfind("#show: decker.main-matter").filter(|at| *at > start.len()).unwrap_or(end);
        return unwrapped(&written.source[..end]);
    }
    let mut out = start.replacen("own-template: false", "own-template: true", 1);
    let blocks = &document.blocks()[range.clone()];
    if let (Some(first), Some(last)) = (blocks.first(), blocks.last()) {
        let from = place(written, first.id).start;
        out.push_str(&rules(written, from));
        out.push_str(&written.source[from..place(written, last.id).end]);
    }
    unwrapped(&out)
}

/// Where a block is in the source.
fn place(written: &Written, wanted: decker_doc::BlockId) -> Range<usize> {
    written.blocks.iter().find(|(_, id)| *id == wanted).map_or(0..0, |(range, _)| range.clone())
}

impl Parts {
    /// The table as the part of rank `own` needs it: its own elements under the names its layout
    /// gives them, those of the others under their other names.
    fn table(&self, own: usize) -> Introspector {
        let mut builder = IntrospectorBuilder::new();
        let mut all: Vec<Placed> = Vec::new();
        for (rank, part) in self.laid.iter().enumerate() {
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
                    let page = number(first + place.page.get() - 1);
                    (element.clone(), Position { page, point: place.point })
                }));
            }
            builder.pages += part.pages.len();
        }
        builder.finalize(all)
    }

    /// Lays a part out.
    fn lay(&self, bench: &Bench, rank: usize, text: &str) -> Result<Laid, String> {
        let before = self.laid.get(rank).map(|laid| &laid.source);
        let known = self.table(rank);
        let (document, source, read) = bench.once(&format!("part-{rank}.typ"), text, before, &known)?;
        let PagedDocument { pages, .. } = document;
        let named = elements(&pages, 0..pages.len(), rank + 1);
        Ok(Laid { pages, source, read, named })
    }

    /// Whether what a part read of the table still holds.
    fn holds(&self, rank: usize) -> bool {
        self.laid[rank].read.validate(&self.table(rank))
    }

    /// Lays out the parts that were edited until each suits itself; gives how many layouts it took.
    fn edited(&mut self, bench: &Bench, texts: &[String]) -> Result<usize, String> {
        let mut layouts = 0;
        for (rank, text) in texts.iter().enumerate() {
            if self.laid.get(rank).is_some_and(|laid| laid.source.text() == text) {
                continue;
            }
            for _ in 0..MOST_ROUNDS {
                let laid = self.lay(bench, rank, text)?;
                layouts += 1;
                if rank < self.laid.len() {
                    self.laid[rank] = laid;
                } else {
                    self.laid.push(laid);
                }
                if self.holds(rank) {
                    break;
                }
            }
        }
        Ok(layouts)
    }

    /// Lays out again, together, the parts for which the table changed, until it suits them all.
    fn others(&mut self, bench: &Bench, texts: &[String], took: &mut Took) -> Result<(), String> {
        for _ in 0..MOST_ROUNDS {
            let clock = Instant::now();
            let ranks: Vec<usize> = (0..texts.len()).collect();
            let wrong: Vec<usize> = ranks.into_par_iter().filter(|rank| !self.holds(*rank)).collect();
            took.typst.check += since(clock);
            if wrong.is_empty() {
                break;
            }
            let clock = Instant::now();
            let made: Result<Vec<(usize, Laid)>, String> =
                wrong.into_par_iter().map(|rank| Ok((rank, self.lay(bench, rank, &texts[rank])?))).collect();
            for (rank, laid) in made? {
                took.typst.rounds += 1;
                self.laid[rank] = laid;
            }
            took.typst.again += since(clock);
        }
        Ok(())
    }

    /// Brings every part up to date.
    pub fn settle(&mut self, bench: &Bench, document: &Document, options: &Options) -> Result<Took, String> {
        let start = Instant::now();
        let written = write(document, options);
        let texts: Vec<String> = stretches(document).iter().map(|range| source(document, &written, range)).collect();
        let mut took = Took { write: since(start), ..Took::default() };
        took.typst.rounds = self.edited(bench, &texts)?;
        took.live = since(start);
        self.others(bench, &texts, &mut took)?;
        let clock = Instant::now();
        let all: u128 = self.laid.iter().map(|laid| prints(&laid.pages)).fold(0, |all, one| all ^ one);
        std::hint::black_box(all);
        took.prints = since(clock);
        took.total = since(start);
        Ok(took)
    }

    /// The pages of all the parts, one after the other, each with its number.
    pub fn joined(&self) -> PagedDocument {
        let (mut pages, mut number) = (Vec::new(), 0);
        for laid in &self.laid {
            // The main matter counts from 1 again; every other part goes on.
            if laid.source.text().contains("#show: decker.main-matter") {
                number = 0;
            }
            for page in &laid.pages {
                number += 1;
                pages.push(Page { number, ..page.clone() });
            }
        }
        PagedDocument { pages, info: typst::model::DocumentInfo::default(), introspector: Introspector::default() }
    }
}
