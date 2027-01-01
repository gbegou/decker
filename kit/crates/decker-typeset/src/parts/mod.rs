//! A long document typeset by parts: each chapter apart, all with the numbers of the whole.
//!
//! Typst lays a document out again and again until its numbers hold, and after a formula is
//! added near the start nearly every page has to be made again: in a thesis that takes more than
//! a second. But a chapter starts a page, so its pages depend on the other chapters by numbers
//! and places only: what a reference prints, how many pages come before. So each chapter (or a few
//! short ones together) is compiled as a source of its own, against one **table** of the numbers
//! and places of all the parts, and four things follow:
//!
//! - after a key, the chapter it is in is laid out, and the others are only asked whether what
//!   they read in the table still holds (Typst notes what a layout reads);
//! - those for which it does not are laid out again at the same time, on all the processors;
//! - meanwhile the chapter that was edited can be shown ([`Early`]);
//! - it ends when the table suits every part. That is the condition the loop of Typst over the
//!   whole document ends on, so the pages are the same: `tests/parts.rs` compares them.
//!
//! The rest of the crate sees no difference: a [`Compiled`] has all the pages, and what is drawn
//! on them leads back to the one source of the document (see [`Cut`]).
//!
//! | File | What it does |
//! |---|---|
//! | `cut.rs` | cuts the source where the chapters start, or says that it cannot be |
//! | `apart.rs` | says which formulas and figures of the others a part need not know |
//! | `table.rs` | all that depends on how Typst works inside: **read it at an upgrade** |
//! | `linked.rs` | makes one document of the parts, for a PDF: at an upgrade too |
//! | this one | the rounds, and what is kept from one key to the next |
//!
//! A PDF is made of the same pages, once each element has a name of its own (`linked.rs`): it is
//! the file a whole run gives. A document that cannot be cut, or whose parts do not settle, is
//! typeset whole too.

mod apart;
mod cut;
mod linked;
mod table;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use rayon::prelude::*;
use typst::introspection::Introspector;
use typst::layout::PagedDocument;
use typst::syntax::{FileId, Source, Span, VirtualPath};

pub(crate) use apart::Apart;
pub(crate) use cut::can_be_cut;
pub(crate) use cut::Cutting;
use cut::{cut, Cut, Titles};
use table::{Laid, Told};

use crate::engine::{CompileError, Compiled, Desk, Origin};
use crate::geometry::{start_among, Piece};
use crate::write::Written;

/// The most times the parts are gone through, as [`crate::compile`] does for a whole document.
const MOST_ROUNDS: usize = 5;

/// What is given the pages early: once the parts that were edited are laid out, while others are
/// laid out again because of them. Those others are as they were a moment ago, with their old
/// numbers; what was typed is right.
pub(crate) type Early<'a> = &'a (dyn Fn(Compiled) + Sync);

/// The parts of a document, as last laid out: what the pages lead back through, and what the
/// next key starts from.
#[derive(Debug)]
pub(crate) struct Parts {
    /// The source of the whole document.
    pub(crate) text: String,
    /// The parts, in order, each with its place in that source.
    parts: Vec<(Cut, Arc<Laid>)>,
    /// Whether each starts on a page on the right.
    odd: bool,
    /// The rank of the first page of each.
    first: Vec<usize>,
    /// Which part the source of a file is.
    files: HashMap<FileId, usize>,
    /// Some parts still print numbers of before: they wait to be updated.
    pub(crate) due: bool,
}

/// The parts being laid out.
struct Rounds<'a> {
    /// What Typst reads.
    desk: &'a Desk<'a>,
    /// The parts to lay out.
    cuts: Vec<Cut>,
    /// The layout of each, once there is one.
    laid: Vec<Option<Arc<Laid>>>,
    /// Whether each part starts on a page on the right.
    odd: bool,
    /// Whose numbers start again in each chapter.
    apart: Apart,
    /// How many layouts there were.
    layouts: usize,
    /// The source of the whole.
    text: &'a str,
    /// See [`Parts::due`].
    due: bool,
}

/// Compiles a document by parts, starting from its parts of a moment ago. `None` when the parts
/// do not settle: the document must then be typeset whole.
pub(crate) fn compile(
    desk: &Desk<'_>,
    written: &Written,
    cutting: Cutting,
    before: Option<&Parts>,
    early: Option<Early<'_>>,
) -> Option<Result<Compiled, CompileError>> {
    // A part is known by its first block, whatever is added or taken out before it.
    let kept: HashMap<u64, &Arc<Laid>> =
        before.iter().flat_map(|before| &before.parts).map(|(cut, laid)| (cut.key, laid)).collect();
    let cuts = cut(written, cutting, |key| kept.contains_key(&key));
    let laid = cuts.iter().map(|cut| kept.get(&cut.key).map(|laid| Arc::clone(laid))).collect();
    let Cutting { odd, apart, .. } = cutting;
    let mut rounds = Rounds { desk, cuts, laid, odd, apart, layouts: 0, text: &written.source, due: false };
    // With no part of before to leave as it is, all are made.
    if cutting.hold && rounds.laid.iter().any(Option::is_some) {
        let held = roomy(|| rounds.settle_edited());
        log::debug!("typst: {} parts, laid out {} times, numbers held", rounds.cuts.len(), rounds.layouts);
        // What is wrong may only be so until the other parts follow.
        if let Some(Ok(joined)) = held.ok().and_then(|_| rounds.joined()) {
            return Some(Ok(joined));
        }
        rounds.due = false;
    }
    let settled = roomy(|| rounds.settle(early));
    log::debug!("typst: {} parts, laid out {} times", rounds.cuts.len(), rounds.layouts);
    match settled {
        Ok(true) => rounds.joined(),
        Ok(false) => None,
        Err(error) => Some(Err(error)),
    }
}

impl Rounds<'_> {
    /// Lays the parts out until the table suits them all; gives whether it does in the end.
    /// `early` is given the pages when that takes more than those that were edited.
    fn settle(&mut self, early: Option<Early<'_>>) -> Result<bool, CompileError> {
        // Those that were edited first, alone: it is after them that the numbers of the others
        // are right or wrong.
        let first = self.laid.iter().any(Option::is_none);
        self.lay_edited()?;
        let mut wrong;
        let all: Vec<usize> = (0..self.cuts.len()).collect();
        let mut early = early.filter(|_| !first);
        for _ in 0..MOST_ROUNDS {
            wrong = self.unsuited(&all);
            if wrong.is_empty() {
                return Ok(true);
            }
            let soon = early.take().and_then(|early| Some((early, self.joined()?.ok()?)));
            // Shown and drawn beside the work that is left.
            let show = || soon.into_iter().for_each(|(early, pages)| early(pages));
            rayon::join(|| self.lay(&wrong), show).0?;
        }
        Ok(self.unsuited(&all).is_empty())
    }

    /// Lays out the parts that were edited, until the table suits them.
    fn lay_edited(&mut self) -> Result<(), CompileError> {
        let mut wrong = self.edited();
        for _ in 0..MOST_ROUNDS {
            if wrong.is_empty() {
                break;
            }
            self.lay(&wrong)?;
            wrong = self.unsuited(&wrong);
        }
        Ok(())
    }

    /// Lays out the parts that were edited and no other, and notes whether others would have to
    /// follow.
    fn settle_edited(&mut self) -> Result<(), CompileError> {
        self.lay_edited()?;
        let all: Vec<usize> = (0..self.cuts.len()).collect();
        self.due = !self.unsuited(&all).is_empty();
        Ok(())
    }

    /// The parts that have no layout yet, or whose layout is of another text or other files.
    fn edited(&self) -> Vec<usize> {
        let stale = |(cut, laid): (&Cut, &Option<Arc<Laid>>)| match laid {
            Some(laid) => laid.source.text() != cut.text || !laid.reads.same_files(self.desk, &laid.source),
            None => true,
        };
        (0..self.cuts.len()).filter(|rank| stale((&self.cuts[*rank], &self.laid[*rank]))).collect()
    }

    /// Those of some parts that read in the table something that is no longer there.
    fn unsuited(&self, among: &[usize]) -> Vec<usize> {
        let suits = |rank: usize| self.laid[rank].as_ref().is_some_and(|laid| laid.reads.hold(&self.table(rank)));
        among.par_iter().copied().filter(|rank| !suits(*rank)).collect()
    }

    /// The table for a part.
    fn table(&self, rank: usize) -> Introspector {
        let cut = &self.cuts[rank];
        // A list has all the figures there are.
        let apart = Some(self.apart).filter(|apart| apart.any() && cut.titles != Titles::All);
        let without = apart.map(|apart| {
            let named = |other: usize| self.laid[other].as_ref().is_some_and(|laid| laid.is_named(&cut.names));
            let needed = apart::needed(self.cuts.len(), rank, named, |other| self.cuts[other].again);
            (apart, needed)
        });
        table::of(&self.laid, rank, &Told { titles: cut.titles, titles_of: &cut.titles_of, without }, self.odd)
    }

    /// Lays some parts out, at the same time.
    fn lay(&mut self, ranks: &[usize]) -> Result<(), CompileError> {
        self.layouts += ranks.len();
        let made: Vec<_> = ranks.par_iter().map(|rank| (*rank, self.one(*rank))).collect();
        let mut errors = Vec::new();
        for (rank, laid) in made {
            match laid {
                Ok(laid) => self.laid[rank] = Some(Arc::new(laid)),
                Err(CompileError(found)) => {
                    errors.extend(found.into_iter().map(|one| self.cuts[rank].in_whole(one)));
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(CompileError(errors))
        }
    }

    /// Lays a part out.
    fn one(&self, rank: usize) -> Result<Laid, CompileError> {
        let cut = &self.cuts[rank];
        let source = match &self.laid[rank] {
            // Edited rather than read afresh, as `Engine::compile_after` explains.
            Some(laid) => {
                let mut source = laid.source.clone();
                source.replace(&cut.text);
                source
            }
            None => {
                Source::new(FileId::new(None, VirtualPath::new(format!("/part-{}.typ", cut.key))), cut.text.clone())
            }
        };
        table::lay(self.desk, source, cut.key, &self.table(rank))
    }

    /// The pages of all the parts, one after the other. `None` when one was not laid out, which
    /// cannot be.
    fn joined(&self) -> Option<Result<Compiled, CompileError>> {
        let laid: Vec<Arc<Laid>> = self.laid.iter().cloned().collect::<Option<_>>()?;
        let parts: Vec<(Cut, Arc<Laid>)> = self.cuts.iter().cloned().zip(laid).collect();
        // What cannot be known while the numbers are not right (a label that is nowhere).
        let said = |what: fn(&Laid) -> &Vec<_>| -> Vec<_> {
            parts.iter().flat_map(|(cut, laid)| what(laid).iter().cloned().map(|one| cut.in_whole(one))).collect()
        };
        let errors = said(|laid| &laid.errors);
        if !errors.is_empty() {
            return Some(Err(CompileError(errors)));
        }
        let warnings = said(|laid| &laid.warnings);
        let (pages, first) =
            table::joined(parts.iter().map(|(cut, laid)| (laid.pages.as_slice(), cut.restarts)), self.odd);
        let info = parts.first().map(|(_, laid)| laid.info.clone()).unwrap_or_default();
        let document = PagedDocument { pages, info, introspector: Introspector::default() };
        let files = parts.iter().enumerate().map(|(rank, (_, laid))| (laid.source.id(), rank)).collect();
        let parts = Parts { text: self.text.to_string(), parts, odd: self.odd, first, files, due: self.due };
        Some(Ok(Compiled { document, origin: Origin::Parts(Arc::new(parts)), warnings }))
    }
}

impl Parts {
    /// The document as a whole run would give it, for a PDF (see `linked.rs`). `None` when a link
    /// leads to something that is in no part.
    pub(crate) fn linked(&self) -> Option<PagedDocument> {
        let laid: Vec<&Laid> = self.parts.iter().map(|(_, laid)| laid.as_ref()).collect();
        let renamed = roomy(|| linked::renamed(&laid))?;
        let restarts = self.parts.iter().map(|(cut, _)| cut.restarts);
        let (pages, _) = table::joined(renamed.iter().map(Vec::as_slice).zip(restarts), self.odd);
        let info = self.parts.first().map(|(_, laid)| laid.info.clone()).unwrap_or_default();
        let introspector = linked::table(&pages);
        Some(PagedDocument { pages, info, introspector })
    }

    /// Where the node of a span starts in the source of the whole document.
    pub(crate) fn start(&self, span: Span) -> Option<usize> {
        // A span says which file it is of, and each part is one.
        let (cut, laid) = &self.parts[*self.files.get(&span.id()?)?];
        cut.whole(start_among(laid.starts(), span)?)
    }

    /// The parts, for the reading of their places.
    pub(crate) fn pieces(&self) -> Vec<Piece<'_>> {
        let parts = self.parts.iter().zip(&self.first);
        parts
            .map(|((cut, laid), first)| Piece {
                source: cut.own(),
                pages: *first..*first + laid.pages.len(),
                kept: &laid.places,
            })
            .collect()
    }
}

/// Does the work on threads kept for that, which have the room that deep nesting takes (see
/// `room.rs` of `decker-session`): the threads Typst shares its work among have the usual 2 MB,
/// and here a whole chapter is read on one of them.
pub(crate) fn roomy<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    /// The stack of a thread, in bytes. The system takes only what is used.
    const ROOM: usize = 32 * 1024 * 1024;
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    match POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().stack_size(ROOM).build().ok()) {
        Some(pool) => pool.install(work),
        None => work(),
    }
}
