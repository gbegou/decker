//! The blocks that changed, typeset apart from the document.
//!
//! They are set on one page as tall as needed, between two words that stand for what is before and
//! after them, so that the space at both ends is that of the document. `place.rs` then cuts that page
//! and puts it over the old ones.

use std::collections::HashMap;
use std::sync::OnceLock;

use decker_doc::{Block, Document};
use decker_layout::ResolvedLayout;
use typst::layout::{Frame, FrameItem};

use super::leaves::{leaves, From, Leaf, Origins};
use super::Ground;
use crate::engine::{Compiled, Engine};
use crate::files::Files;
use crate::geometry::{Spot, Starts};
use crate::typeset::set_aside;
use crate::write::{modules, write_alone, Counted, Neighbour, Options, Printed, Written, WrittenAlone, ATOM_LABEL};

/// How many times the blocks are written again without what Typst refuses.
const ROUNDS: usize = 4;

/// Blocks typeset apart: on one very tall page, with a word before and after them.
#[derive(Debug)]
pub(super) struct Apart {
    /// The page as compiled: what the next key starts from.
    pub(super) compiled: Compiled,
    /// The way back from it.
    pub(super) written: Written,
    /// Where the nodes of the source start.
    pub(super) starts: Starts,
    /// What is drawn, with what the references printed put back in their boxes.
    pub(super) frame: Frame,
    /// What was put back in the boxes, by their labels.
    pub(super) boxes: HashMap<String, Printed>,
    /// The things drawn by the blocks and by the words around them.
    pub(super) leaves: Vec<Leaf>,
}

impl Apart {
    /// What the blocks drew.
    pub(super) fn inside(&self) -> Vec<Leaf> {
        self.leaves.iter().filter(|leaf| leaf.from == From::Inside).copied().collect()
    }

    /// Widens the box of a reference to the letters it holds, as they are read on a page (the
    /// box alone is as tall as a capital): `text` is the name of its text, `at` its place there.
    pub(super) fn widen(&self, text: &str, at: usize, spot: &mut Spot) {
        let printed = self.boxes.get(&format!("{ATOM_LABEL}{text}-{at}"));
        let Some(Printed { frame, .. }) = printed.filter(|one| one.traced) else { return };
        let nowhere = Origins { starts: &Starts::Nowhere, inside: 0..0, blocks: &HashMap::new() };
        let (left, top) = (spot.left, spot.top);
        for leaf in leaves(frame, &nowhere) {
            spot.left = spot.left.min(left + leaf.left);
            spot.right = spot.right.max(left + leaf.right);
            spot.top = spot.top.min(top + leaf.top);
            spot.bottom = spot.bottom.max(top + leaf.bottom);
        }
    }

    /// The top of the word after them.
    pub(super) fn after(&self) -> Option<f64> {
        self.leaves.iter().find(|leaf| leaf.from == From::After).map(|leaf| leaf.top)
    }
}

/// What is asked of [`typeset_apart`].
pub(super) struct Asked<'a> {
    /// The typesetter.
    pub(super) engine: &'a Engine,
    /// The pages the blocks are for.
    pub(super) ground: &'a Ground,
    /// The document the blocks are of.
    pub(super) document: &'a Document,
    /// Its layout, worked out.
    pub(super) layout: &'a ResolvedLayout,
    /// What is numbered before the blocks.
    pub(super) counted: &'a Counted,
    /// The files it reads.
    pub(super) files: &'a Files,
    /// The notations, the acronyms, the definitions.
    pub(super) options: &'a Options,
}

/// Typesets the blocks `range` of the document alone. `None` when Typst refuses them.
pub(super) fn typeset_apart(
    asked: &Asked<'_>,
    range: &std::ops::Range<usize>,
    before: Option<&Apart>,
) -> Option<Apart> {
    let blocks: &[Block] = asked.document.blocks();
    let mut excerpt = asked.document.excerpt(&blocks[range.clone()]);
    // The title block is not printed again.
    let meta = std::mem::take(&mut excerpt.meta);
    excerpt.meta.language = meta.language;
    excerpt.meta.bibliography = meta.bibliography;
    let previous = range.start.checked_sub(1).and_then(|at| blocks.get(at));
    let after = blocks.get(range.end).map_or_else(Neighbour::end, |block| Neighbour::of(Some(block), asked.layout));
    let beside = (Neighbour::of(previous, asked.layout), after);
    let mut options = asked.options.clone();
    options.refused.extend(asked.ground.refused.clone());
    for _ in 0..ROUNDS {
        let ground = asked.ground;
        let labels = (&ground.labels, &ground.typeset.written.targets);
        let alone = write_alone(&excerpt, &options, &ground.printed, labels, asked.counted, beside.clone());
        let from = before.map(|before| &before.compiled);
        let compiled =
            aside(|| asked.engine.compile_aside(&alone.written.source, asked.files, &modules(&options), from));
        match compiled {
            Ok(compiled) => return finish(compiled, alone),
            Err(errors) => {
                let known = options.failed.len() + options.refused.len();
                set_aside(&errors, &excerpt, &alone.written, &mut options);
                if options.failed.len() + options.refused.len() == known {
                    return None;
                }
            }
        }
    }
    None
}

/// Reads what is drawn on the page of the blocks.
fn finish(compiled: Compiled, alone: WrittenAlone) -> Option<Apart> {
    let WrittenAlone { written, boxes } = alone;
    // A second page means that something started a page: it cannot be put back.
    let [page] = compiled.document.pages.as_slice() else { return None };
    let frame = filled(&page.frame, &boxes);
    let starts = compiled.starts();
    let (first, last) = (written.blocks.first()?, written.blocks.iter().map(|(range, _)| range.end).max()?);
    let origins = Origins {
        starts: &starts,
        inside: first.0.start..last,
        blocks: &written.blocks.iter().map(|(range, id)| (*id, range.start)).collect(),
    };
    let leaves = leaves(&frame, &origins);
    Some(Apart { compiled, written, starts, frame, boxes, leaves })
}

/// A copy of a frame in which each empty box holds what the page printed there.
fn filled(frame: &Frame, boxes: &HashMap<String, Printed>) -> Frame {
    if boxes.is_empty() {
        return frame.clone();
    }
    let mut out = Frame::new(frame.size(), frame.kind());
    out.set_baseline(frame.baseline());
    for (position, item) in frame.items() {
        let item = match item {
            FrameItem::Group(group) => {
                let mut group = group.clone();
                let label = group.label.map(|label| label.resolve());
                let printed = label.as_ref().and_then(|label| boxes.get(label.as_str()));
                group.frame = printed.map_or_else(|| filled(&group.frame, boxes), |one| one.frame.clone());
                FrameItem::Group(group)
            }
            other => other.clone(),
        };
        out.push(*position, item);
    }
    out
}

/// Runs a short typesetting on a thread kept for that.
///
/// Typst shares its work among threads, and waits for one to be free: while the whole document
/// is being typeset none is, and the letter just typed would wait for the whole document. Its
/// thread also has the room that deep nesting takes (see `room.rs` of `decker-session`).
fn aside<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    /// The stack of the thread, in bytes.
    const ROOM: usize = 32 * 1024 * 1024;
    static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
    let pool = POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(1).stack_size(ROOM).build().ok());
    match pool {
        Some(pool) => pool.install(work),
        None => work(),
    }
}
