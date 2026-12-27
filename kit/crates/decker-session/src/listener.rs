//! Who is told what happens in a session.

use std::sync::{Arc, Mutex, PoisonError};

use decker_typeset::Patience;

use crate::requests::Event;

/// The function an app gives. `FnMut` because it may keep something it changes at each call (a counter, a channel).
type Told = Box<dyn FnMut(Event) + Send>;

/// The function an app gives to receive the events. It is called from the thread of the session, and from the
/// one that typesets while that is busy: a lock lets one thread at a time call it.
#[derive(Clone)]
pub(crate) struct Listener(Arc<Mutex<Told>>);

impl Listener {
    /// What calls this function.
    pub(crate) fn new(listener: impl FnMut(Event) + Send + 'static) -> Listener {
        Listener(Arc::new(Mutex::new(Box::new(listener))))
    }

    /// Sends an event to the app.
    pub(crate) fn tell(&self, event: Event) {
        // A panic of the function leaves it as it was.
        (self.0.lock().unwrap_or_else(PoisonError::into_inner))(event);
    }

    /// How long the document's own Typst code is waited for: the app is told when the person is to be asked.
    pub(crate) fn patience(&self) -> Arc<Patience> {
        let listener = self.clone();
        Arc::new(Patience::new(move |asks| listener.tell(Event::TakesLong(asks))))
    }
}
