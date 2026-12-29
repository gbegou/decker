//! Numbers that wait: those of a document as they were when somebody last asked for them.
//!
//! A document can ask for its numbers on demand (`Metadata::numbers_on_demand`). Typst then has
//! nothing to count: each number is written in the source as text, with what it was at the last
//! update, and a thing that came since shows [`NEW`]. After a formula is added near the start of a
//! long paper, only what was edited has to be laid out again, not every paragraph that names a
//! formula.
//!
//! This is for documents that cannot be typeset by parts (`parts/`). With chapters, the numbers
//! wait in another way: the other chapters are simply not laid out again.

use std::collections::BTreeMap;
use std::sync::Arc;

use decker_doc::{numbers, ApartParts, Block, BlockId, Counted, Document, Numbers, Target};
use decker_layout::ResolvedLayout;
use decker_text::ReferenceForm;

use super::{Changes, Writer};
use crate::source::{Call, Value};

/// What stands for the number of a thing that had none at the last update.
pub(super) const NEW: &str = "•";

/// The numbers to print in the place of those the document has now.
#[derive(Debug, Clone)]
pub struct Held {
    /// Those of the last update, which are printed.
    was: Arc<Numbers>,
    /// Those of the document as it is: which things have a number, and what each is called.
    now: Arc<Numbers>,
    /// Whether an update is asked: with chapters typeset apart, all of them are then brought up to
    /// date.
    update: bool,
}

impl Held {
    /// The numbers of a document as it is now, which are right: an update.
    pub fn updated(document: &Document) -> Held {
        let now = Arc::new(numbers_of(document));
        Held { was: Arc::clone(&now), now, update: true }
    }

    /// The same numbers for the document as it has become.
    #[must_use]
    pub fn on(&self, document: &Document) -> Held {
        Held { was: Arc::clone(&self.was), now: Arc::new(numbers_of(document)), update: false }
    }

    /// The numbers that are printed.
    pub(super) fn printed(&self) -> &Numbers {
        &self.was
    }

    /// Whether an update is asked.
    pub(crate) fn is_update(&self) -> bool {
        self.update
    }

    /// Whether something of the document has another number than the one printed.
    pub fn is_due(&self) -> bool {
        self.now.blocks.iter().any(|(id, now)| self.was.blocks.get(id).is_none_or(|was| was.text != now.text))
    }

    /// The number printed for a block that has one now; `None` for a block without.
    fn number(&self, block: BlockId) -> Option<Printed<'_>> {
        self.now.blocks.get(&block).filter(|now| !now.text.is_empty())?;
        let was = self.was.blocks.get(&block).filter(|was| !was.text.is_empty());
        Some(was.map_or(Printed { text: NEW, over: NEW, listed: NEW }, |was| Printed {
            text: &was.text,
            over: &was.over,
            listed: &was.listed,
        }))
    }
}

/// A number as it is printed (see `decker_doc::Number`).
struct Printed<'a> {
    /// In a reference.
    text: &'a str,
    /// Over the thing itself.
    over: &'a str,
    /// In a table of contents.
    listed: &'a str,
}

/// The numbers of a document in its own layout.
fn numbers_of(document: &Document) -> Numbers {
    numbers(document, &decker_layout::resolve(&document.layout, &document.meta.language))
}

impl Writer<'_> {
    /// The number to write for a block; `None` when Typst counts it, and `false` for one that a tracked
    /// change removes, which has none.
    pub(super) fn held_number(&self, block: &Block) -> Option<Value> {
        if self.is_uncounted(block) {
            return Some(false.into());
        }
        if let Some(printed) = self.options.held.as_ref().and_then(|held| held.number(block.id)) {
            return Some(Value::string(printed.text));
        }
        self.apart.get(&block.id).map(|number| Value::string(number))
    }

    /// Whether a block is shown as removed: the others are numbered without it.
    pub(super) fn is_uncounted(&self, block: &Block) -> bool {
        self.options.changes == Changes::Marked && block.is_struck()
    }

    /// Adds to the call that prints a block the number to print; nothing when Typst counts it.
    pub(super) fn with_held_number(&self, call: Call, block: &Block) -> Call {
        match self.held_number(block) {
            Some(number) => call.named("number", number),
            None => call,
        }
    }

    /// The same for a heading, whose number is not printed alike in a table of contents.
    pub(super) fn with_held_heading(&self, call: Call, block: &Block) -> Call {
        let held = self.options.held.as_ref().filter(|_| !self.is_uncounted(block));
        match held.and_then(|held| held.number(block.id)) {
            Some(number) => {
                call.named("numbering", Call::new("decker.held").arg(number.listed).named("over", number.over))
            }
            None => call,
        }
    }

    /// The words of a reference to a label; `None` when Typst is to find them, or for a page,
    /// which is right as soon as the pages are.
    pub(super) fn held_reference(&self, label: &str, form: ReferenceForm) -> Option<String> {
        let held = self.options.held.as_ref().filter(|_| form != ReferenceForm::Page)?;
        let target = held.now.labels.get(label)?;
        let number = held.number(target.block)?;
        let letter = target.panel.map(decker_doc::panel_letter).unwrap_or_default();
        let layout = self.layout.in_language(&self.language);
        Some(reference_words(target, &format!("{}{letter}", number.text), form, &layout))
    }
}

/// The letter of each block that is counted apart.
pub(super) fn letters(document: &Document) -> BTreeMap<BlockId, String> {
    let mut parts = ApartParts::of(&document.meta);
    let blocks = document.blocks().iter();
    blocks.filter_map(|block| Some((block.id, parts.next(block)?.to_string()))).collect()
}

/// The numbers of what is counted apart, which are written: Typst would count it with the rest. `alone` has those
/// of the whole document, for a chapter typeset alone.
pub(super) fn numbers_apart(document: &Document, alone: Option<&Numbers>) -> BTreeMap<BlockId, String> {
    if document.blocks().iter().all(|block| block.tags().next().is_none()) {
        return BTreeMap::new();
    }
    let own;
    let numbers = match alone {
        Some(numbers) => numbers,
        None => {
            own = numbers_of(document);
            &own
        }
    };
    let apart = numbers.blocks.iter().filter(|(_, number)| number.apart);
    apart.map(|(id, number)| (*id, number.text.clone())).collect()
}

/// The words of the references to what a tracked change removes, with the numbers it had before:
/// Typst counts none of it, and refuses a reference to what has no number.
pub(super) fn uncounted_references(document: &Document, changes: Changes) -> BTreeMap<String, Target> {
    if changes != Changes::Marked || !document.blocks().iter().any(Block::is_struck) {
        return BTreeMap::new();
    }
    let struck = |target: &Target| document.block(target.block).is_some_and(Block::is_struck);
    numbers_of(document).labels.into_iter().filter(|(_, target)| struck(target)).collect()
}

/// The words of a reference to something whose number, with the letter of its panel, is `number`. `layout` has
/// the words of the language of the sentence.
pub(super) fn reference_words(target: &Target, number: &str, form: ReferenceForm, layout: &ResolvedLayout) -> String {
    let word = target.number.word_in(layout);
    match (form, target.number.kind) {
        // The number alone has no brackets, as in the template.
        (ReferenceForm::Number, _) => number.to_string(),
        (ReferenceForm::Parens, _) => format!("({number})"),
        (_, Counted::Equation) => format!("{word}\u{a0}({number})"),
        _ => format!("{word}\u{a0}{number}"),
    }
}
