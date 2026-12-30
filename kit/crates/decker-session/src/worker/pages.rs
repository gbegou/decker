//! How the thread of an open document has its pages made, and sends them: shown at once, typeset whole
//! here or on another thread, waited for by a program. The start of `worker.rs` says why there are two steps.

use std::sync::mpsc::Sender;
use std::time::Instant;

use decker_typeset::Engine;

use super::{Now, Worker};
use crate::open::Input;
use crate::requests::{Begun, Event, Request, Settled, Typeset};
use crate::whole::{Early, Whole};

impl Worker {
    /// Has the pages show the document as it is, typeset whole, before anything else is done.
    pub(super) fn catch_up(&mut self) {
        if !self.open.is_settled() {
            if !self.wait_for_pages() && self.typeset_now() != Now::Whole {
                self.typeset_and_wait();
            }
        } else if self.stale {
            self.show_whole();
        }
    }

    /// Has the pages show where the lines of the text are now, for a key that goes by lines. What was typed just
    /// before may not be on them: it is shown first, and when nothing can show it before the whole is typeset,
    /// that is waited for. What is asked meanwhile stays behind the key, in its order.
    pub(super) fn know_lines(&mut self, input: &Input) {
        if self.stale {
            self.show();
        }
        if self.open.lacks_lines(input) {
            self.catch_up();
        }
    }

    /// Whether another thread is making the pages of the document as it is.
    fn is_coming(&self) -> bool {
        self.typesetting.is_running() && self.apart == Some(self.open.state())
    }

    /// Waits for the pages that another thread is making, when they are those of the document as it is:
    /// made here too, both would take twice as long. Gives whether they came.
    fn wait_for_pages(&mut self) -> bool {
        if !self.is_coming() {
            return false;
        }
        if let Some(Request::Typeset(typeset)) =
            self.requests.wait_for(|request| matches!(request, Request::Typeset(_)))
        {
            self.typeset(typeset);
        }
        self.open.is_settled()
    }

    /// Has the document typeset whole on the other thread, and waits until it is.
    fn typeset_and_wait(&mut self) {
        while !self.open.is_settled() {
            // One that is going on is of an earlier state.
            if !self.typesetting.is_running() {
                self.typeset_apart();
            }
            let came = self.requests.wait_for(|request| matches!(request, Request::Typeset(_)));
            let Some(Request::Typeset(typeset)) = came else { return };
            let failed = typeset.is_none();
            self.typeset(typeset);
            if failed {
                return;
            }
        }
    }

    /// Typesets if the document changed, and tells a script how it came out.
    pub(super) fn settle(&mut self, answer: &Sender<Settled>) {
        self.catch_up();
        // The script may have stopped waiting.
        let _ = answer.send(self.settled.clone());
    }

    /// Shows what changed, as fast as it can be: see the start of `worker.rs`.
    pub(super) fn show(&mut self) {
        if self.open.is_settled() {
            // Nothing to typeset: a save, a dictionary that came.
            return self.show_whole();
        }
        if self.open.view().is_short() && self.typeset_now() != Now::Waits {
            return;
        }
        let started = Instant::now();
        let first = self.open.view().geometry().is_none();
        let echo = if first {
            self.open.preview(&self.engine)
        } else if self.open.is_elsewhere() {
            self.open.preview_there(&self.engine)
        } else {
            self.open.echo(&self.engine)
        };
        self.stale = false;
        // When the person only went elsewhere, there is nothing more to typeset.
        let coming = self.is_coming();
        match echo {
            Some(echo) => {
                let took = started.elapsed().as_secs_f64() * 1e3;
                log::debug!("echo shown: revision {}, {} patches, {took:.1} ms", echo.revision, echo.patches.len());
                if !coming {
                    self.typesetting.changed(first);
                }
                self.emit(Event::Echo(echo));
                self.emit_shown();
            }
            // A short document just opened.
            None if first => {
                if self.typeset_now() == Now::Waits {
                    self.typesetting.changed(true);
                }
            }
            None if coming => self.emit_shown(),
            // Nothing shows the change until the whole does.
            None => self.typesetting.changed(true),
        }
    }

    /// Typesets the document whole on this thread, and sends what changed.
    fn typeset_now(&mut self) -> Now {
        let mut job = self.open.job();
        job.files = job.files.in_a_hurry();
        let whole = job.run(&self.engine);
        if whole.is_to_wait {
            return Now::Waits;
        }
        if whole.is_early {
            let Whole { number, state, laid: Some(laid), .. } = whole else { return Now::Waits };
            if self.open.take_early(Early { number, revision: state.revision, laid }) {
                self.stale = false;
                self.typesetting.changed(false);
                let shown = self.open.echoed();
                self.emit(Event::Echo(shown));
                self.emit_shown();
            }
            return Now::Early;
        }
        self.open.take(whole);
        self.show_whole();
        Now::Whole
    }

    /// Has the document as it is now typeset whole on another thread.
    pub(super) fn typeset_apart(&mut self) {
        let job = self.open.job();
        self.apart = Some(job.state);
        let sent = |whole: Option<_>| Request::Typeset(whole.map(|whole| Box::new(Typeset(whole))));
        let run = move |engine: &Engine, session: &Sender<Request>| {
            // The document may have been closed meanwhile: nobody receives.
            let early = |early| drop(session.send(Request::Begun(Box::new(Begun(early)))));
            job.run_showing(engine, Some(&early))
        };
        self.typesetting.start(run, sent);
    }

    /// Shows what the other thread has typeset so far: the chapter that was edited. The others
    /// come when it is done.
    pub(super) fn begun(&mut self, begun: Begun) {
        if self.open.take_early(begun.0) {
            self.show();
        }
    }

    /// Takes the pages typeset on the other thread.
    pub(super) fn typeset(&mut self, typeset: Option<Box<Typeset>>) {
        self.typesetting.ended();
        let Some(typeset) = typeset else { return self.failed() };
        // Pages typeset on this thread since are newer.
        if !self.open.take(typeset.0) {
            return;
        }
        if self.open.is_settled() {
            self.show_whole();
        } else {
            // Keys came in the meantime: they are shown on the new pages.
            self.show();
        }
    }

    /// Sends the pages as typeset whole, with everything there is to say about the document.
    fn show_whole(&mut self) {
        let started = Instant::now();
        let delta = self.open.delta();
        self.stale = false;
        self.typesetting.settled();
        log::debug!("document shown: revision {}, {:.1} ms", delta.revision, started.elapsed().as_secs_f64() * 1e3);
        self.settled = Settled {
            revision: delta.revision,
            page_count: delta.page_count,
            diagnostics: delta.diagnostics.clone(),
            old_numbers: delta.old_numbers,
        };
        self.emit(Event::Delta(delta));
        self.emit_shown();
        self.open.keep_places();
    }

    /// Sends what to draw of the selection.
    pub(super) fn emit_shown(&mut self) {
        let shown = self.open.shown();
        self.emit(Event::Shown(Box::new(shown)));
    }
}
