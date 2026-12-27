//! What Typst remembers from one run to the next, and when it is forgotten.
//!
//! Typst keeps what it worked out, so that the run after a key finds nearly everything done. That
//! memory is one for the whole program: all the documents open in it share it, and Typst cannot say
//! which result is of which document. It only knows how many times it was cleaned since a result
//! last served (its **age**), and is asked to forget what is older than so many times.
//!
//! - After each run, what did not serve for [`RUNS_REMEMBERED`] runs goes ([`after_a_run`]).
//! - When a document is closed there may be no other run for hours, and a thesis leaves more than
//!   a gigabyte. So each open document holds an [`InUse`]; when it goes, all that is older than the
//!   other open documents goes at once, and everything when there is no other.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// How many runs Typst keeps a result it has not used again. Several documents open at
/// once share the memory, and each of their runs counts: the number leaves room for a
/// few of them. Four would halve the memory of a thesis, but six runs in another window would
/// then make its next letter cost as much as opening it (measured:
/// `docs/dev/audits/2026-12-long-documents.md`).
const RUNS_REMEMBERED: usize = 10;

/// The open documents, for the whole program, as Typst's memory is.
static OPEN: Mutex<Open> = Mutex::new(Open { cleaned: 0, given: 0, documents: Vec::new() });

/// Which documents are open, and when they were typeset. Time is counted in cleanings of the memory.
struct Open {
    /// How many times the memory was cleaned.
    cleaned: usize,
    /// How many documents were opened: the number of the last one.
    given: usize,
    /// Those open now.
    documents: Vec<Served>,
}

/// An open document, as the memory sees it.
struct Served {
    /// The number it was given when it was opened, by which it is taken off the list.
    number: usize,
    /// How many times the memory had been cleaned when it was opened.
    opened: usize,
    /// And after its last run.
    last: usize,
}

impl Open {
    /// The age from which nothing in the memory is of a document that is open, once it is cleaned
    /// again. Never more than is kept after a run.
    fn oldest(&self) -> usize {
        // The memory of a document that did not run for so long is gone already.
        let has_some = |one: &&Served| self.cleaned - one.last < RUNS_REMEMBERED;
        let ages = self.documents.iter().filter(has_some).map(|one| self.cleaned - one.opened + 1);
        // What a first run going on has worked out so far is of age 1 once cleaned.
        let least = usize::from(!self.documents.is_empty());
        ages.max().unwrap_or(least).min(RUNS_REMEMBERED)
    }
}

/// The open documents, to read or change.
fn open() -> MutexGuard<'static, Open> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// To be called after each run: forgets what has not served for a while. Without it Typst would
/// remember for ever.
pub(crate) fn after_a_run() {
    open().cleaned += 1;
    comemo::evict(RUNS_REMEMBERED);
}

/// Says that a document is open. When it goes away, what Typst remembers of the document is
/// forgotten, unless another open document may use it.
#[derive(Debug)]
pub struct InUse {
    /// The number of the document.
    number: usize,
}

impl InUse {
    /// A document is opened, and will be typeset.
    #[expect(clippy::new_without_default, reason = "a document is not opened by default")]
    pub fn new() -> InUse {
        let mut open = open();
        open.given += 1;
        let (number, now) = (open.given, open.cleaned);
        open.documents.push(Served { number, opened: now, last: now });
        InUse { number }
    }

    /// The document was typeset just now.
    pub fn served(&self) {
        let mut open = open();
        let now = open.cleaned;
        if let Some(one) = open.documents.iter_mut().find(|one| one.number == self.number) {
            one.last = now;
        }
    }
}

impl Drop for InUse {
    fn drop(&mut self) {
        open().documents.retain(|one| one.number != self.number);
        // It takes some tenths of a second for a thesis, and nobody waits for it: not the window that
        // closes, nor the program that ends.
        let _ = std::thread::Builder::new().spawn(|| {
            let oldest = {
                let mut open = open();
                let oldest = open.oldest();
                open.cleaned += 1;
                oldest
            };
            comemo::evict(oldest);
            log::debug!("typst: what is older than {oldest} runs is forgotten, a document was closed");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Documents opened and last typeset after so many cleanings, when there were 100.
    fn documents(served: &[(usize, usize)]) -> Open {
        let one = |(number, (opened, last)): (usize, &(usize, usize))| Served { number, opened: *opened, last: *last };
        Open { cleaned: 100, given: served.len(), documents: served.iter().enumerate().map(one).collect() }
    }

    #[test]
    fn what_an_open_document_may_use_is_kept_and_no_more() {
        assert_eq!(documents(&[]).oldest(), 0, "nothing is open: all goes");
        assert_eq!(documents(&[(100, 100)]).oldest(), 1, "one that is being opened keeps what it has so far");
        assert_eq!(documents(&[(97, 100)]).oldest(), 4, "one opened three runs ago");
        assert_eq!(documents(&[(20, 98)]).oldest(), RUNS_REMEMBERED, "one that is written in");
        assert_eq!(documents(&[(20, 60)]).oldest(), 1, "one that was left aside has nothing in the memory");
        assert_eq!(documents(&[(20, 60), (98, 99)]).oldest(), 3);
    }
}
