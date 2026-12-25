//! Where each block is in the source a person reads.
//!
//! The Source panel marks the text of what has the cursor, and leads to the page from a click in the text. The
//! writer puts texts inside texts (an item in its list, a paragraph in its theorem), so it cannot say at once
//! where a block ends up. The body is written once more with a mark at each end of a block, and the marks,
//! taken out again, give the places. What is exported is written without them.

use std::ops::Range;

use decker_doc::{Block, BlockId};

use super::Writer;

/// The mark where a block starts. Unicode keeps this character, and the next, for what a program does inside
/// itself: no text has them.
const START: char = '\u{fdd0}';
/// The mark where a block ends.
const END: char = '\u{fdd1}';

impl Writer<'_> {
    /// What `write` gives for a block, between marks when the places are asked for. The line breaks at its end
    /// stay after the mark: the writer takes some away, and has to find them.
    pub(super) fn placed(&mut self, block: &Block, write: impl FnOnce(&mut Self) -> String) -> String {
        let Some(before) = self.marked.as_ref().map(Vec::len) else { return write(self) };
        // Before what is inside it, so that the blocks are in the order of the marks.
        self.marked.iter_mut().for_each(|marked| marked.push(block.id));
        let written = write(self);
        if written.is_empty() {
            // What writes nothing has no place.
            self.marked.iter_mut().for_each(|marked| marked.truncate(before));
            return written;
        }
        let text = written.trim_end();
        format!("{START}{text}{END}{}", &written[text.len()..])
    }
}

/// The places in `tex` of the blocks of `marked`, which is its body with marks. None when the text around the
/// marks is not that of `tex`: a place in another text would show the wrong words.
pub(super) fn places(tex: &str, marked: &str, blocks: &[BlockId]) -> Vec<(BlockId, Range<usize>)> {
    let (body, places) = unmarked(marked);
    let before = tex.strip_suffix("\\end{document}\n").and_then(|text| text.strip_suffix(body.as_str()));
    match before {
        Some(before) if places.len() == blocks.len() => {
            let moved = |place: Range<usize>| before.len() + place.start..before.len() + place.end;
            blocks.iter().copied().zip(places.into_iter().map(moved)).collect()
        }
        _ => Vec::new(),
    }
}

/// A text without its marks, and the places they were around, the outer ones first.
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
