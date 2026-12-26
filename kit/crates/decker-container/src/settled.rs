//! How long the date of a file may hide a change of it.
//!
//! The clock of a disk goes by steps. What someone else writes in the same step as what decker read or
//! wrote has the same date, and may have the same size: only what is in the file tells. After a while a
//! new version has another date for sure, and the date is enough again.

use std::time::{Duration, Instant};

/// Longer than the steps of the dates of any disk: those of FAT are two seconds apart. It is counted from
/// when the file was read or written here, not from its date: the clock of a shared folder may be late.
pub const SETTLED: Duration = Duration::from_secs(3);

/// Whether what a file holds was looked at late enough for its date to be believed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settling {
    /// When the file was read or written here.
    since: Instant,
    /// Whether it still held the same once its date was settled.
    done: bool,
}

impl Settling {
    /// A file read or written at a moment.
    pub fn from(since: Instant) -> Settling {
        Settling { since, done: false }
    }

    /// Whether the file holds something else, at a look at the moment `now` that found its date and its size
    /// unchanged. `is_other` reads the file: it is called at each look until the date is settled, and once
    /// after. While the file holds something else, the answer stays yes.
    pub fn is_other(&mut self, now: Instant, is_other: impl FnOnce() -> bool) -> bool {
        if self.done {
            return false;
        }
        let other = is_other();
        self.done = !other && now.saturating_duration_since(self.since) >= SETTLED;
        other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_until_its_date_is_settled_and_once_after() {
        let start = Instant::now();
        let mut settling = Settling::from(start);
        assert!(!settling.is_other(start, || false));
        assert!(!settling.is_other(start + SETTLED / 2, || false));
        // Written just before the date was settled, and seen after.
        assert!(settling.is_other(start + SETTLED, || true));
        assert!(settling.is_other(start + 2 * SETTLED, || true), "it stays so until the file is read or written");
        assert!(!settling.is_other(start + 3 * SETTLED, || false));
        assert!(!settling.is_other(start + 4 * SETTLED, || unreachable!("the date is enough")));
    }
}
