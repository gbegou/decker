//! The calls counted by name, with how long they took: what the diagnostics show to tell a
//! program that is asked nothing from one that is slow or that refuses.
//!
//! Counting is always on: it costs a short text and an addition for a call.

use std::collections::BTreeMap;
use std::fmt::{Debug, Write};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// What is known of the calls of one name.
#[derive(Debug, Clone, Default)]
pub(crate) struct Count {
    /// How many there were.
    pub calls: u64,
    /// How many were refused.
    pub failed: u64,
    /// The time they took together.
    pub total: Duration,
    /// The time the longest took.
    pub longest: Duration,
}

/// The counts, by name.
static COUNTS: Mutex<BTreeMap<String, Count>> = Mutex::new(BTreeMap::new());

/// Counts a call.
pub(crate) fn count(name: &str, took: Duration, failed: bool) {
    let mut counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    // The name is copied only the first time it is met.
    if !counts.contains_key(name) {
        counts.insert(name.to_string(), Count::default());
    }
    if let Some(count) = counts.get_mut(name) {
        count.calls += 1;
        count.failed += u64::from(failed);
        count.total += took;
        count.longest = count.longest.max(took);
    }
}

/// The counts so far, one line each, the names in order.
pub(crate) fn lines() -> Vec<String> {
    let counts = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    counts.iter().map(|(name, count)| line(name, count)).collect()
}

/// A count as a line: `Input: 212 calls, 0 refused, mean 0.1 ms, longest 2.3 ms`.
fn line(name: &str, count: &Count) -> String {
    let milliseconds = |time: Duration| time.as_secs_f64() * 1000.0;
    // The number of calls is small: turned to a decimal number it stays exact.
    #[allow(clippy::cast_precision_loss)]
    let mean = milliseconds(count.total) / count.calls.max(1) as f64;
    let (calls, failed, longest) = (count.calls, count.failed, milliseconds(count.longest));
    format!("{name}: {calls} calls, {failed} refused, mean {mean:.1} ms, longest {longest:.1} ms")
}

/// The name of the variant of an enumeration: `Save` for `Call::Save { session: … }`. Read
/// from what `Debug` writes, which starts with it; writing stops there, so a call that carries
/// a picture costs no more than another.
pub(crate) fn name_of(value: &impl Debug) -> String {
    let mut start = Start { text: String::new(), longest: 40, name_only: true };
    // The error is how writing is stopped.
    let _ = write!(start, "{value:?}");
    start.text
}

/// The session a call names, when it names one at its start, as nearly all do.
pub(crate) fn session_of(call: &impl Debug) -> Option<u32> {
    let mut start = Start { text: String::new(), longest: 80, name_only: false };
    let _ = write!(start, "{call:?}");
    let after = start.text.split_once("SessionId(")?.1;
    after.split_once(')')?.0.parse().ok()
}

/// Keeps the start of what is written into it and refuses the rest.
struct Start {
    /// What was kept.
    text: String,
    /// How many bytes are wanted.
    longest: usize,
    /// Whether to stop at the first character that is not of a name.
    name_only: bool,
}

impl Write for Start {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        for letter in text.chars() {
            if self.text.len() >= self.longest || (self.name_only && !letter.is_alphanumeric()) {
                return Err(std::fmt::Error);
            }
            self.text.push(letter);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Call, SessionId};

    #[test]
    fn a_call_is_named_without_what_it_carries() {
        let call = Call::AddPictureData { session: SessionId(7), name: "a.png".into(), data: "x".repeat(1000) };
        assert_eq!(name_of(&call), "AddPictureData");
        assert_eq!(session_of(&call), Some(7));
        assert_eq!(name_of(&Call::Bases), "Bases");
        assert_eq!(session_of(&Call::Bases), None);
    }

    #[test]
    fn a_count_is_one_line() {
        let count =
            Count { calls: 4, failed: 1, total: Duration::from_millis(10), longest: Duration::from_micros(7500) };
        assert_eq!(line("Save", &count), "Save: 4 calls, 1 refused, mean 2.5 ms, longest 7.5 ms");
    }
}
