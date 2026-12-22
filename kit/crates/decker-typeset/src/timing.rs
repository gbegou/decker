//! How long the runs of Typst take, counted for the diagnostics of a problem.
//!
//! One count for the whole program: a slow computer or a document that takes long shows in it,
//! whichever document was open.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How many runs there were.
static RUNS: AtomicU64 = AtomicU64::new(0);

/// How many of them ended with errors.
static FAILED: AtomicU64 = AtomicU64::new(0);

/// The time they took together, in microseconds.
static TOTAL: AtomicU64 = AtomicU64::new(0);

/// The time the longest took, in microseconds.
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// How the runs of Typst went since the program started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timings {
    /// How many there were.
    pub runs: u64,
    /// How many ended with errors.
    pub failed: u64,
    /// The time a run takes on average, in milliseconds.
    pub mean_ms: f64,
    /// The time the longest took, in milliseconds.
    pub longest_ms: f64,
}

/// Counts a run.
pub(crate) fn note(took: Duration, failed: bool) {
    // A run of more than half a million years does not fit: the largest number then does.
    let took = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
    RUNS.fetch_add(1, Ordering::Relaxed);
    FAILED.fetch_add(u64::from(failed), Ordering::Relaxed);
    TOTAL.fetch_add(took, Ordering::Relaxed);
    LONGEST.fetch_max(took, Ordering::Relaxed);
}

/// How the runs of Typst went since the program started.
// The counts are far below what a decimal number holds exactly.
#[allow(clippy::cast_precision_loss)]
pub fn timings() -> Timings {
    let runs = RUNS.load(Ordering::Relaxed);
    let milliseconds = |count: &AtomicU64| count.load(Ordering::Relaxed) as f64 / 1000.0;
    Timings {
        runs,
        failed: FAILED.load(Ordering::Relaxed),
        mean_ms: milliseconds(&TOTAL) / runs.max(1) as f64,
        longest_ms: milliseconds(&LONGEST),
    }
}

/// The version of Typst that typesets, as Typst itself gives it: `0.14.2`.
pub fn typst_version() -> String {
    use typst::foundations::Value;
    use typst::LibraryExt;
    // What a document gets by `sys.version`: Typst has no function that says it.
    let library = typst::Library::default();
    let system = library.global.scope().get("sys").and_then(|system| system.read().scope());
    match system.and_then(|system| system.get("version")).map(|version| version.read()) {
        Some(Value::Version(version)) => version.to_string(),
        _ => "unknown".to_string(),
    }
}
