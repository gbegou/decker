//! What the source says for the symbols to link to their line in the list of symbols: a label on each
//! line, and a mark at the first use of each symbol, whose page the line gives. The links themselves are
//! put in the PDF (`symbol_links.rs`): as calls of Typst they would move the letters beside them.

use decker_doc::{BlockKind, Document, Listing};
use decker_layout::ResolvedLayout;
use decker_science::notations::formula_words;

use super::{Changes, Options, Writer};
use crate::source::{Call, Content};

/// Whether the symbols of a document link to its list: the layout asks for it, and the list is printed.
pub(crate) fn links(document: &Document, layout: &ResolvedLayout, options: &Options) -> bool {
    let printed = |block: &decker_doc::Block| {
        matches!(block.kind, BlockKind::Listing(Listing::Symbols))
            && !options.failed.contains_key(&block.id)
            && (block.attrs.revision.is_none() || options.changes == Changes::Marked)
    };
    layout.symbol_links
        && options.notations.is_some()
        && options.alone.is_none()
        && document.blocks().iter().any(printed)
}

impl Writer<'_> {
    /// Marks the notations that a formula is the first of the text to use.
    pub(super) fn mark_first_uses(&mut self, formula: &str, out: &mut Content) {
        if !self.in_flow || self.unused.is_empty() {
            return;
        }
        let words = formula_words(formula).into_iter().map(|word| word.text);
        let first: Vec<String> = words.filter(|name| self.unused.remove(name)).collect();
        if !first.is_empty() {
            out.value(first.iter().fold(Call::new("decker.first-use"), |call, name| call.arg(name.as_str())));
        }
    }

    /// The call that prints the list of symbols. Only the first in the document is what symbols link to:
    /// a label is of one thing.
    pub(super) fn symbols_call(&mut self) -> Call {
        let call = Call::new("notation-nomenclature").named("title", self.layout.symbols_title.as_str());
        if !self.symbol_links || std::mem::replace(&mut self.symbols_listed, true) {
            return call;
        }
        call.named("marked", true).named("page", crate::source::Value::name("decker.first-page"))
    }
}
