//! Going from one tracked change to the next, as a person who reads what a co-author did.

use decker_doc::edit::Scope;
use decker_doc::{BlockId, Part, Position};
use serde::Serialize;
use ts_rs::TS;

use super::OpenDocument;
use crate::spelling_document::Order;
use crate::Selection;

/// A tracked change found by "next change", and whether the search went round the end (or the
/// start) of the document to find it, which the window says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct FoundChange {
    /// Where the change is.
    pub scope: Scope,
    /// Whether the search started again from the other end of the document.
    pub wrapped: bool,
}

impl OpenDocument {
    /// The tracked change after the selection (`forward`) or before it, going round at the ends
    /// of the document. The selection is not moved here: the window selects the change, as any
    /// other selection. `None` when there is no tracked change.
    pub fn next_change(&self, forward: bool) -> Option<FoundChange> {
        let scopes: Vec<Scope> = decker_doc::review(&self.document).changes.into_iter().map(|one| one.scope).collect();
        let last = scopes.len().checked_sub(1)?;
        let near = match scopes.iter().position(|scope| self.selects(scope)) {
            // The one selected is passed: of two changes that touch, both are gone to.
            Some(here) if forward => (here < last).then_some(here + 1),
            Some(here) => here.checked_sub(1),
            None => self.nearest(&scopes, forward),
        };
        let end = if forward { 0 } else { last };
        // With nothing selected the search starts at an end, and does not go round.
        let wrapped = near.is_none() && self.selection != Selection::Nothing;
        Some(FoundChange { scope: scopes[near.unwrap_or(end)].clone(), wrapped })
    }

    /// The first change that starts after the selection, or the last one that starts before it.
    fn nearest(&self, scopes: &[Scope], forward: bool) -> Option<usize> {
        let order = Order::new(&self.document);
        let of_block = |block: BlockId| order.rank(block, &Part::Body, 0);
        let of = |at: &Position| order.rank(at.block, &at.part, at.offset);
        let start = |scope: &Scope| match scope {
            Scope::Span(span) => order.rank(span.block, &span.part, span.start),
            Scope::Block(block) => of_block(*block),
            Scope::All | Scope::Layout(_) | Scope::Difference(_) => None,
        };
        let (from, to) = match &self.selection {
            Selection::Nothing => return None,
            Selection::Text { anchor, focus } => (of(anchor).min(of(focus)), of(anchor).max(of(focus))),
            Selection::Block(block) => (of_block(*block), of_block(*block)),
        };
        if forward {
            scopes.iter().position(|scope| start(scope) >= to)
        } else {
            scopes.iter().rposition(|scope| start(scope) < from)
        }
    }

    /// Whether a change is what is selected.
    fn selects(&self, scope: &Scope) -> bool {
        match (scope, &self.selection) {
            (Scope::Block(block), Selection::Block(selected)) => block == selected,
            (Scope::Span(span), Selection::Text { anchor, focus }) => {
                let inside = |at: &Position| at.block == span.block && at.part == span.part;
                let ends = (anchor.offset.min(focus.offset), anchor.offset.max(focus.offset));
                inside(anchor) && inside(focus) && ends == (span.start, span.end)
            }
            _ => false,
        }
    }
}
