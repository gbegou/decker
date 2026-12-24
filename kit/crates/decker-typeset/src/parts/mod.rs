//! A long document typeset by parts: each chapter apart, all with the numbers of the whole.
//!
//! Typst lays a document out again and again until its numbers hold, and after a formula is
//! added near the start nearly every page has to be made again: in a thesis that takes more than
//! a second. But a chapter starts a page, so its pages depend on the other chapters by numbers
//! and places only: what a reference prints, how many pages come before. So each chapter (or a few
//! short ones together) is compiled as a source of its own, against one **table** of the numbers and places of all the
//! parts, and three things follow:
//!
//! - after a key, the chapter it is in is laid out, and the others are only asked whether what
//!   they read in the table still holds (Typst notes what a layout reads);
//! - those for which it does not are laid out again at the same time, on all the processors;
//! - it ends when the table suits every part. That is the condition the loop of Typst over the
//!   whole document ends on, so the pages are the same: `tests/parts.rs` compares them.
//!
//! The rest of the crate sees no difference: a [`Compiled`] has all the pages, and what is drawn
//! on them leads back to the one source of the document (see [`Cut`]).
//!
//! | File | What it does |
//! |---|---|
//! | `cut.rs` | cuts the source where the chapters start, or says that it cannot be |
//! | `table.rs` | all that depends on how Typst works inside: **read it at an upgrade** |
//! | this one | the rounds, and what is kept from one key to the next |
//!
//! What the pages are not good for is a PDF: the links in it go from a page to another by the
//! names Typst gives to places, which only a whole run makes. An export makes one
//! ([`Compiled::is_by_parts`]). A document that cannot be cut, or whose parts do not settle, is
//! typeset whole too.

mod cut;
mod table;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use rayon::prelude::*;
use typst::layout::PagedDocument;
use typst::syntax::{FileId, Source, VirtualPath};

pub(crate) use cut::can_be_cut;
pub(crate) use cut::Cutting;
use cut::{cut, Cut};
use table::Laid;

use crate::engine::{CompileError, Compiled, Desk, Origin};
use crate::write::Written;

/// The most times the parts are gone through, as [`crate::compile`] does for a whole document.
const MOST_ROUNDS: usize = 5;

/// The parts of a document, as last laid out: what the pages lead back through, and what the
/// next key starts from.
#[derive(Debug)]
pub(crate) struct Parts {
    /// The source of the whole document.
    pub(crate) text: String,
    /// The parts, in order, each with its place in that source.
    parts: Vec<(Cut, Arc<Laid>)>,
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
    /// How many layouts there were.
    layouts: usize,
}

/// Compiles a document by parts, starting from its parts of a moment ago. `None` when the parts
/// do not settle: the document must then be typeset whole.
pub(crate) fn compile(
    desk: &Desk<'_>,
    written: &Written,
    cutting: Cutting,
    before: Option<&Parts>,
) -> Option<Result<Compiled, CompileError>> {
    // A part is known by its first block, whatever is added or taken out before it.
    let kept: HashMap<u64, &Arc<Laid>> =
        before.iter().flat_map(|before| &before.parts).map(|(cut, laid)| (cut.key, laid)).collect();
    let cuts = cut(written, cutting.shortest, |key| kept.contains_key(&key));
    let laid = cuts.iter().map(|cut| kept.get(&cut.key).map(|laid| Arc::clone(laid))).collect();
    let mut rounds = Rounds { desk, cuts, laid, odd: cutting.odd, layouts: 0 };
    let settled = roomy(|| rounds.settle());
    log::debug!("typst: {} parts, laid out {} times", rounds.cuts.len(), rounds.layouts);
    match settled {
        Ok(true) => rounds.joined(written),
        Ok(false) => None,
        Err(error) => Some(Err(error)),
    }
}

impl Rounds<'_> {
    /// Lays the parts out until the table suits them all; gives whether it does in the end.
    fn settle(&mut self) -> Result<bool, CompileError> {
        // Those that were edited first, alone: it is after them that the numbers of the others
        // are right or wrong.
        let mut wrong = self.edited();
        for _ in 0..MOST_ROUNDS {
            if wrong.is_empty() {
                break;
            }
            self.lay(&wrong)?;
            wrong = self.unsuited(&wrong);
        }
        let all: Vec<usize> = (0..self.cuts.len()).collect();
        for _ in 0..MOST_ROUNDS {
            wrong = self.unsuited(&all);
            if wrong.is_empty() {
                return Ok(true);
            }
            self.lay(&wrong)?;
        }
        Ok(self.unsuited(&all).is_empty())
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
        let suits = |rank: usize| {
            self.laid[rank].as_ref().is_some_and(|laid| laid.reads.hold(&table::of(&self.laid, rank, self.odd)))
        };
        among.par_iter().copied().filter(|rank| !suits(*rank)).collect()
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
        table::lay(self.desk, source, cut.key, &table::of(&self.laid, rank, self.odd))
    }

    /// The pages of all the parts, one after the other. `None` when one was not laid out, which
    /// cannot be.
    fn joined(self, written: &Written) -> Option<Result<Compiled, CompileError>> {
        let laid: Vec<Arc<Laid>> = self.laid.into_iter().collect::<Option<_>>()?;
        let parts: Vec<(Cut, Arc<Laid>)> = self.cuts.into_iter().zip(laid).collect();
        // What cannot be known while the numbers are not right (a label that is nowhere).
        let said = |what: fn(&Laid) -> &Vec<_>| -> Vec<_> {
            parts.iter().flat_map(|(cut, laid)| what(laid).iter().cloned().map(|one| cut.in_whole(one))).collect()
        };
        let errors = said(|laid| &laid.errors);
        if !errors.is_empty() {
            return Some(Err(CompileError(errors)));
        }
        let warnings = said(|laid| &laid.warnings);
        let pages = table::joined(parts.iter().map(|(cut, laid)| (laid.as_ref(), cut.restarts)), self.odd);
        let document = PagedDocument { pages, ..table::nothing() };
        let parts = Parts { text: written.source.clone(), parts };
        Some(Ok(Compiled { document, origin: Origin::Parts(Arc::new(parts)), warnings }))
    }
}

impl Parts {
    /// Where each node of the parts starts in the source of the whole document, by the number of
    /// its span, sorted (see [`crate::geometry::span_starts`]). The numbers of two parts are never
    /// the same: a span says which file it is of.
    pub(crate) fn starts(&self) -> Vec<(u64, usize)> {
        let mut all: Vec<(u64, usize)> = Vec::new();
        for (cut, laid) in &self.parts {
            all.extend(laid.starts().iter().filter_map(|(span, at)| Some((*span, cut.whole(*at)?))));
        }
        all.sort_unstable();
        all
    }
}

/// Does the work on threads kept for that, which have the room that deep nesting takes (see
/// `room.rs` of `decker-session`): the threads Typst shares its work among have the usual 2 MB,
/// and here a whole chapter is read on one of them.
fn roomy<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    /// The stack of a thread, in bytes. The system takes only what is used.
    const ROOM: usize = 32 * 1024 * 1024;
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    match POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().stack_size(ROOM).build().ok()) {
        Some(pool) => pool.install(work),
        None => work(),
    }
}
