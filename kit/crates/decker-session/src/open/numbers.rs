//! Numbers that wait to be updated until somebody asks, in a document that says so
//! (`Metadata::numbers_on_demand`).
//!
//! The numbers of the last update are kept here ([`Waiting`]) and given to the typesetter with
//! each job; it says what it does with them (`Held` in `decker-typeset`). They are not saved: a
//! document that is opened has the right ones.

use decker_doc::Document;
use decker_typeset::Held;

use super::OpenDocument;

/// The numbers of the last update.
#[derive(Debug, Default)]
pub(super) struct Waiting {
    /// The numbers; `None` in a document whose numbers follow each edit.
    held: Option<Held>,
    /// How many updates were asked.
    asked: u64,
    /// Whether the last one is still to be done.
    due: bool,
}

impl Waiting {
    /// The numbers to typeset a document with, as it is now.
    fn of(&mut self, document: &Document) -> Option<Held> {
        self.held = document.meta.numbers_on_demand.then(|| match self.held.take() {
            Some(held) if !self.due => held.on(document),
            // The first time, the numbers of the document are the right ones.
            _ => {
                self.due = true;
                Held::updated(document)
            }
        });
        self.held.clone()
    }
}

impl OpenDocument {
    /// Has the numbers brought up to date the next time the document is typeset, when they wait
    /// for that. Gives whether they do.
    pub fn update_numbers(&mut self) -> bool {
        let waits = self.document.meta.numbers_on_demand;
        if waits {
            self.numbers.asked += 1;
            self.numbers.due = true;
        }
        waits
    }

    /// The numbers to typeset the document with; `None` when they follow each edit.
    pub(super) fn held_numbers(&mut self) -> Option<Held> {
        self.numbers.of(&self.document)
    }

    /// How many updates were asked: pages typeset before the last are not those asked.
    pub(super) fn updates_asked(&self) -> u64 {
        self.numbers.asked
    }

    /// Notes that pages came whose numbers were asked by the update of this rank.
    pub(super) fn numbers_came(&mut self, asked: u64) {
        self.numbers.due &= asked != self.numbers.asked;
    }

    /// Forgets the numbers: another document takes the place of this one.
    pub(super) fn forget_numbers(&mut self) {
        self.numbers.held = None;
    }

    /// Whether the pages print numbers that are no longer those of the document.
    pub fn has_old_numbers(&self) -> bool {
        let Some(held) = self.numbers.held.as_ref().filter(|_| self.document.meta.numbers_on_demand) else {
            return false;
        };
        match self.view.compiled() {
            Some(compiled) if compiled.is_by_parts() => compiled.has_old_numbers(),
            _ => held.is_due(),
        }
    }
}
