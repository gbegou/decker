//! The editions as a window shows them: the tags of the selected blocks, and where on the pages is what an edition
//! leaves out.

use decker_doc::edit::EditError;
use std::collections::BTreeSet;

use decker_doc::{Block, BlockAttrs, BlockId, Edition};
use decker_typeset::Spot;

use super::input::NotCopied;
use super::{OpenDocument, Selection};

impl OpenDocument {
    /// The editions a file can be made in: see [`decker_doc::Document::editions`].
    pub fn editions(&self) -> Vec<Edition> {
        self.document.editions_among(self.others().with(&self.document))
    }

    /// The blocks that an edition leaves out; none for one that the document has not.
    fn left_out_of(&self, edition: &str) -> BTreeSet<BlockId> {
        if edition == decker_doc::EVERYTHING {
            return BTreeSet::new();
        }
        let edition = self.editions().into_iter().find(|one| one.id == edition);
        edition.map(|edition| self.document.not_printed(&edition)).unwrap_or_default()
    }

    /// Takes out of copied blocks those that the edition viewed dims, and says how many parts that is: a block and
    /// those in it are one. When all of them are dimmed they stay: the person chose nothing else.
    pub(super) fn without_dimmed(&self, blocks: Vec<Block>, viewed: Option<&str>) -> (Vec<Block>, NotCopied) {
        let hidden = viewed.map(|edition| self.left_out_of(edition)).unwrap_or_default();
        if blocks.iter().all(|block| hidden.contains(&block.id)) {
            let is_dimmed = !blocks.is_empty();
            return (blocks, NotCopied { is_dimmed, parts: 0 });
        }
        // What holds a block that stays, stays too: a question whose words only are left out.
        let stays: Vec<bool> = (0..blocks.len())
            .map(|at| blocks[at..decker_doc::group_end(&blocks, at)].iter().any(|block| !hidden.contains(&block.id)))
            .collect();
        let mut parts = 0;
        let mut open: Option<u8> = None;
        for (block, stays) in blocks.iter().zip(&stays) {
            let depth = block.attrs.depth();
            let starts = !stays && open.is_none_or(|open| depth <= open);
            if starts || *stays {
                open = (!stays).then_some(depth);
            }
            parts += usize::from(starts);
        }
        let kept = blocks.into_iter().zip(stays).filter_map(|(block, stays)| stays.then_some(block)).collect();
        (kept, NotCopied { is_dimmed: false, parts })
    }

    /// Where on the pages `first` to `last` (both included) is what an edition leaves out, to dim it. Nothing for an
    /// edition the document has not, or while the pages are not typeset.
    pub fn hidden_spots(&self, edition: &str, first: usize, last: usize) -> Vec<Spot> {
        let Some(geometry) = self.view.geometry() else { return Vec::new() };
        let hidden = self.left_out_of(edition);
        let boxes = hidden.into_iter().filter_map(|block| geometry.block(block)).flat_map(|block| &block.boxes);
        let columns = decker_layout::resolve(&self.document.layout, &self.document.meta.language).page.columns;
        let across = |spot: &Spot| {
            let (width, _) = self.view.compiled()?.page_size(spot.page)?;
            // The bullet, the number of a formula and the word "Solution" are beside the boxes: the line is dimmed
            // from side to side, in its column.
            let middle = width / 2.0;
            let is_wide = columns < 2 || (spot.left < middle && spot.right > middle);
            let (left, right) = match spot.left < middle {
                _ if is_wide => (0.0, width),
                true => (0.0, middle),
                false => (middle, width),
            };
            Some(Spot { left, right, ..*spot })
        };
        boxes.filter(|spot| (first..=last).contains(&spot.page)).filter_map(across).collect()
    }

    /// The blocks the selection touches.
    fn blocks_selected(&self) -> &[Block] {
        let (from, to) = match &self.selection {
            Selection::Nothing => return &[],
            Selection::Block(block) => (*block, *block),
            Selection::Text { anchor, focus } => {
                let (from, to) = self.ordered(anchor, focus);
                (from.block, to.block)
            }
        };
        let ends = (self.document.index_of(from), self.document.index_of(to));
        let (Some(from), Some(to)) = ends else { return &[] };
        self.document.blocks().get(from..=to).unwrap_or_default()
    }

    /// The tags of the selected blocks, `None` when they have not the same.
    pub(super) fn tags_here(&self) -> Option<BlockAttrs> {
        let blocks = self.blocks_selected();
        let Some(first) = blocks.first() else { return Some(BlockAttrs::default()) };
        blocks.iter().all(|block| block.attrs.has_tags_of(&first.attrs)).then(|| first.attrs.tags_alone())
    }

    /// Gives the selected blocks these tags.
    pub(super) fn set_only_here(&mut self, only: Vec<String>) -> Result<bool, EditError> {
        let blocks: Vec<_> = self.blocks_selected().iter().map(|block| block.id).collect();
        if blocks.is_empty() || self.tags_here().is_some_and(|tags| tags.only == only) {
            return Ok(false);
        }
        self.command(decker_doc::edit::Command::SetOnly { blocks, only })?;
        Ok(true)
    }
}
