//! Reading the places of a document typeset by parts: only those of the parts laid out again.
//!
//! After a key one part of a long document is made anew, and the others are the same pages, at
//! most moved by a page. What was read of a part is kept with it, under a fingerprint of what it
//! was read with (which texts it holds, and where they are in its source), and serves until one
//! of the two changes.
//!
//! The result is that of reading all the pages one after the other (`tests/parts.rs` compares
//! them). Two rules keep it so where a text is on the pages of two parts, as the title is in
//! running heads: the first drawing of a letter is the one that counts; and when that is not
//! known (`Conflict`), all the pages are read.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use rayon::prelude::*;

use super::read::{Index, Seen, Starts, Traces};
use super::{BlockGeometry, Spot, TextGeometry};
use crate::engine::Compiled;
use crate::parts::roomy;
use crate::write::Written;

/// What was read of a part, kept with it.
pub(crate) type Kept = Mutex<Option<Arc<Places>>>;

/// A part, as the reading sees it.
pub(crate) struct Piece<'a> {
    /// Its stretch of the source of the document.
    pub(crate) source: Range<usize>,
    /// Its pages, by rank.
    pub(crate) pages: Range<usize>,
    /// What was read of it before.
    pub(crate) kept: &'a Kept,
}

/// The places read on the pages of a part. Texts and blocks are named by their rank among those
/// of the part, which the parts before it do not change.
#[derive(Debug)]
pub(crate) struct Places {
    /// The fingerprint of what they were read with.
    print: u128,
    /// The rank of the first page then.
    first: usize,
    /// The texts found.
    texts: Ranked<Arc<TextGeometry>>,
    /// The boxes of the blocks found.
    blocks: Ranked<Vec<Spot>>,
}

/// A place drawn in two parts, of which it is not known which counts.
struct Conflict;

/// The texts and blocks a part holds.
struct Holds {
    /// The ranks of its texts in the document: those of the title block, which running heads
    /// print, then its own.
    texts: Vec<usize>,
    /// The ranks of its blocks.
    blocks: Range<usize>,
}

/// Reads the pages of a document typeset by parts. `None` when they must be read all together.
pub(super) fn read(
    compiled: &Compiled,
    written: &Written,
    starts: &Starts,
    pieces: &[Piece<'_>],
) -> Option<(Vec<Arc<TextGeometry>>, Vec<BlockGeometry>)> {
    let traces = Traces::of(written);
    let index = Index::new(compiled, &traces, starts);
    let holds = holds(written, pieces);
    let read = |(piece, holds): (&Piece<'_>, &Holds)| of_part(compiled, written, &index, piece, holds);
    let found: Vec<(Arc<Places>, bool)> = roomy(|| pieces.par_iter().zip(&holds).map(read).collect());

    // Formulas and references, by their text and their place in it.
    let atoms: HashSet<(usize, usize)> =
        written.placed.iter().filter(|placed| placed.atom).map(|placed| (placed.text, placed.offset)).collect();
    let mut texts: Vec<Option<Arc<TextGeometry>>> = vec![None; written.texts.len()];
    let mut blocks: Vec<Vec<Spot>> = vec![Vec::new(); written.blocks.len()];
    for ((places, whole), holds) in found.iter().zip(&holds) {
        // Of a part that shows what is another's, the ranks are those of the document.
        let text_of = |rank: usize| if *whole { rank } else { holds.texts[rank] };
        let block_of = |rank: usize| if *whole { rank } else { holds.blocks.start + rank };
        for (rank, text) in &places.texts {
            let rank = text_of(*rank);
            match &mut texts[rank] {
                Some(known) => join(Arc::make_mut(known), text, |at| atoms.contains(&(rank, at))).ok()?,
                empty => *empty = Some(Arc::clone(text)),
            }
        }
        for (rank, boxes) in &places.blocks {
            blocks[block_of(*rank)].extend(boxes);
        }
    }
    let texts =
        texts.into_iter().enumerate().map(|(rank, text)| text.unwrap_or_else(|| Arc::new(blank(written, rank))));
    let blocks = written.blocks.iter().zip(blocks).filter(|(_, boxes)| !boxes.is_empty());
    let blocks = blocks.map(|((_, id), boxes)| BlockGeometry { id: *id, boxes });
    Some((texts.collect(), blocks.collect()))
}

/// The places of a part: those kept when they still hold, else read again. `true` when it shows a
/// text or a block of another part (the notes at the end): its places are then under the ranks of
/// the document, and not kept.
fn of_part(
    compiled: &Compiled,
    written: &Written,
    index: &Index<'_>,
    piece: &Piece<'_>,
    holds: &Holds,
) -> (Arc<Places>, bool) {
    let print = print(written, piece, holds);
    let first = piece.pages.start;
    let mut kept = piece.kept.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(places) = kept.as_ref().filter(|places| places.print == print) {
        let places = if places.first == first { Arc::clone(places) } else { Arc::new(places.moved(first)) };
        *kept = Some(Arc::clone(&places));
        return (places, false);
    }
    let seen = index.pages(compiled, piece.pages.clone());
    let own: HashMap<usize, usize> = holds.texts.iter().enumerate().map(|(rank, text)| (*text, rank)).collect();
    let (texts, blocks) = found(written, seen);
    let theirs = texts.iter().any(|(text, _)| !own.contains_key(text))
        || blocks.iter().any(|(block, _)| !holds.blocks.contains(block));
    if theirs {
        *kept = None;
        return (Arc::new(Places { print, first, texts, blocks }), true);
    }
    let texts = texts.into_iter().map(|(text, places)| (own[&text], places)).collect();
    let blocks = blocks.into_iter().map(|(block, boxes)| (block - holds.blocks.start, boxes)).collect();
    let places = Arc::new(Places { print, first, texts, blocks });
    *kept = Some(Arc::clone(&places));
    (places, false)
}

/// Things, each with its rank.
type Ranked<T> = Vec<(usize, T)>;

/// The texts and the boxes seen on some pages, by their ranks in the document.
fn found(written: &Written, seen: Seen) -> (Ranked<Arc<TextGeometry>>, Ranked<Vec<Spot>>) {
    let mut texts = Vec::new();
    for (rank, (spots, anchor)) in seen.spots.into_iter().zip(seen.anchors).enumerate() {
        if !spots.is_empty() || anchor.is_some() {
            let blank = blank(written, rank);
            let spots = if spots.is_empty() { blank.spots } else { spots };
            texts.push((rank, Arc::new(TextGeometry { spots, anchor, ..blank })));
        }
    }
    (texts, seen.boxes.into_iter().enumerate().filter(|(_, boxes)| !boxes.is_empty()).collect())
}

/// A text of which nothing is drawn.
fn blank(written: &Written, rank: usize) -> TextGeometry {
    let text = &written.texts[rank];
    TextGeometry { block: text.block, part: text.part.clone(), spots: vec![None; text.len], anchor: None }
}

/// Puts what a later part shows of a text into what is known of it. Of a letter the first drawing
/// counts; of an atom, the box takes all of them, which cannot be told apart here.
fn join(known: &mut TextGeometry, more: &TextGeometry, is_atom: impl Fn(usize) -> bool) -> Result<(), Conflict> {
    for (at, (slot, spot)) in known.spots.iter_mut().zip(&more.spots).enumerate() {
        if slot.is_none() {
            *slot = *spot;
        } else if spot.is_some() && is_atom(at) {
            return Err(Conflict);
        }
    }
    known.anchor = more.anchor.or(known.anchor);
    Ok(())
}

/// What each part holds.
fn holds(written: &Written, pieces: &[Piece<'_>]) -> Vec<Holds> {
    let first_block = |piece: &Piece<'_>| written.blocks.partition_point(|(range, _)| range.start < piece.source.start);
    let part_at = |at: usize| pieces.partition_point(|piece| piece.source.start <= at).saturating_sub(1);
    let of_block: HashMap<_, _> = written.blocks.iter().map(|(range, id)| (*id, part_at(range.start))).collect();
    let ends = pieces.iter().skip(1).map(first_block).chain([written.blocks.len()]);
    let mut held: Vec<Holds> = pieces
        .iter()
        .zip(ends)
        .map(|(piece, end)| Holds { texts: Vec::new(), blocks: first_block(piece)..end })
        .collect();
    for (rank, text) in written.texts.iter().enumerate() {
        match of_block.get(&text.block) {
            Some(part) => held[*part].texts.push(rank),
            // Of the title block: at the start of the source, which every part has.
            None => held.iter_mut().for_each(|holds| holds.texts.push(rank)),
        }
    }
    held
}

/// The fingerprint of what a part is read with, besides its pages: its texts, its blocks, and
/// where the characters of the texts are in its source.
fn print(written: &Written, piece: &Piece<'_>, holds: &Holds) -> u128 {
    let from = piece.source.start;
    let texts: Vec<_> = holds.texts.iter().map(|rank| &written.texts[*rank]).collect();
    let texts: Vec<_> = texts.iter().map(|text| (&text.name, text.len, text.block.0, &text.part)).collect();
    let blocks: Vec<_> = written.blocks[holds.blocks.clone()]
        .iter()
        .map(|(range, id)| (range.start - from, range.len(), id.0))
        .collect();
    let ranks: HashMap<usize, usize> = holds.texts.iter().enumerate().map(|(rank, text)| (*text, rank)).collect();
    let placed = |stretch: Range<usize>| {
        let from = stretch.start;
        let first = written.placed.partition_point(|placed| placed.source.start < from);
        let of_part = written.placed[first..].iter().take_while(move |placed| placed.source.start < stretch.end);
        of_part
            .map(|placed| {
                let source = (placed.source.start - from, placed.source.len());
                (ranks.get(&placed.text), source, placed.offset, placed.chars, placed.atom)
            })
            .collect::<Vec<_>>()
    };
    let (start, own) = (placed(0..written.start), placed(piece.source.clone()));
    typst::utils::hash128(&(texts, blocks, start, own))
}

impl Places {
    /// The same places when the part starts at another page.
    fn moved(&self, first: usize) -> Places {
        let on = |spot: &Spot| Spot { page: spot.page - self.first + first, ..*spot };
        let text = |text: &TextGeometry| TextGeometry {
            block: text.block,
            part: text.part.clone(),
            spots: text.spots.iter().map(|spot| spot.as_ref().map(on)).collect(),
            anchor: text.anchor.as_ref().map(on),
        };
        Places {
            print: self.print,
            first,
            texts: self.texts.iter().map(|(rank, places)| (*rank, Arc::new(text(places)))).collect(),
            blocks: self.blocks.iter().map(|(rank, boxes)| (*rank, boxes.iter().map(on).collect())).collect(),
        }
    }
}
