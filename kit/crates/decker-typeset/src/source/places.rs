//! Where each block or slide went in the source a person reads.
//!
//! The Source panel marks the text of what has the cursor. The readable source is not written
//! with the regions of what decker typesets (they are taken out by `plain.rs`), so the writer notes
//! where each piece of the outermost content starts. What is inside one piece (the paragraphs of a
//! theorem, the items of a list, the elements of a slide) is found by writing the source once more
//! with a mark at each end of a region, and taking the marks out again.

use std::ops::Range;

use super::content::{Content, Piece};
use super::value::Value;

/// The mark where a region starts. Unicode keeps this character, and the next, for what a program
/// does inside itself: no text has them.
pub(super) const START: char = '\u{fdd0}';
/// The mark where a region ends.
pub(super) const END: char = '\u{fdd1}';

/// A mark as a piece of a content.
pub(super) fn mark(mark: char) -> Piece {
    Piece::Markup(mark.to_string())
}

/// Whether a character is a mark.
pub(super) fn is_mark(c: char) -> bool {
    matches!(c, START | END)
}

/// A block, a whole list or a slide in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its place, in bytes.
    pub range: Range<usize>,
    /// The regions it is made of ([`Piece::Region`]), each with its tag: the block itself, those
    /// inside it, the items of a list, the elements of a slide. All have the whole place when they
    /// cannot be told apart.
    pub regions: Vec<(Range<usize>, usize)>,
}

/// The pieces of the outermost content that a part is made of, and the tags in them.
pub(super) type Pieces = (Range<usize>, Vec<usize>);

/// A source as it is written, with or without marks.
pub(super) struct Source {
    /// The source.
    pub text: String,
    /// The pieces of each part.
    pub pieces: Vec<Pieces>,
    /// Where each piece of the outermost content starts, in bytes.
    pub starts: Vec<usize>,
}

impl Source {
    /// The place of some pieces.
    fn place(&self, pieces: &Range<usize>) -> Range<usize> {
        let at = |piece: usize| self.starts.get(piece).copied().unwrap_or(self.text.len());
        at(pieces.start)..at(pieces.end)
    }
}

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

/// The parts of a source. `marked` is the same one written with marks.
pub(super) fn parts(source: &Source, marked: &Source) -> Vec<Part> {
    let one = |((pieces, tags), (with_marks, _)): (&Pieces, &Pieces)| {
        let whole = source.place(pieces);
        let range = trimmed(&source.text, whole.clone());
        // A mark can change how something is written (a line, a bracket): its places would be of
        // another text.
        let (text, places) = unmarked(&marked.text[marked.place(with_marks)]);
        let regions = if text == source.text[whole.clone()] && places.len() == tags.len() {
            let place = |place: Range<usize>| trimmed(&source.text, whole.start + place.start..whole.start + place.end);
            places.into_iter().map(|one| with_marker(&source.text, place(one))).zip(tags.iter().copied()).collect()
        } else {
            tags.iter().map(|tag| (range.clone(), *tag)).collect()
        };
        Part { range, regions }
    };
    source.pieces.iter().zip(&marked.pieces).map(one).collect()
}

/// A source without its marks, and the places they were around, the outer ones first.
fn unmarked(marked: &str) -> (String, Vec<Range<usize>>) {
    let mut text = String::with_capacity(marked.len());
    let (mut places, mut open) = (Vec::new(), Vec::new());
    for c in marked.chars() {
        match c {
            START => {
                open.push(places.len());
                places.push(text.len()..text.len());
            }
            END => {
                if let Some(place) = open.pop().and_then(|one: usize| places.get_mut(one)) {
                    place.end = text.len();
                }
            }
            c => text.push(c),
        }
    }
    (text, places)
}

/// A place without the spaces at its ends.
fn trimmed(source: &str, range: Range<usize>) -> Range<usize> {
    let text = &source[range.clone()];
    let start = range.start + text.len() - text.trim_start().len();
    start..(start + text.trim().len())
}

/// The place of an item of a list with its marker, which is written around it; any other place as
/// it is.
fn with_marker(source: &str, place: Range<usize>) -> Range<usize> {
    let before = &source[..place.start];
    let line = before.rfind('\n').map_or(0, |end| end + 1);
    let start = line + before[line..].len() - before[line..].trim_start().len();
    if is_item(&before[start..]) {
        start..place.end
    } else {
        place
    }
}

/// Whether what starts a line is the marker of an item of a list and nothing else: `- `, `+ ` or `3. `.
fn is_item(start: &str) -> bool {
    let number = start.trim_start_matches(|c: char| c.is_ascii_digit());
    matches!(start, "- " | "+ ") || (number.len() < start.len() && number == ". ")
}
