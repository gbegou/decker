//! The editions as a window shows them: the tags of the selected blocks, and where on the pages is what an edition
//! leaves out.

use decker_doc::edit::EditError;
use decker_doc::{left_out, Block, Edition};
use decker_typeset::Spot;

use super::{OpenDocument, Selection};

impl OpenDocument {
    /// The editions a file can be made in: see [`decker_doc::Document::editions`].
    pub fn editions(&self) -> Vec<Edition> {
        self.document.editions_among(self.others().with(&self.document))
    }

    /// Where on the pages `first` to `last` (both included) is what an edition leaves out, to dim it. Nothing for an
    /// edition the document has not, or while the pages are not typeset.
    pub fn left_out_spots(&self, edition: &str, first: usize, last: usize) -> Vec<Spot> {
        let Some(geometry) = self.view.geometry() else { return Vec::new() };
        let editions = self.editions();
        let Some(edition) = editions.iter().find(|one| one.id == edition) else { return Vec::new() };
        if edition.id == decker_doc::EVERYTHING {
            return Vec::new();
        }
        let hidden = left_out(self.document.blocks(), &edition.shows);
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
    pub(super) fn only_here(&self) -> Option<Vec<String>> {
        let blocks = self.blocks_selected();
        let first = blocks.first().map(|block| &block.attrs.only);
        let is_same = blocks.iter().all(|block| Some(&block.attrs.only) == first);
        is_same.then(|| first.cloned().unwrap_or_default())
    }

    /// Gives the selected blocks these tags.
    pub(super) fn set_only_here(&mut self, only: Vec<String>) -> Result<bool, EditError> {
        let blocks: Vec<_> = self.blocks_selected().iter().map(|block| block.id).collect();
        if blocks.is_empty() || self.only_here().as_ref() == Some(&only) {
            return Ok(false);
        }
        self.command(decker_doc::edit::Command::SetOnly { blocks, only })?;
        Ok(true)
    }
}
