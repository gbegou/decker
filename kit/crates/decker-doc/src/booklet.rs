//! The answer booklet: the questions of a paper as their numbers, each with its points and the space for the answer.
//!
//! It is made from the document as one of its [editions](crate::Edition) prints it, so every export has it. What stays:
//!
//! - each answer space, and the question it is in: the item of the list, with those it is nested in, or the exercise.
//!   Their numbers are those of the paper, their words are left out unless the edition asks for them;
//! - the headings they are under, whose titles tell the students where they are;
//! - whole, what has a tag that the edition shows. The key laid out as the booklet has its solutions so; and so has the
//!   booklet its first page, once a school has one: blocks with a tag, at the start, that end with a page break.

use std::collections::{BTreeMap, BTreeSet};

use decker_text::{CharStyle, Inline, InlineKind, Text};

use crate::block::{Block, BlockId, BlockKind, Heading, Part};
use crate::document::Document;
use crate::edition::Edition;
use crate::format::ItemNumbers as Numbering;
use crate::numbers::{numbers, Numbers};

/// What stays in a booklet.
#[derive(Default)]
struct Kept {
    /// The blocks that stay as they are.
    whole: BTreeSet<BlockId>,
    /// Those that stay for their number.
    numbered: BTreeSet<BlockId>,
}

impl Kept {
    /// Whether a block stays.
    fn has(&self, block: &Block) -> bool {
        self.whole.contains(&block.id) || self.numbered.contains(&block.id)
    }
}

/// The block that the one at a rank is in: the exercise it belongs to, the item a nested item is under, or the heading
/// of its section.
fn parent(blocks: &[Block], at: usize) -> Option<usize> {
    let depth = blocks[at].attrs.depth();
    let before = || (0..at).rev();
    if let BlockKind::ListItem(item) = &blocks[at].kind {
        let beside = before().take_while(|rank| blocks[*rank].attrs.depth() >= depth);
        let items = beside.filter(|rank| blocks[*rank].attrs.depth() == depth).map_while(|rank| {
            let BlockKind::ListItem(other) = &blocks[rank].kind else { return None };
            Some((rank, other.level))
        });
        let mut over = items.filter(|(_, level)| *level < item.level);
        if let Some((rank, _)) = over.next() {
            return Some(rank);
        }
    }
    if depth > 0 {
        return before().find(|rank| blocks[*rank].attrs.depth() < depth);
    }
    let level = match &blocks[at].kind {
        BlockKind::Heading(heading) => heading.level,
        _ => u8::MAX,
    };
    let is_over = |heading: &Heading| heading.level < level;
    before().find(|rank| {
        let block = &blocks[*rank];
        block.attrs.depth() == 0 && matches!(&block.kind, BlockKind::Heading(heading) if is_over(heading))
    })
}

/// The counters that something kept later goes on with: what has a number of these is kept too, or that one would have
/// another number.
#[derive(Default)]
struct Awaited {
    /// The headings kept after the block being read are counted from those of this level and above; 0 for none.
    level: u8,
    /// The kinds of the numbered theorems kept after it.
    kinds: BTreeSet<String>,
}

impl Awaited {
    /// Whether a block is counted before something that is kept.
    fn counts(&self, kind: &BlockKind) -> bool {
        match kind {
            BlockKind::Heading(heading) => {
                heading.numbered && heading.level <= self.level || heading.appendix && self.level > 0
            }
            BlockKind::Theorem(theorem) => theorem.is_numbered() && self.kinds.contains(&theorem.kind),
            _ => false,
        }
    }

    /// Notes a block that is kept, and counted with the rest.
    fn note(&mut self, kind: &BlockKind) {
        match kind {
            // The levels below start again after it.
            BlockKind::Heading(heading) if heading.numbered => self.level = heading.level,
            BlockKind::Theorem(theorem) if theorem.is_numbered() => {
                self.kinds.insert(theorem.kind.clone());
            }
            _ => {}
        }
    }
}

/// The numbers of the items while the blocks are read, for the lists at each depth.
#[derive(Default)]
struct ItemNumbers(Vec<Numbering>);

impl ItemNumbers {
    /// The lists a block at this depth goes on with. Those inside the block before it are over.
    fn at(&mut self, depth: u8) -> &mut Numbering {
        let depth = usize::from(depth);
        self.0.truncate(depth + 1);
        self.0.resize_with(depth + 1, Numbering::default);
        &mut self.0[depth]
    }
}

/// What stays of these blocks.
fn kept(blocks: &[Block]) -> Kept {
    let mut kept = Kept::default();
    let mut open: Option<u8> = None;
    for block in blocks {
        let depth = block.attrs.depth();
        if open.is_none_or(|open| depth <= open) {
            open = (!block.readers().are_all()).then_some(depth);
        }
        let is_listed = |answer: &crate::AnswerSpace| answer.height() > 0.0 || answer.points.is_some();
        if open.is_some() || block.kind.answer().is_some_and(is_listed) {
            kept.whole.insert(block.id);
        }
    }
    // A block is kept for one that comes after it: from the last to the first, one reading is enough.
    let mut awaited = Awaited::default();
    for at in (0..blocks.len()).rev() {
        let block = &blocks[at];
        if !kept.whole.contains(&block.id) {
            if awaited.counts(&block.kind) {
                kept.numbered.insert(block.id);
            }
            if kept.numbered.contains(&block.id) {
                awaited.note(&block.kind);
            }
        }
        if let Some(over) = parent(blocks, at).filter(|_| kept.has(block)).map(|over| &blocks[over]) {
            if !kept.whole.contains(&over.id) {
                kept.numbered.insert(over.id);
            }
        }
    }
    kept
}

/// The same text with the references to what is gone as words, with the number it has in the paper.
fn told(
    text: &mut Text,
    gone: &BTreeMap<String, crate::Target>,
    language: &str,
    layout: &decker_layout::ResolvedLayout,
) {
    let is_gone = |inline: &Inline| match &inline.kind {
        InlineKind::Reference(reference) => gone.contains_key(&reference.label),
        InlineKind::Note(_) => true,
        _ => false,
    };
    if !text.inlines().iter().any(is_gone) {
        return;
    }
    let mut inlines = std::mem::take(text).into_inlines();
    for inline in &mut inlines {
        match &mut inline.kind {
            InlineKind::Note(note) => told(&mut note.content, gone, language, layout),
            InlineKind::Reference(reference) => {
                let Some(target) = gone.get(&reference.label) else { continue };
                let words = target.words(&target.number.text, reference.form, &layout.in_language(language));
                inline.kind = Inline::run(&words, CharStyle::default()).kind;
            }
            _ => {}
        }
    }
    *text = Text::from_inlines(inlines);
}

impl Document {
    /// Makes a copy of a document, without what its edition leaves out, its answer booklet.
    pub(crate) fn as_booklet(&mut self, edition: &Edition) {
        let layout = decker_layout::resolve(&self.layout, &self.meta.language);
        let numbers = numbers(self, &layout);
        let kept = kept(self.blocks());
        let before = self.clone();
        self.number_items(&kept);
        let gone = before.blocks().iter().filter(|block| !kept.has(block)).map(|block| block.id).collect();
        self.leave_out(&gone, &before);
        // The abstract is for the paper.
        self.meta.summary = Text::new();
        if !edition.exam.question_text {
            let questions = self.blocks_mut().iter_mut().filter(|block| !kept.whole.contains(&block.id));
            for text in questions.filter(|one| one.kind.holds_blocks()).filter_map(|one| one.kind.text_mut(&Part::Body))
            {
                *text = Text::new();
            }
        }
        self.say_what_is_gone(&numbers, &layout);
    }

    /// Gives each item that stays the number it has in the paper.
    fn number_items(&mut self, kept: &Kept) {
        let (mut in_paper, mut here) = (ItemNumbers::default(), ItemNumbers::default());
        for block in self.blocks_mut() {
            let depth = block.attrs.depth();
            let number = in_paper.at(depth).next(&block.kind);
            if !kept.has(block) {
                continue;
            }
            match &mut block.kind {
                BlockKind::ListItem(item) if item.ordered => {
                    item.start = here.at(depth).start(item.level, number);
                }
                kind => drop(here.at(depth).next(kind)),
            }
        }
    }

    /// Writes as words the references to what the booklet has not.
    fn say_what_is_gone(&mut self, numbers: &Numbers, layout: &decker_layout::ResolvedLayout) {
        let still = self.labels();
        let gone = numbers.labels.iter().filter(|(label, _)| !still.contains(*label));
        let gone: BTreeMap<String, crate::Target> =
            gone.map(|(label, target)| (label.clone(), target.clone())).collect();
        if gone.is_empty() {
            return;
        }
        let whole = self.meta.language.clone();
        for block in self.blocks_mut() {
            let language = block.attrs.language.clone().unwrap_or_else(|| whole.clone());
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text_mut(&part) {
                    told(text, &gone, &language, layout);
                }
            }
        }
    }
}
