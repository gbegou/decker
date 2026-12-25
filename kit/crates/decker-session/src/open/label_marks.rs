//! Where the labels of a document are on its pages: what **Show labels** writes in the margin.
//!
//! The labels of blocks and of the panels of figures are there, and the entries of the index,
//! which print nothing where they are. The window draws them; they are on no page.

use decker_doc::{Block, BlockKind, Part, Position};
use decker_text::{InlineKind, Text};
use decker_typeset::{Geometry, Spot};
use serde::Serialize;
use ts_rs::TS;

use super::{OpenDocument, Selection};

/// A label, or an entry of the index, and where to write it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct LabelMark {
    /// The label, "fig:tank"; the entry, "tide ▸ spring".
    pub name: String,
    /// Whether it is an entry of the index.
    pub index: bool,
    /// For the label of a panel of a figure, its rank from 0.
    pub panel: Option<usize>,
    /// What to select to change it.
    pub selection: Selection,
    /// The page it is on, from 0.
    pub page: usize,
    /// The top of what it names, in points.
    pub top: f64,
    /// Whether it goes in the right margin: what it names is in the right column.
    pub right: bool,
    /// How wide that margin is, in points.
    pub margin: f64,
}

/// What stands between the entry of an index and its sub-entries.
const UNDER: &str = " \u{25b8} ";

/// The left and the right of what is on a page.
type Edges = (f64, f64);

impl OpenDocument {
    /// The labels on the pages `first` to `last` (both included), from the top. None while the
    /// pages are not typeset.
    pub fn label_marks(&self, first: usize, last: usize) -> Vec<LabelMark> {
        let Some(geometry) = self.view.geometry() else { return Vec::new() };
        let mut found = Vec::new();
        // The edges of what is on each page asked for.
        let mut edges: Vec<Edges> = vec![(f64::MAX, 0.0); (last + 1).saturating_sub(first)];
        for block in self.document.blocks() {
            let boxes = geometry.block(block.id).map(|block| block.boxes.as_slice()).unwrap_or_default();
            for spot in boxes {
                if let Some(edge) = spot.page.checked_sub(first).and_then(|at| edges.get_mut(at)) {
                    *edge = (edge.0.min(spot.left), edge.1.max(spot.right));
                }
            }
            of_block(block, boxes.first(), geometry, &mut found);
        }
        let columns = decker_layout::resolve(&self.document.layout, &self.document.meta.language).page.columns;
        let size = |page: usize| self.view.compiled().and_then(|compiled| compiled.page_size(page));
        let mut marks: Vec<LabelMark> = found
            .into_iter()
            .filter_map(|(mut mark, left_of_it)| {
                let (left, right) = *edges.get(mark.page.checked_sub(first)?)?;
                let (width, _) = size(mark.page)?;
                mark.right = columns > 1 && left_of_it > f64::midpoint(left, right);
                mark.margin = if mark.right { width - right } else { left };
                Some(mark)
            })
            .collect();
        marks.sort_by(|one, other| one.page.cmp(&other.page).then(one.top.total_cmp(&other.top)));
        marks
    }
}

/// A mark, and the left of what it names.
type Found = (LabelMark, f64);

/// Adds the labels of a block, its first box being `spot`, and the entries of the index in it.
fn of_block(block: &Block, spot: Option<&Spot>, geometry: &Geometry, out: &mut Vec<Found>) {
    let whole = |name: &str, panel, spot: &Spot| {
        let selection = Selection::Block(block.id);
        let (page, top) = (spot.page, spot.top);
        let mark =
            LabelMark { name: name.to_string(), index: false, panel, selection, page, top, right: false, margin: 0.0 };
        (mark, spot.left)
    };
    if let (Some(label), Some(spot)) = (&block.attrs.label, spot) {
        out.push(whole(label, None, spot));
    }
    if let (BlockKind::Figure(figure), Some(spot)) = (&block.kind, spot) {
        for (rank, picture) in figure.pictures.iter().enumerate() {
            let Some(label) = &picture.label else { continue };
            // A panel is where its caption is; one without words is where the figure is.
            let caption = geometry.stretch(block.id, &Part::Picture(rank), 0, picture.caption.len());
            out.push(whole(label, Some(rank), caption.first().unwrap_or(spot)));
        }
    }
    for part in block.kind.parts() {
        if let Some(text) = block.kind.text(&part) {
            entries(block, &part, text, geometry, out);
        }
    }
}

/// Adds the entries of the index marked in a text, and in its notes.
fn entries(block: &Block, part: &Part, text: &Text, geometry: &Geometry, out: &mut Vec<Found>) {
    let mut offset = 0;
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Note(note) => {
                let inside = Part::Note { of: Box::new(part.clone()), at: offset };
                entries(block, &inside, &note.content, geometry, out);
            }
            InlineKind::IndexMark(mark) => {
                let at = |offset| Position { block: block.id, part: part.clone(), offset };
                // It prints nothing: it is where the caret would be.
                if let Some(caret) = geometry.caret(&at(offset)) {
                    let selection = Selection::Text { anchor: at(offset), focus: at(offset + 1) };
                    let (name, page, top) = (mark.entry.join(UNDER), caret.page, caret.top);
                    let mark =
                        LabelMark { name, index: true, panel: None, selection, page, top, right: false, margin: 0.0 };
                    out.push((mark, caret.x));
                }
            }
            _ => {}
        }
        offset += inline.len();
    }
}
