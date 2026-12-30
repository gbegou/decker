//! Lists: items that follow each other, each with its level, as lists inside lists.
//!
//! The document keeps items flat, which makes Tab, Enter and moving an item simple; Typst wants them
//! nested. This is the one place that turns one into the other.

use decker_doc::{from_inside, Block, BlockKind, ListItem, Part};

use super::inline::{with_change, wrap};
use super::{keep, language_call, Piece, Writer};
use crate::source::{Call, Content};

/// An item ready to be put in a list.
struct Item {
    /// 0 for the outermost list.
    level: u8,
    /// Numbered rather than bulleted.
    ordered: bool,
    /// The number it starts again from, if it does.
    start: Option<u32>,
    /// What it holds: its text and the blocks that belong to it.
    content: Content,
    /// Whether it leads to the space for an answer: its own, or that of an item below.
    asks: bool,
}

impl Writer<'_> {
    /// Writes the items of a list and what continues them. The document keeps the items
    /// one after the other with their level; Typst wants lists inside lists.
    pub(super) fn write_list(&mut self, blocks: &[Block], out: &mut Content) {
        let mut items = Vec::new();
        let mut index = 0;
        while index < blocks.len() {
            let block = &blocks[index];
            let mut end = index + 1;
            while end < blocks.len() && blocks[end].attrs.continues {
                end += 1;
            }
            if let BlockKind::ListItem(item) = &block.kind {
                let inside = &blocks[index + 1..end];
                self.cite_before_apart(block, inside, out);
                let notes = self.enter_apart(block);
                let mut written = self.item(block, item, inside);
                let back = self.leave_apart(notes, block, inside);
                if let (Some(back), Some(item)) = (back, &mut written) {
                    item.content.pieces.push(Piece::Markup(back));
                }
                items.extend(written);
            }
            index = end;
        }
        let mut next = 0;
        let lowest = items.iter().map(|item| item.level).min().unwrap_or(0);
        out.append(nest(&mut items, &mut next, lowest));
    }

    /// One item with what belongs to it; `None` when a tracked change hides it.
    fn item(&mut self, block: &Block, item: &ListItem, inside: &[Block]) -> Option<Item> {
        let tag = self.tag(block.id);
        let number = self.text_number(block.id, Part::Body);
        let mut text = self.in_language(block, |writer| writer.text_or_anchor(&item.text, number));
        if let Some(label) = block.attrs.label.as_ref().filter(|label| self.takes_label(block, label)) {
            text.label(label);
        }
        if let Some(call) = block.attrs.language.as_deref().and_then(language_call) {
            text = wrap(call, text);
        }
        // An item added or removed is marked like words: a bar in the margin would not
        // fit inside a list.
        let text = with_change(text, block.attrs.revision.as_ref(), self.options.changes, false)?;
        let mut content = Content::new();
        content.region(text, tag);
        let asks = keep::holds_space(inside);
        if !inside.is_empty() {
            content.paragraph_break();
            self.write_inside(&from_inside(inside), &mut content);
        }
        if asks {
            content = self.kept(content);
        }
        Some(Item { level: item.level, ordered: item.ordered, start: item.start, content, asks })
    }
}

/// Makes lists of the items from `next` on that are at `level` or deeper, and moves
/// `next` past them.
///
/// Items of one kind (numbered or not) that follow each other at the same level make
/// one list; deeper items go in a list inside the item before them.
fn nest(items: &mut [Item], next: &mut usize, level: u8) -> Content {
    let mut out = Content::new();
    while *next < items.len() && items[*next].level >= level {
        let (ordered, start) = (items[*next].ordered, items[*next].start);
        let mut list = Call::new(if ordered { "enum" } else { "list" });
        if let (true, Some(start)) = (ordered, start) {
            list = list.named("start", i64::from(start));
        }
        let mut first = true;
        while *next < items.len() && items[*next].level >= level {
            let item = &mut items[*next];
            if item.level > level {
                // Deeper than the list with no item above it: a list in an item of its own.
                list = list.arg(nest(items, next, level + 1));
                continue;
            }
            // Another kind of list, or a number to start again from, ends this list.
            if item.ordered != ordered || (!first && item.start.is_some()) {
                break;
            }
            first = false;
            // `take` moves the content out and leaves an empty one in its place.
            let (mut content, asks) = (std::mem::take(&mut item.content), item.asks);
            *next += 1;
            if *next < items.len() && items[*next].level > level {
                // The words before the first part of a question stay with it.
                if !asks && !content.is_empty() && items[*next].asks {
                    content = content.inside("decker.with-next");
                }
                content.append(nest(items, next, level + 1));
            }
            list = list.arg(content);
        }
        out.value(list);
    }
    out
}
