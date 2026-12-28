//! Which deltas of a session tell something: shared by the tests of the sessions.
//!
//! A dictionary comes when it has been read, sooner or later. Its delta may tell no misspelled word, and nothing else: on
//! a busy machine it came between two events a test waits for.

use std::sync::Mutex;

use decker_session::Event;

/// The last revision a session told, and whether it was modified then.
#[derive(Default)]
pub(crate) struct News(Mutex<Option<(u64, bool)>>);

impl News {
    /// Whether an event tells something: a delta without a page, at the revision of the one before, does not.
    pub(crate) fn is_told_by(&self, event: &Event) -> bool {
        let (now, pages) = match event {
            Event::Delta(delta) => ((delta.revision, delta.modified), delta.pages.len()),
            Event::SlideDelta(delta) => ((delta.revision, delta.modified), delta.pages.len()),
            _ => return true,
        };
        let before = self.0.lock().expect("no test panics here").replace(now);
        before != Some(now) || pages > 0
    }
}
