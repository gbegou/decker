//! What can be undone, after a chapter was replaced under it.
//!
//! A step names blocks by their ids, which the other chapters keep, but also by their ranks
//! ("put this block back at rank 40"). When a chapter of 30 blocks gives way to one of 32, the
//! ranks after it move by two. So the steps are gone through on the document as it was, to know
//! where the chapter was at each of them.

use std::collections::{BTreeSet, HashSet};

use decker_doc::{BlockId, CommentId, Document, Operation, Transaction};

/// A chapter that was replaced.
struct Replaced {
    /// Its file.
    file: String,
    /// The ids of its blocks, in order, as it was.
    ids: Vec<BlockId>,
    /// How many blocks it has now.
    now: usize,
}

/// Goes through steps on the document as it was before chapters were replaced.
pub(super) struct Follower {
    /// The document as it was, with the steps gone through applied.
    then: Document,
    /// The chapters. `None` when one of them was not there, or is not: nothing can be followed.
    chapters: Option<Vec<Replaced>>,
    /// The ids of all their blocks.
    blocks: HashSet<BlockId>,
    /// The comments on them.
    comments: HashSet<CommentId>,
}

/// The ids of the blocks of the chapter in a file.
fn ids_of(document: &Document, file: &str) -> Option<Vec<BlockId>> {
    let chapter = document.chapter_files().into_iter().find(|chapter| chapter.file == file)?;
    Some(document.blocks()[chapter.blocks].iter().map(|block| block.id).collect())
}

impl Follower {
    /// Ready to go through the last step before `before`, which became `after`.
    pub fn new(before: &Document, after: &Document, files: &BTreeSet<String>) -> Follower {
        let replaced = files.iter().map(|file| {
            Some(Replaced { file: file.clone(), ids: ids_of(before, file)?, now: ids_of(after, file)?.len() })
        });
        let chapters: Option<Vec<Replaced>> = replaced.collect();
        let blocks: HashSet<BlockId> =
            chapters.iter().flatten().flat_map(|chapter| chapter.ids.iter().copied()).collect();
        // Their numbers are given anew to those of the chapters read.
        let marked = before.blocks().iter().filter(|block| blocks.contains(&block.id)).flat_map(|block| {
            let texts = block.kind.parts().into_iter().filter_map(|part| block.kind.text(&part));
            texts.flat_map(|text| text.comment_ids().into_iter().map(CommentId)).collect::<Vec<_>>()
        });
        let comments = marked.collect();
        Follower { then: before.clone(), chapters, blocks, comments }
    }

    /// The step as it applies to the document as it is now; `None` when it is about a chapter
    /// that was replaced.
    pub fn follow(&mut self, step: Transaction) -> Option<Transaction> {
        let operations = step.operations.into_iter().map(|operation| self.operation(operation));
        Some(Transaction { operations: operations.collect::<Option<Vec<_>>>()?, name: step.name })
    }

    /// One operation of a step.
    fn operation(&mut self, operation: Operation) -> Option<Operation> {
        let chapters = self.chapters.as_ref()?;
        let (block, comment) = match &operation {
            Operation::ReplaceText { block, .. }
            | Operation::RemoveBlock { block }
            | Operation::MoveBlock { block, .. }
            | Operation::SetKind { block, .. }
            | Operation::SetAttrs { block, .. } => (Some(*block), None),
            Operation::InsertBlock { block, .. } => (Some(block.id), None),
            Operation::PutComment { comment } => (None, Some(comment.id)),
            Operation::RemoveComment { id } => (None, Some(*id)),
            Operation::SetMetadata { .. }
            | Operation::SetLayout { .. }
            | Operation::SetProposals { .. }
            | Operation::SetDifferences { .. } => (None, None),
        };
        if block.is_some_and(|id| self.blocks.contains(&id)) || comment.is_some_and(|id| self.comments.contains(&id)) {
            return None;
        }
        // Only these can move a chapter, or change where it ends.
        let moves = !matches!(operation, Operation::ReplaceText { .. }) && block.is_some();
        self.then.apply(operation.clone()).ok()?;
        if !moves {
            return Some(operation);
        }
        if chapters.iter().any(|chapter| ids_of(&self.then, &chapter.file).as_ref() != Some(&chapter.ids)) {
            return None;
        }
        // The rank of a block that is now at `rank`: that much more for each chapter before it.
        let now = |rank: usize| {
            let before = chapters.iter().filter(|chapter| {
                let start = chapter.ids.first().and_then(|id| self.then.index_of(*id));
                start.is_some_and(|start| start < rank)
            });
            before.fold(rank, |rank, chapter| (rank + chapter.now).saturating_sub(chapter.ids.len()))
        };
        Some(match operation {
            Operation::InsertBlock { index, block } => Operation::InsertBlock { index: now(index), block },
            Operation::MoveBlock { block, to } => Operation::MoveBlock { block, to: now(to) },
            other => other,
        })
    }
}
