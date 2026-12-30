//! The body of the file: a sequence of blocks, written and read.
//!
//! Each kind of block has a file of its own in this folder with two functions side by
//! side, `write` and `read`. This file holds what joins them: the order of blocks, the
//! empty lines between them, how a block that continues another is nested, and the `:::` block around those that
//! have the same tags.

use std::cell::RefCell;
use std::ops::Range;

use decker_text::markdown::{self, Attrs, Names};
use decker_text::nesting::DEEPEST_TEXT;
use decker_text::Text;

use crate::block::{Block, BlockAttrs, BlockId, BlockKind, ListItem, Paragraph};

use crate::nesting::group_end;

use super::syntax::{is_plain, write_common, COMMON_CLASSES, ONLY};
use super::{answer, code, containers, equation, figure, heading, lists, scan, table};

/// A block as it is read, before the document gives it an id.
pub(super) type Draft = (BlockAttrs, BlockKind);

/// A block and its lines, among those written.
pub(super) type Placed = (BlockId, Range<usize>);

/// What reading needs to know of the document: the names `@name` can stand for.
pub(super) struct Reader<'a> {
    /// The labels and acronyms of the document.
    pub names: &'a Names,
    /// How many blocks the lines being read are inside of.
    pub depth: usize,
    /// Where the paragraphs that swallowed the next item of a list are noted, for the person.
    pub swallowed: &'a RefCell<Vec<Swallowed>>,
}

/// A paragraph just after a list, with a line that starts with the number the list expected next: the
/// person who wrote it most likely meant an item.
pub(super) struct Swallowed {
    /// The text of the paragraph, which finds its block.
    pub text: Text,
    /// The number the line starts with.
    pub number: u32,
}

impl<'a> Reader<'a> {
    /// The reader of a file, or of the text of a chapter with a `depth` above 0.
    pub fn new(names: &'a Names, depth: usize, swallowed: &'a RefCell<Vec<Swallowed>>) -> Reader<'a> {
        Reader { names, depth, swallowed }
    }

    /// The reader for the inside of a block: one level deeper.
    pub fn inside(&self) -> Reader<'_> {
        Reader { depth: self.depth + 1, ..*self }
    }

    /// Reads inline Markdown as a text.
    pub fn text(&self, source: &str) -> Text {
        markdown::read(source.trim(), self.names)
    }
}

/// Writes blocks as lines, with an empty line between them. A block that can be continued takes the
/// blocks that continue it inside itself.
pub(super) fn write_blocks(blocks: &[Block]) -> Vec<String> {
    write_blocks_placed(blocks).0
}

/// As [`write_blocks`], with the lines of each block. Those inside another are among its lines.
pub(super) fn write_blocks_placed(blocks: &[Block]) -> (Vec<String>, Vec<Placed>) {
    write_numbered(blocks, &mut lists::Numbers::default())
}

/// As [`write_blocks_placed`], going on with the numbers of a list that started before them.
fn write_numbered(blocks: &[Block], numbers: &mut lists::Numbers) -> (Vec<String>, Vec<Placed>) {
    let (mut lines, mut places) = (Vec::new(), Vec::new());
    // Whether the block before was a list item on its own: two such items follow each
    // other without an empty line, as lists are usually written.
    let mut after_item = false;
    let mut at = 0;
    while at < blocks.len() {
        let head = &blocks[at];
        let same = same_tags(blocks, at);
        if same > at {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            let mut bare = blocks[at..same].to_vec();
            let mut only = Vec::new();
            for one in bare.iter_mut().filter(|one| one.attrs.depth() == head.attrs.depth()) {
                only = one.attrs.take_out();
            }
            let (inside, inner_places) = write_numbered(&bare, numbers);
            let mut attrs = Attrs::default();
            attrs.pair(ONLY, &only.join(" "));
            // The line that opens it comes first.
            let first = lines.len() + 1;
            lines.extend(containers::fenced(&attrs, inside));
            places.extend(inner_places.into_iter().map(|(block, at)| (block, first + at.start..first + at.end)));
            (after_item, at) = (false, same);
            continue;
        }
        let inner = if head.kind.holds_blocks() { &blocks[at + 1..group_end(blocks, at)] } else { &[] };
        let lone_item = matches!(head.kind, BlockKind::ListItem(_)) && inner.is_empty() && is_plain(&head.attrs);
        if !lines.is_empty() && !(lone_item && after_item) {
            lines.push(String::new());
        }
        let start = lines.len();
        let (inside, inner_places) = write_blocks_placed(inner);
        let count = inside.len();
        lines.extend(write_block(head, inside, numbers.next(&head.kind)));
        places.push((head.id, start..lines.len()));
        // What is inside comes last, before the line that closes the block.
        let first = lines.len().saturating_sub(count + usize::from(is_closed(head)));
        places.extend(inner_places.into_iter().map(|(block, at)| (block, first + at.start..first + at.end)));
        after_item = lone_item;
        at += 1 + inner.len();
    }
    (lines, places)
}

/// The rank after the last of the blocks that go in one `::: {only="…"}` with the one at `at`; `at` when that block is
/// alone with its tags, and carries them itself.
fn same_tags(blocks: &[Block], at: usize) -> usize {
    let outermost = |block: &Block| block.attrs.around.first().unwrap_or(&block.attrs.only).clone();
    let only = outermost(&blocks[at]);
    let (mut end, mut count) = (at, 0);
    while !only.is_empty() && end < blocks.len() && outermost(&blocks[end]) == only {
        end = group_end(blocks, end);
        count += 1;
    }
    if count > 1 || !blocks[at].attrs.around.is_empty() {
        end
    } else {
        at
    }
}

/// Whether a block that holds others ends with a line `:::`.
fn is_closed(block: &Block) -> bool {
    matches!(block.kind, BlockKind::Theorem(_) | BlockKind::Styled(_)) || !is_plain(&block.attrs)
}

/// Writes one block, with the lines of the blocks that continue it. `number` is the number a
/// list item takes.
fn write_block(block: &Block, inner: Vec<String>, number: u32) -> Vec<String> {
    let attrs = &block.attrs;
    // These kinds write their attributes themselves.
    match &block.kind {
        BlockKind::Heading(heading) => return heading::write_heading(heading, attrs),
        BlockKind::Equation(equation) => return equation::write(equation, attrs),
        BlockKind::Figure(figure) => return figure::write(figure, attrs),
        BlockKind::Table(table) => return table::write(table, attrs),
        BlockKind::Code(code) => return code::write(code, attrs),
        BlockKind::Theorem(theorem) => return containers::write_theorem(theorem, attrs, inner),
        BlockKind::Styled(styled) => return containers::write_styled(styled, attrs, inner),
        BlockKind::Answer(answer) => return answer::write(answer, attrs),
        BlockKind::Listing(listing) => return containers::write_listing(*listing, attrs),
        _ => {}
    }
    // The others have no place for attributes: when they have some, a `:::` block around
    // them carries them.
    let lines = match &block.kind {
        // An empty paragraph is written as an empty span, to be a paragraph still.
        BlockKind::Paragraph(paragraph) if paragraph.text.is_empty() => vec![containers::NOTHING.to_string()],
        BlockKind::Paragraph(paragraph) => text_lines(&paragraph.text),
        BlockKind::ListItem(item) => lists::write(item, number, inner),
        BlockKind::Quote(quote) => containers::write_quote(quote, inner),
        BlockKind::PageBreak => vec![containers::PAGE_BREAK.to_string()],
        BlockKind::Raw(raw) => code::write_raw(raw),
        _ => Vec::new(),
    };
    if is_plain(attrs) {
        return lines;
    }
    let mut wrapper = Attrs::default();
    write_common(attrs, &mut wrapper);
    // A class there would make another kind of block of it.
    let (known, others) = std::mem::take(&mut wrapper.classes)
        .into_iter()
        .partition(|class: &String| COMMON_CLASSES.contains(&class.as_str()));
    wrapper.classes = known;
    let others: Vec<String> = others;
    if !others.is_empty() {
        wrapper.pair("class", &others.join(" "));
    }
    containers::fenced(&wrapper, lines)
}

/// Writes a text as the lines of a paragraph: one sentence per line.
pub(super) fn text_lines(text: &Text) -> Vec<String> {
    markdown::write(text).lines().map(str::to_string).collect()
}

/// Reads lines as blocks. `continues` puts every block read inside the block
/// before: it is set when the lines are the inside of a theorem, a quotation, a list item.
pub(super) fn read_blocks(reader: &Reader, lines: &[&str], continues: bool) -> Vec<Draft> {
    read_blocks_numbered(reader, lines, continues, &mut lists::Numbers::default())
}

/// Reads lines as blocks, going on with the numbering of a list that started before
/// them.
pub(super) fn read_blocks_numbered(
    reader: &Reader,
    lines: &[&str],
    continues: bool,
    numbers: &mut lists::Numbers,
) -> Vec<Draft> {
    let mut drafts: Vec<Draft> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at].trim().is_empty() {
            at += 1;
            continue;
        }
        let first_new = drafts.len();
        at = read_block(reader, lines, at, numbers, &mut drafts);
        // Anything but an item ends the lists. (What continues an item was read with it. Of the blocks in one `:::`,
        // the last beside the others counts.)
        let last = drafts[first_new..].iter().rev().find(|(attrs, _)| attrs.depth() == 0);
        if !matches!(last, Some((_, BlockKind::ListItem(_)))) {
            numbers.clear();
        }
        if continues {
            drafts[first_new..].iter_mut().for_each(|(attrs, _)| *attrs = std::mem::take(attrs).within());
        }
    }
    drafts
}

/// Reads the block that starts at line `at`, adds it (and the blocks that continue it) to
/// `drafts`, and gives the line after it.
fn read_block(
    reader: &Reader,
    lines: &[&str],
    at: usize,
    numbers: &mut lists::Numbers,
    drafts: &mut Vec<Draft>,
) -> usize {
    let line = lines[at];
    if reader.depth >= DEEPEST_TEXT {
        // Nested without end: the signs are text (see `decker_text::nesting`).
        return read_paragraph(reader, lines, at, numbers, drafts);
    }
    // Each kind is known by how its first line starts.
    if heading::starts_heading(line) {
        drafts.push(heading::read_heading(reader, line));
        at + 1
    } else if line.trim_start().starts_with("$$") {
        equation::read(reader, lines, at, drafts)
    } else if line.trim_start().starts_with("```") {
        code::read(reader, lines, at, drafts)
    } else if line.trim_start().starts_with(":::") {
        containers::read_fenced(reader, lines, at, numbers, drafts)
    } else if line.starts_with('>') {
        containers::read_quote(reader, lines, at, drafts)
    } else if line.trim() == containers::PAGE_BREAK {
        drafts.push((BlockAttrs::default(), BlockKind::PageBreak));
        at + 1
    } else if let Some(draft) = figure::read_line(reader, line) {
        drafts.push(draft);
        at + 1
    } else if table::starts(lines, at) {
        table::read(reader, lines, at, drafts)
    } else if scan::marker(line).is_some() {
        lists::read(reader, lines, at, numbers, drafts)
    } else {
        read_paragraph(reader, lines, at, numbers, drafts)
    }
}

/// Reads a paragraph: the lines up to an empty one, or up to a line that starts a fenced
/// block.
fn read_paragraph(
    reader: &Reader,
    lines: &[&str],
    at: usize,
    numbers: &lists::Numbers,
    drafts: &mut Vec<Draft>,
) -> usize {
    let ends = |line: &&str| line.trim().is_empty() || scan::opens_fence(line);
    // The first line is taken whatever it is, so that reading always moves on.
    let count = 1 + lines[at + 1..].iter().take_while(|line| !ends(line)).count();
    let source = lines[at..at + count].iter().map(|line| line.trim_start()).collect::<Vec<_>>().join("\n");
    let text = reader.text(&source);
    let next = lines[at + 1..at + count].iter().filter_map(|line| scan::marker(line)?.number);
    if let Some(number) = next.into_iter().find(|number| numbers.waits_for(*number)) {
        reader.swallowed.borrow_mut().push(Swallowed { text: text.clone(), number });
    }
    drafts.push((BlockAttrs::default(), BlockKind::Paragraph(Paragraph { text })));
    at + count
}

/// A list item as a draft, for the files that build one.
pub(super) fn item_draft(item: ListItem) -> Draft {
    (BlockAttrs::default(), BlockKind::ListItem(item))
}
