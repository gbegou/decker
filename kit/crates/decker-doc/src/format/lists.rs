//! List items, written and read.
//!
//! An item is a line that starts with `-` (or a number and a full stop), indented by four
//! spaces for each level of nesting. The blocks that continue an item follow it, indented
//! four spaces more than its sign:
//!
//! ```text
//! 1. Weigh the sample.
//!     - on the small scale
//!
//!     $$ m = rho V $$
//!
//! 2. Heat it.
//! ```

use crate::block::{Block, BlockKind, ListItem};

use super::blocks::{item_draft, read_blocks, text_lines, write_blocks, Draft, Reader};
use super::scan;
use super::syntax::indent;

/// The spaces of one level of nesting.
const STEP: usize = 4;

/// The numbers of the numbered items met so far, one per level of nesting: what tells
/// which number an item takes, and whether a number written in the file is the one
/// expected.
#[derive(Default)]
pub(super) struct Numbers {
    /// For each level, the number of the last numbered item of the list being read or
    /// written there; `None` when the list at that level is not numbered.
    last: Vec<Option<u32>>,
}

impl Numbers {
    /// Forgets the lists: a block that is not an item ends them.
    pub fn clear(&mut self) {
        self.last.clear();
    }

    /// The number an item would take by following the item before it, and notes that the
    /// item is there.
    fn expected(&mut self, level: u8, ordered: bool) -> u32 {
        let level = usize::from(level);
        // The lists nested deeper than this item are over.
        self.last.resize(level + 1, None);
        let number = self.last[level].map_or(1, |last| last.saturating_add(1));
        self.last[level] = ordered.then_some(number);
        number
    }

    /// Records the number an item really has.
    fn set(&mut self, level: u8, number: u32) {
        self.last[usize::from(level)] = Some(number);
    }

    /// The number to write for a block: 0 for all but numbered items.
    pub fn next(&mut self, kind: &BlockKind) -> u32 {
        let BlockKind::ListItem(item) = kind else {
            self.clear();
            return 0;
        };
        let expected = self.expected(item.level, item.ordered);
        match item.start {
            Some(start) if item.ordered => {
                self.set(item.level, start);
                start
            }
            _ => expected,
        }
    }

    /// The `start` of a numbered item read with a number: `None` when it follows the item
    /// before.
    fn start(&mut self, level: u8, written: u32) -> Option<u32> {
        let expected = self.expected(level, true);
        self.set(level, written);
        (written != expected).then_some(written)
    }
}

/// Writes an item, then the blocks that continue it.
pub(super) fn write(item: &ListItem, number: u32, inner: &[Block]) -> Vec<String> {
    let sign = if item.ordered { format!("{number}.") } else { String::from("-") };
    let depth = STEP * usize::from(item.level);
    let mut text = text_lines(&item.text).into_iter();
    // The first sentence follows the sign; the others are aligned under it.
    let first = format!("{sign} {}", text.next().unwrap_or_default());
    let mut lines = indent(vec![first.trim_end().to_string()], depth);
    lines.extend(indent(text.collect(), depth + STEP));
    if !inner.is_empty() {
        lines.push(String::new());
        lines.extend(indent(write_blocks(inner, false), depth + STEP));
    }
    lines
}

/// Reads the item that starts at line `at`, with the blocks that continue it, and gives
/// the line after them.
pub(super) fn read(
    reader: &Reader,
    lines: &[&str],
    at: usize,
    numbers: &mut Numbers,
    drafts: &mut Vec<Draft>,
) -> usize {
    let Some(sign) = scan::marker(lines[at]) else { return at + 1 };
    // Four spaces a level; more than a `u8` holds is not a list any more.
    let level = u8::try_from(sign.indent / STEP).unwrap_or(u8::MAX);
    // The text goes on until an empty line, another item, or a block with a fence.
    let more = lines[at + 1..].iter().take_while(|line| !ends_text(line)).count();
    let mut source = vec![sign.rest];
    source.extend(&lines[at + 1..at + 1 + more]);
    let start = match sign.number {
        Some(written) => numbers.start(level, written),
        None => {
            numbers.expected(level, false);
            None
        }
    };
    let item = ListItem { level, ordered: sign.number.is_some(), start, text: reader.text(&trimmed(&source)) };
    drafts.push(item_draft(item));
    let mut next = at + 1 + more;
    // What follows deeper than the sign, and is not an item itself, continues this one.
    let depth = (usize::from(level) + 1) * STEP;
    let first = next + lines[next..].iter().take_while(|line| line.trim().is_empty()).count();
    if first < lines.len() && scan::indent_of(lines[first]) >= depth && scan::marker(lines[first]).is_none() {
        let end = scan::indented_end(lines, first, depth);
        let inside: Vec<&str> = lines[first..end].iter().map(|line| scan::strip_indent(line, depth)).collect();
        drafts.extend(read_blocks(&reader.inside(), &inside, true));
        next = end;
    }
    next
}

/// Whether a line ends the text of an item.
fn ends_text(line: &&str) -> bool {
    line.trim().is_empty() || scan::marker(line).is_some() || scan::opens_fence(line)
}

/// Lines joined, without the spaces they start with.
fn trimmed(lines: &[&str]) -> String {
    lines.iter().map(|line| line.trim()).collect::<Vec<_>>().join("\n")
}
