//! The frames the messages travel in, as JSON texts: one for a call, one for its answer, one
//! for a push.
//!
//! Every way of carrying the messages outside an app uses them: `decker serve` carries
//! them over a web socket to a browser, `decker host` over standard input and output to a
//! script (the Python package). The code that reads a call, makes it and writes the answer
//! is the same for both, and lives here.
//!
//! ```text
//! the client sends       {"id": 7, "call": {"type": "Save", "value": {"session": 1}}}
//! the host answers       {"id": 7, "reply": {"type": "Done"}}
//! and says on its own    {"push": {"session": 1, "event": {"type": "Saved"}}}
//! ```
//!
//! The `id` is chosen by the client; it lets it match an answer to its question. A text
//! that is not a call is answered too: under its id, or 0 when it has none (clients start at 1).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::host::Host;
use crate::manager::ManagerReply;
use crate::messages::{Call, Push, Reply, SessionId};

/// A call as a client sends it.
#[derive(Deserialize)]
pub struct Asked {
    /// The number the client gave its question.
    pub id: u64,
    /// The question.
    pub call: Call,
}

/// The answer to a call, as the host sends it.
#[derive(Serialize)]
pub struct Answer {
    /// The number of the question.
    pub id: u64,
    /// The answer.
    pub reply: Reply,
}

/// What a session says on its own, as the host sends it. The client tells it from an
/// [`Answer`] by its field. `'a` (a *lifetime*) says that it only borrows the push for the
/// time it is written: a push, which can hold pages, is not copied for each client.
#[derive(Serialize)]
pub struct Told<'a> {
    /// What the session says.
    pub push: &'a Push,
}

/// The sessions a client hears of.
#[derive(Default)]
pub struct Heard {
    /// The sessions the client opened: closed when it leaves.
    pub opened: HashSet<SessionId>,
    /// The sessions another client opened and this one follows (see
    /// [`Call::Follow`]).
    pub followed: HashSet<SessionId>,
}

impl Heard {
    /// Notes what a call and its answer change: a session opened, followed or closed.
    pub fn note(&mut self, call: &Call, reply: &Reply) {
        match (call, reply) {
            (_, Reply::Opened { session, .. }) => {
                self.opened.insert(*session);
            }
            (_, Reply::Compared(compared)) => self.opened.extend(compared.session),
            (_, Reply::Manager(said)) => {
                if let ManagerReply::Opened { session, .. } = said.as_ref() {
                    self.opened.insert(*session);
                }
            }
            (Call::Follow { session }, Reply::Followed(_)) => {
                self.followed.insert(*session);
            }
            (Call::Close { session }, _) => {
                self.opened.remove(session);
            }
            // A batch holds calls of its own: each is noted with its answer. The answers
            // stop at the first failure, so `zip` stops there too.
            (Call::Batch { calls }, Reply::Batch(replies)) => {
                for (call, reply) in calls.iter().zip(replies) {
                    self.note(call, reply);
                }
            }
            _ => {}
        }
    }

    /// Whether the client is to hear of a session.
    pub fn hears(&self, session: SessionId) -> bool {
        self.opened.contains(&session) || self.followed.contains(&session)
    }

    /// Closes the sessions the client opened and did not close: it is gone.
    pub fn close_all(self, host: &Host) {
        for session in self.opened {
            host.call(Call::Close { session });
        }
    }
}

/// Answers one text from a client: reads the call, makes it, and notes in `heard` the
/// sessions it opened or follows.
pub fn answer(host: &Host, text: &str, heard: &mut Heard) -> Answer {
    match serde_json::from_str::<Asked>(text) {
        Ok(asked) => {
            let reply = host.call(asked.call.clone());
            heard.note(&asked.call, &reply);
            Answer { id: asked.id, reply }
        }
        // Its number is read by itself: whoever asked waits for an answer to that number. A text without one gets 0.
        Err(error) => {
            let asked = serde_json::from_str::<serde_json::Value>(text).ok();
            let id = asked.and_then(|asked| asked.get("id")?.as_u64()).unwrap_or(0);
            Answer { id, reply: Reply::Failed(format!("not a call: {error}")) }
        }
    }
}

/// Writes a frame ([`Answer`] or [`Told`]) as one line of JSON, without the line end. `impl
/// Serialize` means any type that can be written as JSON.
///
/// # Errors
///
/// A sentence, when the message cannot be written as JSON.
pub fn line(message: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(message).map_err(|error| error.to_string())
}
