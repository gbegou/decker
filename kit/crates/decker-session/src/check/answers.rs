//! The questions of an exam that were given no answer space or no points, while others have some.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{Block, BlockKind, Diagnostic, Place};

use super::Checked;

/// Questions beside each other: the items of a list, or the exercises of the document.
#[derive(Default)]
struct Beside {
    /// Those without what is looked for, by their rank in the document.
    without: Vec<usize>,
    /// Whether some have one.
    has_some: bool,
}

/// Finds the questions without a space. One that needs none says so, with a space whose form is `None`.
pub(super) fn missing(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let blocks = checked.document.blocks();
    for at in without(blocks, |block| block.kind.answer().is_some()) {
        let message = "This question has no answer space, and others beside it have one.";
        let hint = "Insert an answer space. If the question needs none, set its form to None.";
        found.push(Diagnostic::warning("answer.no-space", Place::Block(blocks[at].id), message).with_hint(hint));
    }
}

/// Finds the questions without points: those beside others that have some, and those with an answer space anywhere in
/// a document that gives points.
pub(super) fn without_points(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let gives = |block: &Block| block.kind.answer().is_some_and(|answer| answer.points.is_some());
    if !checked.others.with(checked.document).any(gives) {
        return;
    }
    let blocks = checked.document.blocks();
    let mut ranks = without(blocks, gives);
    for question in checked.document.question_blocks() {
        if question.iter().any(|block| block.kind.answer().is_some()) && !question.iter().any(gives) {
            ranks.extend(checked.document.index_of(question[0].id));
        }
    }
    for at in ranks {
        let message = "This question has no points, and others have some.";
        let hint = "Type its points in the panel of its answer space.";
        found.push(Diagnostic::warning("answer.no-points", Place::Block(blocks[at].id), message).with_hint(hint));
    }
}

/// The ranks of the questions that hold no block that `is_it`, while one beside them does.
fn without(blocks: &[Block], is_it: impl Fn(&Block) -> bool) -> BTreeSet<usize> {
    let mut all: Vec<Beside> = Vec::new();
    // The lists being read, by the depth of their items and the level.
    let mut lists: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut exercises: BTreeMap<&str, usize> = BTreeMap::new();
    for (at, block) in blocks.iter().enumerate() {
        let depth = block.attrs.depth();
        let level = level(block);
        lists.retain(|(deep, low), _| *deep < depth || *deep == depth && level.is_some_and(|level| *low <= level));
        let mut new = || {
            all.push(Beside::default());
            all.len() - 1
        };
        let rank = match (&block.kind, level) {
            (BlockKind::ListItem(item), Some(level)) if item.ordered => {
                *lists.entry((depth, level)).or_insert_with(&mut new)
            }
            (BlockKind::Theorem(theorem), _) if matches!(theorem.kind.as_str(), "exercise" | "problem") => {
                *exercises.entry(&theorem.kind).or_insert_with(&mut new)
            }
            _ => continue,
        };
        if holds(&blocks[at + 1..], (depth, level), &is_it) {
            all[rank].has_some = true;
        } else {
            all[rank].without.push(at);
        }
    }
    all.into_iter().filter(|beside| beside.has_some).flat_map(|beside| beside.without).collect()
}

/// The level of an item of a list.
fn level(block: &Block) -> Option<u8> {
    match &block.kind {
        BlockKind::ListItem(item) => Some(item.level),
        _ => None,
    }
}

/// Whether a question at a depth and a level, or one of its parts, has a block that `is_it`. `after` are the blocks
/// that come after its first line.
fn holds(after: &[Block], (depth, of): (u8, Option<u8>), is_it: impl Fn(&Block) -> bool) -> bool {
    let is_inside = |block: &&Block| {
        block.attrs.depth() > depth || of.is_some() && block.attrs.depth() == depth && level(block) > of
    };
    after.iter().take_while(is_inside).any(is_it)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companions::Companions;
    use crate::others::Others;

    /// The ranks of the questions Problems warns about, for want of a space.
    fn warned(text: &str) -> Vec<usize> {
        told(text, missing)
    }

    /// The ranks of the questions one of the checks finds.
    fn told(text: &str, check: super::super::Check) -> Vec<usize> {
        let document = decker_doc::format::read(text, &Default::default()).expect("a document");
        let companions = Companions::default();
        let checked = Checked { document: &document, others: Others::default(), companions: &companions, folder: None };
        let mut found = Vec::new();
        check(&checked, &mut found);
        let ranks = found.iter().map(|one| match one.place {
            Place::Block(block) => document.index_of(block).expect("a block"),
            _ => panic!("no block"),
        });
        ranks.collect()
    }

    #[test]
    fn a_question_without_a_space_is_told_when_others_beside_it_have_one() {
        let space = "    ::: {.answer}\n    :::\n\n";
        assert_eq!(warned(&format!("1.  One.\n\n{space}2.  Two.\n\nWords.\n\n1.  Alone.\n")), [2]);
        let none = space.replace(".answer", ".answer space=\"none\"");
        assert_eq!(warned(&format!("1.  One.\n\n{space}2.  Two.\n\n{none}")), [] as [usize; 0]);
        assert_eq!(warned("1.  One.\n\n2.  Two.\n"), [] as [usize; 0]);
    }

    #[test]
    fn a_question_whose_parts_have_their_spaces_needs_none() {
        let parts = "    1.  Why?\n\n        ::: {.answer}\n        :::\n\n    2.  How?\n\n";
        assert_eq!(warned(&format!("1.  One.\n\n{parts}2.  Two.\n")), [3, 4]);
    }

    #[test]
    fn a_question_without_points_is_told_when_others_have_some() {
        let with = "    ::: {.answer points=\"2\"}\n    :::\n\n";
        let space = "    ::: {.answer}\n    :::\n\n";
        // The list after the words has an answer space, so it asks something; the last one does not.
        let text = format!("1.  One.\n\n{with}2.  Two.\n\n{space}Words.\n\n1.  A.\n\n{space}Words.\n\n1.  No phone.\n");
        assert_eq!(told(&text, without_points), [2, 5]);
        assert_eq!(told(&text.replace(" points=\"2\"", ""), without_points), [] as [usize; 0]);
    }

    #[test]
    fn an_exercise_is_a_question_too() {
        let with = "::: {.exercise}\nOne.\n\n::: {.answer}\n:::\n:::\n\n";
        assert_eq!(warned(&format!("{with}::: {{.exercise}}\nTwo.\n:::\n")), [2]);
    }
}
