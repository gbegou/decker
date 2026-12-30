//! The points of an exam, added up for each of its editions.

use crate::block::Block;
use crate::edition::hidden_from;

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
