//! Labels one of the two renamed: the references the other wrote meanwhile follow.
//!
//! A label renamed in one copy is renamed in the other and in the base before anything is merged. Then the three say
//! the same, and only what else changed is left to merge.

use crate::block::Block;
use crate::diff::each_text;
use crate::document::Document;
use crate::label::renamed;

/// A label that changed name: the old one and the new one.
pub(super) type Renaming = (String, String);

/// The labels of the base that a copy renamed. `pairs` gives, for each block of the base, its rank in the copy. A
/// name still used in the copy is not one that was replaced.
pub(super) fn renamings(base: &Document, copy: &Document, pairs: &[Option<usize>]) -> Vec<Renaming> {
    let used = copy.labels();
    let of = |(before, now): (&Block, &Block)| {
        let (old, new) = (before.attrs.label.clone()?, now.attrs.label.clone()?);
        (old != new && !used.contains(&old)).then_some((old, new))
    };
    let blocks = base.blocks().iter().zip(pairs);
    blocks.filter_map(|(block, to)| of((block, &copy.blocks()[(*to)?]))).collect()
}

/// Renames labels in a document, and in all that refers to them. A new name that the document gives to something else
/// already is left out.
pub(super) fn rename(document: &mut Document, renamings: &[Renaming]) {
    let used = document.labels();
    for (old, new) in renamings.iter().filter(|(_, new)| !used.contains(new)) {
        for block in document.blocks_mut() {
            if block.attrs.label.as_ref() == Some(old) {
                block.attrs.label = Some(new.clone());
            }
            each_text(&mut block.kind, |_, text| {
                if let Some(changed) = renamed(text, old, new) {
                    *text = changed;
                }
            });
        }
        for text in [&mut document.meta.title, &mut document.meta.summary] {
            if let Some(changed) = renamed(text, old, new) {
                *text = changed;
            }
        }
    }
}
