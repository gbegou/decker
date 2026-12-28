//! How the thread of an open presentation has its pages made, and sends them: the slide shown alone at once, the
//! whole here or on another thread, waited for by a program or by a key that goes by lines.

use std::sync::mpsc::Sender;
use std::time::Instant;

use decker_typeset::Engine;

use super::{SlideRequest, TypesetSlides, Worker};
use crate::requests::{Event, Settled};
use crate::slides::whole::SlideWhole;
use crate::slides::SlideInput;
use crate::worker::Now;

impl Worker {
    /// Shows what changed, as fast as it can be. A short presentation is typeset whole; of a
    /// longer one, only the slide that is shown, alone, and the whole a moment later.
    pub(super) fn show(&mut self) {
        if (self.open.is_settled() || self.open.is_short()) && self.typeset_now() != Now::Waits {
            return;
        }
        let started = Instant::now();
        let first = self.open.first(&self.engine);
        self.stale = false;
        // Without it, nothing shows the change until the whole does: that is started at once.
        self.typesetting.changed(first.is_none());
        if let Some(delta) = first {
            let took = started.elapsed().as_secs_f64() * 1e3;
            log::debug!("slide shown alone: revision {}, {took:.1} ms", delta.revision);
            self.emit(Event::SlideDelta(Box::new(delta)));
        }
    }

    /// Typesets the presentation whole on this thread if it needs it, and sends what changed,
    /// with the selection.
    fn typeset_now(&mut self) -> Now {
        let started = Instant::now();
        if !self.open.is_settled() {
            let mut job = self.open.job();
            job.files = job.files.in_a_hurry();
            let whole = job.run(&self.engine);
            if whole.is_to_wait {
                return Now::Waits;
            }
            if whole.is_early {
                self.typesetting.changed(false);
                self.stale = false;
                self.show_early(whole);
                return Now::Early;
            }
            self.open.take(whole);
        }
        let delta = self.open.delta(&self.engine);
        self.stale = false;
        self.typesetting.settled();
        log::debug!("slides shown: revision {}, {:.1} ms", delta.revision, started.elapsed().as_secs_f64() * 1e3);
        self.settled = Settled {
            revision: delta.revision,
            page_count: delta.slides.len(),
            diagnostics: delta.diagnostics.clone(),
            old_numbers: false,
        };
        self.emit(Event::SlideDelta(Box::new(delta)));
        Now::Whole
    }

    /// Typesets what changed, and tells a script how it came out.
    pub(super) fn settle(&mut self, answer: &Sender<Settled>) {
        self.catch_up();
        // The script may have stopped waiting.
        let _ = answer.send(self.settled.clone());
    }

    /// Has the pages show the presentation as it is, typeset whole, before anything else is done.
    fn catch_up(&mut self) {
        if !self.open.is_settled() {
            self.wait_for_pages();
        }
        if (self.stale || !self.open.is_settled()) && self.typeset_now() != Now::Whole {
            self.typeset_and_wait();
        }
    }

    /// Has the page of the slide shown say where the lines of its texts are now, for a key that goes by lines.
    /// What was typed just before may not be on it: it is shown first, and when the slide cannot be typeset
    /// alone, the whole is waited for. What is asked meanwhile stays behind the key, in its order.
    pub(super) fn know_lines(&mut self, input: &SlideInput) {
        if self.stale {
            self.show();
        }
        if self.open.lacks_lines(input) {
            self.catch_up();
        }
    }

    /// Shows what the other thread has while its run goes on: of an earlier state when something was done since, which
    /// is shown next.
    pub(super) fn begun(&mut self, whole: SlideWhole) {
        if self.typesetting.is_running() {
            self.show_early(whole);
        }
    }

    /// Shows the presentation without the Typst code of its own that is still tried elsewhere.
    fn show_early(&mut self, whole: SlideWhole) {
        if self.open.take(whole) {
            let delta = self.open.delta(&self.engine);
            self.emit(Event::SlideDelta(Box::new(delta)));
        }
    }

    /// Waits for the pages that another thread is making, when they are those of the presentation as it
    /// is: made here too, both would take twice as long.
    fn wait_for_pages(&mut self) {
        if !self.typesetting.is_running() || self.apart != Some(self.open.state()) {
            return;
        }
        if let Some(SlideRequest::Typeset(typeset)) =
            self.requests.wait_for(|request| matches!(request, SlideRequest::Typeset(_)))
        {
            self.typeset(typeset);
        }
    }

    /// Has the presentation typeset whole on another thread, waits until it is, and sends what changed.
    fn typeset_and_wait(&mut self) {
        while !self.open.is_settled() {
            // One that is going on is of an earlier state.
            if !self.typesetting.is_running() {
                self.typeset_apart();
            }
            let came = self.requests.wait_for(|request| matches!(request, SlideRequest::Typeset(_)));
            let Some(SlideRequest::Typeset(typeset)) = came else { return };
            let failed = typeset.is_none();
            self.typeset(typeset);
            if failed {
                return;
            }
        }
        self.typeset_now();
    }

    /// Has the presentation as it is now typeset whole on another thread.
    pub(super) fn typeset_apart(&mut self) {
        let job = self.open.job();
        self.apart = Some(job.state);
        let sent = |whole: Option<_>| SlideRequest::Typeset(whole.map(|whole| Box::new(TypesetSlides(whole))));
        let run = move |engine: &Engine, session: &Sender<SlideRequest>| {
            // The presentation may have been closed meanwhile: nobody receives.
            let session = session.clone();
            job.run_showing(engine, move |whole| {
                drop(session.send(SlideRequest::Begun(Box::new(TypesetSlides(whole)))))
            })
        };
        self.typesetting.start(run, sent);
    }

    /// Takes the pages typeset on the other thread. When the presentation changed meanwhile,
    /// what is new in them is sent with what changed since.
    pub(super) fn typeset(&mut self, typeset: Option<Box<TypesetSlides>>) {
        self.typesetting.ended();
        let Some(typeset) = typeset else { return self.failed() };
        if self.open.take(typeset.0) {
            self.stale = true;
        }
    }
}
