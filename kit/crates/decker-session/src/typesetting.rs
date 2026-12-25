//! When a long document or presentation is typeset whole, and where: on a thread of its own, once
//! the person stops typing for a moment.
//!
//! One run at most is going on. Keys pressed meanwhile do not start others: when the run ends,
//! one more is made for all of them.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

use decker_typeset::{Engine, InUse};

/// How long after a key the whole is typeset: longer than between two keys of a word, so that
/// typing has the computer for itself.
const PAUSE: Duration = Duration::from_millis(250);

/// The longest the whole waits when keys keep coming.
const AT_MOST: Duration = Duration::from_secs(2);

/// What waits to be typeset whole.
#[derive(Debug, Clone, Copy)]
struct Waiting {
    /// The first change that waits.
    since: Instant,
    /// The last one.
    last: Instant,
    /// Whether nothing shows it yet: it is then not made to wait.
    unseen: bool,
}

/// The whole typesettings of a document or a presentation: what waits, and whether one is going
/// on. `R` is what its thread receives, a request of the one or of the other.
pub(crate) struct Typesetting<R> {
    /// The typesetter.
    engine: Arc<Engine>,
    /// Says that the document is open, to the end of its last run: what Typst remembers of it is
    /// forgotten after.
    in_use: Arc<InUse>,
    /// Where the pages are sent when they are done.
    done: Sender<R>,
    /// What waits; `None` when the pages show everything.
    waiting: Option<Waiting>,
    /// Whether a run is going on.
    running: bool,
}

// `'static`: what is sent to another thread may not lend anything of this one.
impl<R: Send + 'static> Typesetting<R> {
    /// Nothing waits yet. `done` receives the pages.
    pub(crate) fn new(engine: Arc<Engine>, done: Sender<R>) -> Typesetting<R> {
        Typesetting { engine, in_use: Arc::new(InUse::new()), done, waiting: None, running: false }
    }

    /// Notes that the document changed; `unseen` when no echo could show it.
    pub(crate) fn changed(&mut self, unseen: bool) {
        let now = Instant::now();
        let before = self.waiting.unwrap_or(Waiting { since: now, last: now, unseen });
        self.waiting = Some(Waiting { since: before.since, last: now, unseen: unseen || before.unseen });
    }

    /// Notes that the pages show everything.
    pub(crate) fn settled(&mut self) {
        self.in_use.served();
        self.waiting = None;
    }

    /// Forgets what waits: it cannot be typeset.
    pub(crate) fn forget(&mut self) {
        self.waiting = None;
    }

    /// Notes that the run that was going on ended.
    pub(crate) fn ended(&mut self) {
        self.in_use.served();
        self.running = false;
    }

    /// Whether a run is going on.
    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    /// How long until a run is to be started; `None` when none is.
    pub(crate) fn due(&self) -> Option<Duration> {
        let waiting = self.waiting.filter(|_| !self.running)?;
        if waiting.unseen {
            return Some(Duration::ZERO);
        }
        let at = (waiting.last + PAUSE).min(waiting.since + AT_MOST);
        Some(at.saturating_duration_since(Instant::now()))
    }

    /// Runs a typesetting on a thread of its own. It can send requests before it is done. What came out is made into a request by
    /// `sent`, and sent back; it is `None` after a mistake of decker, which must not leave the
    /// document waiting for ever.
    pub(crate) fn start<W: 'static>(
        &mut self,
        run: impl FnOnce(&Engine, &Sender<R>) -> W + Send + 'static,
        sent: impl FnOnce(Option<W>) -> R + Send + 'static,
    ) {
        self.waiting = None;
        self.running = true;
        let (engine, done, in_use) = (Arc::clone(&self.engine), self.done.clone(), Arc::clone(&self.in_use));
        crate::room::spawn(move || {
            let started = Instant::now();
            let whole = catch_unwind(AssertUnwindSafe(|| run(&engine, &done))).ok();
            log::debug!("typeset whole, apart: {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
            // The document may have been closed meanwhile.
            let _ = done.send(sent(whole));
            // Kept until here, whether the thread is done with it or not.
            drop(in_use);
        });
    }
}
