//! The points of an exam, added up for each of its editions: in all, and by exercise.

use std::collections::BTreeMap;
use std::ops::Range;

use decker_science::values::{uses, EXERCISE_POINTS};
use decker_text::{InlineKind, Text};

use crate::block::{Block, BlockId, BlockKind};
use crate::edition::hidden_from;
use crate::questions::{end_from, is_exercise, is_question};

/// The points among these blocks that an edition showing the tags `shows` prints, added up; `None` when none says
/// points.
///
/// ```
/// use decker_doc::{format::read, points_among};
///
/// let text = "1. One.\n\n    ::: {.answer points=\"2\"}\n    :::\n\n::: {.exercise only=\"bonus\"}\nTwo.\n\n\
///             ::: {.answer points=\"1.5\"}\n:::\n:::\n";
/// let document = read(text, &Default::default())?;
/// assert_eq!(points_among(document.blocks(), &[]), Some(2.0));
/// assert_eq!(points_among(document.blocks(), &["bonus".into()]), Some(3.5));
/// assert_eq!(points_among(&document.blocks()[..1], &[]), None);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn points_among<'a>(blocks: impl IntoIterator<Item = &'a Block>, shows: &[String]) -> Option<f64> {
    /// Tenths and hundredths added up are not whole for a computer: 0.1 + 0.2 is 0.30000000000000004.
    const PRECISION: f64 = 1e6;
    let blocks: Vec<&Block> = blocks.into_iter().collect();
    let hidden = hidden_from(blocks.iter().copied(), shows);
    let printed = blocks.into_iter().filter(|block| !hidden.contains_key(&block.id) && !block.is_struck());
    let points: Vec<f64> = printed.filter_map(|block| block.kind.answer()?.points).collect();
    (!points.is_empty()).then(|| (points.iter().sum::<f64>() * PRECISION).round() / PRECISION)
}

/// The ranks of the blocks of the exercise that the block at `at` is in; `None` outside any.
///
/// Exams are written in three ways. The exercise is the block of that kind it is in; else the section of the heading
/// above it, "Exercise 1", with its questions; else, in a document without headings, the numbered question.
fn exercise_around(blocks: &[Block], at: usize) -> Option<Range<usize>> {
    let around = |is_start: fn(&Block) -> bool| {
        let start = blocks[..=at].iter().rposition(is_start)?;
        let end = end_from(blocks, start);
        (at < end).then_some(start..end)
    };
    let level = |block: &Block| match &block.kind {
        BlockKind::Heading(heading) if !block.is_struck() => Some(heading.level),
        _ => None,
    };
    let section = || {
        let start = blocks[..=at].iter().rposition(|block| level(block).is_some())?;
        let own = level(&blocks[start])?;
        let next = blocks[start + 1..].iter().position(|block| level(block).is_some_and(|other| other <= own));
        Some(start..next.map_or(blocks.len(), |count| start + 1 + count))
    };
    around(is_exercise).or_else(section).or_else(|| around(is_question))
}

/// The points of the exercise that a block is in, as an edition showing the tags `shows` prints it.
pub fn points_around(blocks: &[Block], block: BlockId, shows: &[String]) -> Option<f64> {
    let at = blocks.iter().position(|one| one.id == block)?;
    points_among(&blocks[exercise_around(blocks, at)?], shows)
}

/// Whether a formula of the block prints the points of its exercise.
fn prints_them(block: &Block) -> bool {
    let is_it = |source: &str| uses(source).iter().any(|used| used.name == EXERCISE_POINTS);
    match &block.kind {
        BlockKind::Equation(equation) => is_it(&equation.source),
        kind => kind.parts().iter().filter_map(|part| kind.text(part)).any(|text| in_text(text, &is_it)),
    }
}

/// Whether a text, or a note in it, has a formula that `is_it`.
fn in_text(text: &Text, is_it: &dyn Fn(&str) -> bool) -> bool {
    text.inlines().iter().any(|inline| match &inline.kind {
        InlineKind::Math(math) => is_it(&math.source),
        InlineKind::Note(note) => in_text(&note.content, is_it),
        _ => false,
    })
}

/// What `val.exercisePoints` is in each block that prints it, in an edition showing the tags `shows`. A block that has
/// no exercise around it, or one without points, is not there.
///
/// ```
/// use decker_doc::{exercise_points, format::read};
///
/// let answer = |points| format!("::: {{.answer points=\"{points}\"}}\n:::\n\n");
/// let text = format!("# One ($val.exercisePoints$)\n\n{}{}# Two ($val.exercisePoints$)\n\n{}", answer(2), answer(1), answer(4));
/// let document = read(&text, &Default::default())?;
/// assert_eq!(exercise_points(document.blocks(), &[]).into_values().collect::<Vec<_>>(), [3.0, 4.0]);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn exercise_points<'a>(blocks: impl IntoIterator<Item = &'a Block>, shows: &[String]) -> BTreeMap<BlockId, f64> {
    let blocks: Vec<&Block> = blocks.into_iter().collect();
    // Few documents are exams, and this is asked at each key.
    if !blocks.iter().any(|block| block.kind.answer().is_some_and(|answer| answer.points.is_some())) {
        return BTreeMap::new();
    }
    let asked: Vec<BlockId> = blocks.iter().filter(|block| prints_them(block)).map(|block| block.id).collect();
    if asked.is_empty() {
        return BTreeMap::new();
    }
    let blocks: Vec<Block> = blocks.into_iter().cloned().collect();
    asked.into_iter().filter_map(|block| Some((block, points_around(&blocks, block, shows)?))).collect()
}
