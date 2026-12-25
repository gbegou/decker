//! Where each block or slide went in the source a person reads.
//!
//! The Source panel marks the text of what has the cursor. The readable source is not written
//! with the regions of what decker typesets (they are taken out by `plain.rs`), so the writer notes
//! where each piece of the outermost content starts. What is inside one piece (the items of a
//! list, the elements of a slide) is found by the line each starts with.

use std::ops::Range;

use super::content::{Content, Piece};
use super::value::Value;

/// How the line of an element of a slide starts.
const ELEMENT: &str = "#slides.element(";

/// A block, a whole list or a slide in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its place, in bytes.
    pub range: Range<usize>,
    /// The regions it is made of ([`Piece::Region`]), each with its tag: the block itself, the
    /// items of a list, the elements of a slide. All have the whole place when they cannot be
    /// told apart.
    pub regions: Vec<(Range<usize>, usize)>,
}

/// The pieces of the outermost content that a part is made of, and the tags in them.
pub(super) type Pieces = (Range<usize>, Vec<usize>);

/// The tags of the regions in a piece, the outer ones first; `None` for a piece that is neither
/// a region nor a slide.
pub(super) fn tags(piece: &Piece) -> Option<Vec<usize>> {
    let slide = matches!(piece, Piece::Value(Value::Call(call)) if call.function == "slides.slide");
    let mut tags = Vec::new();
    let one = Content { pieces: vec![piece.clone()] };
    one.visit(&mut |piece| {
        if let Piece::Region { tag, .. } = piece {
            tags.push(*tag);
        }
    });
    (slide || !tags.is_empty()).then_some(tags)
}

/// The parts of a source. `starts` is where each piece of the outermost content starts in it.
pub(super) fn parts(source: &str, pieces: Vec<Pieces>, starts: &[usize]) -> Vec<Part> {
    let at = |piece: usize| starts.get(piece).copied().unwrap_or(source.len());
    let one = |(pieces, tags): Pieces| {
        let range = trimmed(source, at(pieces.start)..at(pieces.end));
        let places = if tags.len() == 1 { None } else { split(source, &range, tags.len()) };
        let places = places.unwrap_or_else(|| vec![range.clone(); tags.len()]);
        Part { range, regions: places.into_iter().zip(tags).collect() }
    };
    pieces.into_iter().map(one).collect()
}

/// A place without the spaces at its ends.
fn trimmed(source: &str, range: Range<usize>) -> Range<usize> {
    let text = &source[range.clone()];
    let start = range.start + text.len() - text.trim_start().len();
    start..(start + text.trim().len())
}

/// The places of the elements of a slide, or of the items of a list: each goes from its line to that
/// of the next. `None` when there are not as many as wanted.
fn split(source: &str, range: &Range<usize>, wanted: usize) -> Option<Vec<Range<usize>>> {
    let lines = |starts: &dyn Fn(&str) -> bool| {
        let mut at = range.start;
        let mut found = Vec::new();
        for line in source[range.clone()].split_inclusive('\n') {
            if starts(line.trim_start()) {
                found.push(at);
            }
            at += line.len();
        }
        found
    };
    let mut starts = lines(&|line| line.starts_with(ELEMENT));
    if starts.is_empty() {
        starts = lines(&is_item);
    }
    let ends = starts.iter().skip(1).copied().chain([range.end]);
    let places = starts.iter().copied().zip(ends).map(|(start, end)| trimmed(source, start..end)).collect();
    (starts.len() == wanted).then_some(places)
}

/// Whether a line starts an item of a list: `- `, `+ ` or `3. `.
fn is_item(line: &str) -> bool {
    let number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    line.starts_with("- ") || line.starts_with("+ ") || (number.len() < line.len() && number.starts_with(". "))
}
