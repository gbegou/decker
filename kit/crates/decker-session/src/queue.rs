//! The requests of a session, in the order they are done.
//!
//! They come through a channel, and are done in the order they were sent. One thing passes before the others:
//! what was typeset on another thread, when the session has nothing better to do than to wait for it.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// The requests that came and are not done. `R` is what a request is.
pub(crate) struct Queue<R> {
    /// The end of the channel they come out of.
    received: Receiver<R>,
    /// Those that came while something else was waited for, the first first.
    kept: VecDeque<R>,
}

impl<R> Queue<R> {
    /// The queue of what a channel brings.
    pub(crate) fn new(received: Receiver<R>) -> Queue<R> {
        Queue { received, kept: VecDeque::new() }
    }

    /// The next request, which is waited for no longer than `wait`; not at all when that is zero.
    ///
    /// # Errors
    ///
    /// None came in that time, or none will come any more.
    pub(crate) fn next(&mut self, wait: Duration) -> Result<R, RecvTimeoutError> {
        match self.kept.pop_front() {
            Some(request) => Ok(request),
            None => self.received.recv_timeout(wait),
        }
    }

    /// Waits for a request that is `wanted`, and gives it. The others that come meanwhile are kept for
    /// [`Queue::next`], in their order. `None` when nothing will come any more.
    pub(crate) fn wait_for(&mut self, wanted: impl Fn(&R) -> bool) -> Option<R> {
        // It may have come during another wait.
        if let Some(rank) = self.kept.iter().position(&wanted) {
            return self.kept.remove(rank);
        }
        while let Ok(request) = self.received.recv() {
            if wanted(&request) {
                return Some(request);
            }
            self.kept.push_back(request);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    #[test]
    fn what_came_while_something_was_waited_for_is_done_after_in_its_order() {
        let (send, received) = channel();
        let mut queue = Queue::new(received);
        [1, 2, 30, 3, 40, 4].into_iter().for_each(|one| send.send(one).expect("sent"));
        assert_eq!(queue.wait_for(|one| *one >= 40), Some(40));
        assert_eq!(queue.wait_for(|one| *one >= 30), Some(30));
        let mut next = || queue.next(Duration::ZERO);
        assert_eq!([next(), next(), next(), next()], [Ok(1), Ok(2), Ok(3), Ok(4)]);
        assert_eq!(next(), Err(RecvTimeoutError::Timeout));
        drop(send);
        assert_eq!(queue.wait_for(|_| true), None);
    }
}
