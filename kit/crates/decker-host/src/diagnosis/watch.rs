//! The calls of the windows and the events of the sessions, watched as they pass: counted,
//! timed, logged, and a panic in the middle of one caught.
//!
//! Every call and every event comes through here, so the rest of the host has nothing to do for the
//! log. The log may be sent to others with a report: it gets names, times and counts, and what a
//! sentence quotes from the document is taken out first (see `private.rs`).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

use decker_session::Event;

use super::{crash, journal, mode, private, shape, tally};
use crate::messages::{Call, Reply, SessionId};

/// A call that takes longer is said in the log, in debug mode or not.
const SLOW: Duration = Duration::from_secs(1);

/// Answers a call, watching it. A panic is caught: the person is told and goes on working,
/// and the report of it is saved (see `crash.rs`).
pub(crate) fn watched(call: Call, answer: impl FnOnce(Call) -> Reply) -> Reply {
    let name = tally::name_of(&call);
    let session = if mode::is_on() { tally::session_of(&call) } else { None };
    if let Some(session) = session {
        log::trace!("call {name} s{session}: starts");
    }
    let started = Instant::now();
    // `AssertUnwindSafe`: what the host shares is behind locks that are taken again whatever a
    // panic left, so going on after one is sound.
    let caught = catch_unwind(AssertUnwindSafe(|| answer(call)));
    let took = started.elapsed();
    let reply = caught.unwrap_or_else(|_| {
        crash::met_here();
        Reply::Failed(crash::sentence())
    });
    tally::count(&name, took, matches!(reply, Reply::Failed(_)));
    let milliseconds = took.as_secs_f64() * 1000.0;
    let of = session.map(|session| format!(" s{session}")).unwrap_or_default();
    if let Reply::Failed(why) = &reply {
        log::warn!("call {name}{of} refused in {milliseconds:.1} ms: {}", private::sentence(why));
    } else if took >= SLOW {
        log::info!("call {name}{of} was slow: {milliseconds:.0} ms");
    } else {
        log::debug!("call {name}{of}: {} in {milliseconds:.1} ms", tally::name_of(&reply));
    }
    reply
}

/// Notes an event of a session on its way to the windows; runs on the session's thread, which
/// is named in the log from then on. A refusal that comes from a panic of the session is given
/// the sentence that names the report.
pub(crate) fn noted(session: SessionId, event: Event) -> Event {
    journal::work_for(&format!("s{}", session.0));
    shape::note(session, &event);
    let event = match event {
        Event::Refused(_) if crash::met_here() => Event::Refused(crash::sentence()),
        event => event,
    };
    match &event {
        Event::Refused(why) => log::warn!("refused: {}", private::sentence(why)),
        Event::Saved => log::info!("saved"),
        Event::Outside(outside) => log::info!("the files changed outside: {outside:?}"),
        Event::Delta(delta) => log::debug!(
            "event Delta: revision {}, {} of {} pages changed, {} problems",
            delta.revision,
            delta.pages.len(),
            delta.page_count,
            delta.diagnostics.len()
        ),
        Event::Echo(echo) => log::debug!(
            "event Echo: revision {}, {} pages patched, {} of {} pages changed",
            echo.revision,
            echo.patches.len(),
            echo.pages.len(),
            echo.page_count
        ),
        Event::Pages(pages) => log::debug!("event Pages: {} pictures", pages.len()),
        Event::SlideDelta(delta) => log::debug!(
            "event SlideDelta: revision {}, {} of {} slides changed, {} problems",
            delta.revision,
            delta.pages.len(),
            delta.slides.len(),
            delta.diagnostics.len()
        ),
        other => log::trace!("event {}", tally::name_of(other)),
    }
    event
}

/// Runs something for a window, whose name the lines of the log then have.
pub fn for_window<T>(window: &str, work: impl FnOnce() -> T) -> T {
    journal::work_for(window);
    let done = work();
    journal::work_for("");
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_in_a_call_is_told_and_the_next_call_is_answered() {
        let reply = watched(Call::Bases, |_| panic!("on purpose, for the test"));
        let Reply::Failed(why) = reply else { panic!("not refused") };
        assert!(why.starts_with("decker met a problem"), "{why}");
        assert_eq!(watched(Call::Bases, |_| Reply::Done), Reply::Done);
        let counted = tally::lines().join("\n");
        assert!(counted.contains("Bases: 2 calls, 1 refused"), "{counted}");
    }
}
