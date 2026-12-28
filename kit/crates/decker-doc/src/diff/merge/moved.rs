//! What they moved, said so that a person can find it: "Section 3.2 moved after Section 4.1".
//!
//! A move is made at once and has no mark, so the answer of a merge has to tell it. The numbers are those the person
//! had on the pages before: they know their document by them.

use decker_layout::resolve;

use super::order::Slot;
use crate::block::{Block, BlockKind, Part};
use crate::document::Document;
use crate::numbers::{numbers, Numbers};

/// A sentence for each thing moved. The blocks that moved together are one, named by its first.
pub(super) fn told(slots: &[Slot], ours: &Document) -> Vec<String> {
    // "en": the sentence is one of the interface, whatever language the document is in.
    let numbers = numbers(ours, &resolve(&ours.layout, "en"));
    let block = |slot: &Slot| slot.ours.map(|rank| &ours.blocks()[rank]);
    let mut told = Vec::new();
    // The last title gone past, and the last block moved.
    let (mut title, mut last): (Option<&Block>, Option<usize>) = (None, None);
    for slot in slots {
        let Some(own) = block(slot) else { continue };
        if !slot.moved {
            last = None;
        } else {
            let goes_with = last.is_some_and(|last| Some(last + 1) == slot.ours);
            if !goes_with {
                let after =
                    title.map_or("to the start".to_string(), |title| format!("after {}", name(title, &numbers)));
                told.push(format!("{} moved {after}", name(own, &numbers)));
            }
            last = slot.ours;
        }
        if matches!(own.kind, BlockKind::Heading(_)) {
            title = Some(own);
        }
    }
    told
}

/// What a table whose rows or columns were put in another order is told as.
pub(super) fn reordered(ours: &Document, tables: &[crate::BlockId]) -> Vec<String> {
    if tables.is_empty() {
        return Vec::new();
    }
    let numbers = numbers(ours, &resolve(&ours.layout, "en"));
    let blocks = tables.iter().filter_map(|id| ours.block(*id));
    blocks.map(|block| format!("The rows or the columns of {} are in another order", name(block, &numbers))).collect()
}

/// The name of a block: its number, else its first words.
fn name(block: &Block, numbers: &Numbers) -> String {
    /// How many words are enough to know a paragraph.
    const WORDS: usize = 6;
    if let Some(number) = numbers.blocks.get(&block.id).filter(|number| !number.text.is_empty()) {
        return format!("{} {}", number.word, number.text);
    }
    let what = match block.kind {
        BlockKind::Heading(_) => "the section",
        BlockKind::Figure(_) => "a figure",
        BlockKind::Table(_) => "a table",
        BlockKind::Equation(_) => "an equation",
        BlockKind::Code(_) => "a listing",
        _ => "the paragraph",
    };
    let plain = block.kind.text(&Part::Body).or(block.kind.text(&Part::Caption)).map(decker_text::Text::to_plain);
    let words: Vec<String> = plain.unwrap_or_default().split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return what.to_string();
    }
    format!("{what} “{}{}”", words[..words.len().min(WORDS)].join(" "), if words.len() > WORDS { "…" } else { "" })
}
