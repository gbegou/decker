//! The echo of a key: what changed, shown on the pages before they are typeset again.
//!
//! Typesetting a long document takes longer than the time between two keys. A letter must be
//! on the screen at once all the same, so the work is done twice:
//!
//! 1. **The echo** ([`Ground::echo`]) takes a few milliseconds whatever the length of the
//!    document. The paragraph typed in is typeset alone, exactly as the document would (same
//!    fonts, same width, same line breaks), and put on the page where it was; what is under it
//!    on the page moves up or down.
//! 2. **The whole** is typeset as before, a moment later, on another thread. It settles what an
//!    echo leaves: a line that must go to the next page, the numbers of the formulas after a
//!    new one, the table of contents.
//!
//! An echo is always made from pages typeset whole (the [`Ground`]) and the document as it is
//! now, never from another echo: mistakes do not add up, and any number of keys can wait.
//!
//! When what changed cannot be shown this way (the layout, a page break, the text of a note), there is
//! no echo and the person waits for the whole. The echo is only ever a drawing on the screen:
//! what is exported or printed comes from the whole.
//!
//! # Where to start reading
//!
//! - `changed.rs`: which blocks changed, and whether they can be shown alone;
//! - `apart.rs`: typesetting them alone (`write/alone.rs` writes them);
//! - `leaves.rs`: what is drawn on a page and where it comes from;
//! - `place.rs`: putting the blocks back on the pages.

mod apart;
mod changed;
mod leaves;
mod place;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use decker_doc::{BlockId, Document, Letters, Part};
use decker_layout::{resolve, ResolvedLayout};
use serde::Serialize;
use ts_rs::TS;
use typst::layout::{Frame, FrameItem};

use crate::engine::Engine;
use crate::files::Files;
use crate::geometry::{read_pages, BlockGeometry, Geometry, Spot, Starts, TextGeometry, Traces};
use crate::typeset::Typeset;
use crate::write::{referable_labels, AllPrinted, Counted, Options, Printed, ATOM_LABEL};
use apart::{typeset_apart, Apart, Asked};
use changed::{can_stand_alone, changed, layout_allows, notes, Changed};
use leaves::{leaves, Origins};
pub(crate) use place::Landing;
use place::{drawn, landings, Column, OldPage};

/// A part of the picture of a page, and how far down it goes. Lengths are in points, from the
/// top left corner of the page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PagePiece {
    /// Its left edge.
    pub left: f64,
    /// Its top edge, in the picture.
    pub top: f64,
    /// Its right edge.
    pub right: f64,
    /// Its bottom edge.
    pub bottom: f64,
    /// How far down it is drawn from where it is in the picture; negative for up.
    pub down: f64,
}

/// A picture put on a page in the place of what was there.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct PageStrip {
    /// Where its left edge goes on the page.
    pub left: f64,
    /// Where its top edge goes.
    pub top: f64,
    /// How wide it is, in points of the page.
    pub width: f64,
    /// How high it is, in points of the page.
    pub height: f64,
    /// The picture, as SVG, with nothing behind the letters.
    pub svg: String,
}

/// How to draw a page after a key: the pieces of its picture as last sent, and strips over
/// them.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct EchoPage {
    /// The rank of the page, from 0.
    pub index: usize,
    /// What is kept of its picture. What no piece covers is not drawn.
    pub pieces: Vec<PagePiece>,
    /// What is drawn over it.
    pub strips: Vec<PageStrip>,
}

/// What an echo shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Echo {
    /// The pages that differ from the ground, and how to draw them.
    pub pages: Vec<EchoPage>,
    /// Where every letter is on the pages so drawn.
    pub geometry: Geometry,
}

/// Pages typeset whole, with what an echo needs to know of them.
#[derive(Debug)]
pub struct Ground {
    /// The pages.
    typeset: Typeset,
    /// The document they show.
    document: Document,
    /// Where everything is on them.
    geometry: Geometry,
    /// Where the nodes of the source start.
    starts: Starts,
    /// Where each block starts in the source.
    blocks: HashMap<BlockId, usize>,
    /// What each reference and citation printed.
    printed: AllPrinted,
    /// The labels that can be referred to.
    labels: BTreeSet<String>,
    /// The formulas Typst refused.
    refused: BTreeMap<String, String>,
    /// The blocks last echoed, as they were on these pages and as last echoed: the next key is
    /// nearly always in the same ones.
    last: Mutex<Option<Last>>,
}

/// See [`Ground::last`].
#[derive(Debug)]
struct Last {
    /// Which blocks, and what stood for them.
    changed: std::ops::Range<usize>,
    /// What is numbered before them, which the changes leave as it was.
    counted: Arc<Counted>,
    /// How they were.
    old: Arc<Apart>,
    /// How they are.
    new: Arc<Apart>,
}

impl Ground {
    /// Reads what an echo needs from pages just typeset.
    pub fn new(typeset: Typeset, document: Document) -> Ground {
        let starts = typeset.compiled.starts();
        let geometry = Geometry::read_with(&typeset.compiled, &typeset.written, &starts);
        let written = &typeset.written;
        let mut frames = HashMap::new();
        for page in &typeset.compiled.document.pages {
            atoms(&page.frame, &mut frames);
        }
        let mut printed = AllPrinted::new();
        for atom in written.placed.iter().filter(|placed| placed.atom) {
            let name = &written.texts[atom.text].name;
            let label = format!("{ATOM_LABEL}{name}-{}", atom.offset);
            let Some(frame) = frames.remove(&label) else { continue };
            let words = (0..).map_while(|rank| frames.remove(&format!("{label}.{rank}"))).collect();
            // The source of the atom without the label of its box, which is its own.
            let source = written.source.get(atom.source.clone()).unwrap_or_default();
            let source = source.rfind('<').map_or(source, |end| &source[..end]);
            let here = Origins { starts: &starts, inside: atom.source.clone(), blocks: &HashMap::new() };
            let traced = leaves(&frame, &here).iter().any(|leaf| leaf.from == leaves::From::Inside);
            let one = Printed { at: (name.clone(), atom.offset), frame, words, traced };
            printed.entry(source.to_string()).or_default().push(one);
        }
        let wrong = written.texts.iter().flat_map(|text| &text.wrong);
        let refused = wrong.map(|wrong| (wrong.source.trim().to_string(), wrong.message.clone())).collect();
        Ground {
            blocks: written.blocks.iter().map(|(range, id)| (*id, range.start)).collect(),
            labels: referable_labels(&document, &Letters::of(document.blocks(), &document.meta), &typeset.failed),
            geometry,
            starts,
            printed,
            refused,
            typeset,
            document,
            last: Mutex::new(None),
        }
    }

    /// The pages.
    pub fn typeset(&self) -> &Typeset {
        &self.typeset
    }

    /// The document they show.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Where everything is on them.
    pub fn geometry(&self) -> &Geometry {
        &self.geometry
    }

    /// Shows on these pages what changed since in the document. `None` when it cannot be shown
    /// without typesetting the whole; an echo without pages when nothing changed.
    ///
    /// ```
    /// use decker_typeset::{typeset, Engine, Files, Ground, Options};
    ///
    /// let read = |text: &str| decker_doc::format::read(text, &Default::default()).unwrap();
    /// let (engine, files, options) = (Engine::new(), Files::none(), Options::default());
    /// let before = read("One.\n\nTwo.\n");
    /// let ground = Ground::new(typeset(&engine, &before, &files, &options)?, before);
    ///
    /// let echo = ground.echo(&engine, &read("One.\n\nTwo words.\n"), &files, &options).unwrap();
    /// assert_eq!(echo.pages.len(), 1);
    /// assert!(echo.pages[0].strips[0].svg.starts_with("<svg"));
    /// # Ok::<(), decker_typeset::CompileError>(())
    /// ```
    pub fn echo(&self, engine: &Engine, now: &Document, files: &Files, options: &Options) -> Option<Echo> {
        let (shown, spoken) = (self.document.with_section_languages(), now.with_section_languages());
        let (shown, now) = (shown.as_ref(), spoken.as_ref());
        // Chapters typeset apart have numbers that Typst counts.
        let counted;
        let options = if options.held.is_some() && self.typeset.compiled.is_by_parts() {
            counted = Options { held: None, ..options.clone() };
            &counted
        } else {
            options
        };
        // A template of the document's own may do anything with its body.
        let layout = resolve(&now.layout, &now.meta.language);
        if options.template.is_some() || !layout_allows(&layout) {
            return None;
        }
        let Some(changed) = changed(shown, now) else {
            let same = shown.meta == now.meta && shown.layout == now.layout;
            return same.then(|| Echo { pages: Vec::new(), geometry: self.geometry.clone() });
        };
        let (was, is) = (&shown.blocks()[changed.old.clone()], &now.blocks()[changed.new.clone()]);
        if !can_stand_alone(was, &layout) || !can_stand_alone(is, &layout) || notes(was) != notes(is) {
            return None;
        }
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let known = last.take().filter(|last| last.changed == changed.old);
        let counted = known.as_ref().map(|last| Arc::clone(&last.counted));
        let counted = counted.unwrap_or_else(|| {
            Arc::new({
                let before = &shown.blocks()[..changed.old.start];
                match &options.alone {
                    Some(alone) => alone.counted().clone().and(before, alone.numbers(), &layout),
                    None => Counted::default().and(before, &decker_doc::numbers(shown, &layout), &layout),
                }
            })
        });
        let asked =
            |document| Asked { engine, ground: self, document, layout: &layout, counted: &counted, files, options };
        let (old, before) = match known {
            Some(last) => (last.old, last.new),
            None => {
                let old = Arc::new(typeset_apart(&asked(shown), &changed.old, None)?);
                (Arc::clone(&old), old)
            }
        };
        let new = typeset_apart(&asked(now), &changed.new, Some(&before));
        let kept = new.map_or_else(|| Arc::clone(&before), Arc::new);
        let refused = Arc::ptr_eq(&kept, &before);
        let (range, counted) = (changed.old.clone(), Arc::clone(&counted));
        *last = Some(Last { changed: range, counted, old: Arc::clone(&old), new: Arc::clone(&kept) });
        if refused {
            return None;
        }
        let pages = self.pages_of(was, &layout);
        let landings = landings(&pages, &old, &kept)?;
        let geometry = self.moved(&changed, &landings, &kept);
        Some(Echo { pages: drawn(&pages, &landings, &kept), geometry })
    }

    /// The pages some blocks are on, with what is drawn on them.
    fn pages_of(&self, blocks: &[decker_doc::Block], layout: &ResolvedLayout) -> Vec<OldPage> {
        let written = &self.typeset.written.blocks;
        let ids: BTreeSet<BlockId> = blocks.iter().map(|block| block.id).collect();
        let ranges = || written.iter().filter(|(_, id)| ids.contains(id)).map(|(range, _)| range);
        let start = ranges().map(|range| range.start).min().unwrap_or(0);
        let end = ranges().map(|range| range.end).max().unwrap_or(0);
        let origins = Origins { starts: &self.starts, inside: start..end, blocks: &self.blocks };
        let boxes = ids.iter().filter_map(|id| self.geometry.block(*id)).flat_map(|block| &block.boxes);
        let pages: BTreeSet<usize> = boxes.map(|spot| spot.page).collect();
        let frames = pages
            .into_iter()
            .filter_map(|index| Some((index, &self.typeset.compiled.document.pages.get(index)?.frame)));
        frames
            .map(|(index, frame)| OldPage {
                index,
                height: frame.height().to_pt(),
                foot: frame.height().to_pt() - layout.page.bottom,
                columns: columns(layout, index, frame.width().to_pt()),
                leaves: leaves(frame, &origins),
            })
            .collect()
    }

    /// Where everything is once the blocks have landed.
    fn moved(&self, changed: &Changed, landings: &[Landing], new: &Apart) -> Geometry {
        let land = |spot: &Spot| landings.iter().find_map(|landing| landing.land(spot));
        let traces = Traces::of(&new.written);
        let found = read_pages(&new.compiled, &traces, 0..1, &new.starts);
        let old_ids: BTreeSet<BlockId> =
            self.document.blocks()[changed.old.clone()].iter().map(|block| block.id).collect();
        // The notes are where they were, in the same order; the places of their marks moved.
        let is_note = |part: &Part| matches!(part, Part::Note { .. });
        let was = self.geometry.texts();
        let mut notes = was.iter().filter(|text| old_ids.contains(&text.block) && is_note(&text.part));
        let mut inside = Vec::new();
        for ((text, mut spots), anchor) in new.written.texts.iter().zip(found.spots).zip(found.anchors) {
            for (at, spot) in spots.iter_mut().enumerate() {
                if let Some(spot) = spot {
                    new.widen(&text.name, at, spot);
                }
            }
            let (block, part) = (text.block, text.part.clone());
            let note = if is_note(&part) { notes.next() } else { None };
            inside.push(Arc::new(match note {
                Some(note) => TextGeometry { block, part, ..TextGeometry::clone(note) },
                None => TextGeometry {
                    block,
                    part,
                    spots: spots.iter().map(|spot| spot.as_ref().and_then(land)).collect(),
                    anchor: anchor.as_ref().and_then(land),
                },
            }));
        }
        let boxes = new.written.blocks.iter().zip(found.boxes).map(|((_, id), boxes)| {
            let mut landed: Vec<Spot> = Vec::new();
            for spot in boxes.iter().flat_map(|whole| landings.iter().filter_map(|landing| landing.part(whole))) {
                landed.push(spot);
            }
            BlockGeometry { id: *id, boxes: landed }
        });
        self.geometry.patched(
            &old_ids,
            inside,
            boxes.filter(|block| !block.boxes.is_empty()).collect(),
            landings.last(),
        )
    }
}

/// The columns of a page: the bands it is cut in, from edge to edge.
fn columns(layout: &ResolvedLayout, index: usize, width: f64) -> Vec<Column> {
    let page = &layout.page;
    // Two-sided, the margins change sides on even pages (rank 1, 3…).
    let left = if page.two_sided && index % 2 == 1 { page.right } else { page.left };
    let mut out = Vec::new();
    let mut start = 0.0;
    let mut end = left;
    for rank in 0..page.columns {
        end += page.column_width;
        let right = if rank + 1 == page.columns { width } else { end + page.gutter / 2.0 };
        out.push(Column { left: start, right });
        start = right;
        end += page.gutter;
    }
    out
}

/// Notes what is in each labeled box of an atom.
fn atoms(frame: &Frame, out: &mut HashMap<String, Frame>) {
    for (_, item) in frame.items() {
        if let FrameItem::Group(group) = item {
            let label = group.label.map(|label| label.resolve());
            match label.as_ref().filter(|label| label.as_str().starts_with(ATOM_LABEL)) {
                Some(label) => {
                    out.insert(label.to_string(), group.frame.clone());
                }
                None => atoms(&group.frame, out),
            }
        }
    }
}

#[cfg(test)]
mod tests;
