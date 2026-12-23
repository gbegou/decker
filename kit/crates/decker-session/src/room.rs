//! The thread of a session, with more room than a thread has by default.
//!
//! Reading a document and typesetting it call themselves for each thing inside another. The
//! readers refuse what is nested without end, but what a document holds as raw Typst goes to
//! Typst as it is, and a full stack ends the whole program with every open document. More
//! room costs nothing: the system takes only what is used.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

/// The stack of the thread of a session, in bytes; the default is 2 MB.
const ROOM: usize = 32 * 1024 * 1024;

/// Starts a thread with that room, or an ordinary one when the system refuses it.
pub(crate) fn spawn(work: impl FnOnce() + Send + 'static) -> JoinHandle<()> {
    // The work is shared so that it is still there when the first way of starting fails.
    let shared = Arc::new(Mutex::new(Some(work)));
    let start = |shared: Arc<Mutex<Option<_>>>| {
        move || {
            let work = shared.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(work) = work {
                run(work);
            }
        }
    };
    let roomy = std::thread::Builder::new().stack_size(ROOM).spawn(start(Arc::clone(&shared)));
    roomy.unwrap_or_else(|_| std::thread::spawn(start(shared)))
}

/// Does the work. A function of its own, so that the compiler knows what kind of thing is
/// shared above.
fn run(work: impl FnOnce()) {
    work();
}
