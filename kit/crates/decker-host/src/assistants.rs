//! The assistants that work on what the windows have open: who they are, what they ask, and
//! stopping them.
//!
//! The tools and the connection are in the crate `decker-mcp`, which tells the host here what
//! goes on; the host tells the windows ([`Event::Assistant`]) and takes the person's answers
//! ([`Call::AnswerAssistant`], [`Call::StopAssistant`]). An answer can only come from a window:
//! an assistant has no way to make a call.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use decker_session::{AssistantQuestion, AssistantStanding, AssistantState, Event, PersonSaid};

use crate::host::Host;
use crate::messages::{Call, Push, Reply, SessionId};

/// How often the thread that waits for an answer looks whether anybody still wants it.
const LOOK: Duration = Duration::from_millis(100);

/// An assistant the host knows.
struct Known {
    /// Its state, without the document it is about.
    state: AssistantState,
    /// What it last did on each document it worked on.
    last: HashMap<SessionId, String>,
    /// Where the answer to its question goes.
    answer: Option<Sender<PersonSaid>>,
}

/// The assistants of an app.
#[derive(Default)]
pub(crate) struct Assistants {
    /// Each by its id.
    known: Mutex<HashMap<String, Known>>,
    /// The number of the last question.
    asked: Mutex<u32>,
    /// The ids the person stopped. Kept when the assistant's connection ends: coming back
    /// must not be a way around it.
    stopped: Mutex<HashSet<String>>,
}

/// Locks, whatever a thread that panicked left: the values are sound between two changes.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Host {
    /// Notes that an assistant starts something on a document. `false` when the person stopped
    /// it: nothing may then be done.
    pub fn assistant_starts(&self, id: &str, name: &str, session: SessionId) -> bool {
        let stopped = locked(&self.assistants.stopped).contains(id);
        let standing = if stopped { AssistantStanding::Stopped } else { AssistantStanding::Working };
        {
            let mut all = locked(&self.assistants.known);
            let known = all.entry(id.to_string()).or_insert_with(|| Known {
                state: AssistantState {
                    id: id.to_string(),
                    name: name.to_string(),
                    standing,
                    last: String::new(),
                    question: None,
                },
                last: HashMap::new(),
                answer: None,
            });
            known.state.standing = standing;
            known.last.entry(session).or_default();
        }
        self.tell_of_assistant(id);
        !stopped
    }

    /// Notes what an assistant has done on a document, in a few words.
    pub fn assistant_did(&self, id: &str, session: SessionId, what: &str) {
        if let Some(known) = locked(&self.assistants.known).get_mut(id) {
            known.last.insert(session, what.to_string());
            if known.state.standing == AssistantStanding::Working {
                known.state.standing = AssistantStanding::Idle;
            }
        }
        self.tell_of_assistant(id);
    }

    /// Asks the person something for an assistant, in the windows of the documents it works
    /// on, and waits for the answer. `wanted` says whether the assistant still waits; when it
    /// does not, or the person stops it, the answer is no.
    pub fn assistant_asks(&self, id: &str, sentence: &str, wanted: impl Fn() -> bool) -> PersonSaid {
        let (answer, answered) = channel();
        let number = {
            let mut asked = locked(&self.assistants.asked);
            *asked += 1;
            *asked
        };
        if let Some(known) = locked(&self.assistants.known).get_mut(id) {
            known.state.question = Some(AssistantQuestion { number, sentence: sentence.to_string() });
            known.answer = Some(answer);
        } else {
            return PersonSaid::No;
        }
        self.tell_of_assistant(id);
        let said = loop {
            match answered.recv_timeout(LOOK) {
                Ok(said) => break said,
                Err(RecvTimeoutError::Timeout) if wanted() => {}
                Err(_) => break PersonSaid::No,
            }
        };
        if let Some(known) = locked(&self.assistants.known).get_mut(id) {
            known.state.question = None;
            known.answer = None;
        }
        self.tell_of_assistant(id);
        said
    }

    /// Notes that the program of an assistant ended.
    pub fn assistant_leaves(&self, id: &str) {
        if let Some(known) = locked(&self.assistants.known).get_mut(id) {
            known.state.standing = AssistantStanding::Gone;
        }
        self.tell_of_assistant(id);
        locked(&self.assistants.known).remove(id);
    }

    /// Tells the windows of the documents an assistant worked on how it stands with it.
    fn tell_of_assistant(&self, id: &str) {
        // The pushes are made once the lock is let go: a window may call back at once.
        let news: Vec<(SessionId, AssistantState)> = match locked(&self.assistants.known).get(id) {
            Some(known) => {
                let about = |(session, last): (&SessionId, &String)| {
                    (*session, AssistantState { last: last.clone(), ..known.state.clone() })
                };
                known.last.iter().map(about).collect()
            }
            None => return,
        };
        for (session, state) in news {
            (self.pusher)(Push { session, event: Event::Assistant(state) });
        }
    }

    /// Answers the calls of a window about its assistants. Any other call is given back
    /// (`Err`), for the rest of the host.
    pub(crate) fn assistants_call(&self, call: Call) -> Result<Reply, Call> {
        match call {
            Call::AnswerAssistant { id, question, said } => {
                if let Some(known) = locked(&self.assistants.known).get_mut(&id) {
                    // An answer to an earlier question is not one to this.
                    if known.state.question.as_ref().is_some_and(|asked| asked.number == question) {
                        if let Some(answer) = known.answer.take() {
                            let _ = answer.send(said);
                        }
                    }
                }
                Ok(Reply::Done)
            }
            Call::StopAssistant { id, stop } => {
                self.stop_assistant(&id, stop);
                Ok(Reply::Done)
            }
            other => Err(other),
        }
    }

    /// Stops an assistant, or lets it back in.
    fn stop_assistant(&self, id: &str, stop: bool) {
        if stop {
            locked(&self.assistants.stopped).insert(id.to_string());
        } else {
            locked(&self.assistants.stopped).remove(id);
        }
        if let Some(known) = locked(&self.assistants.known).get_mut(id) {
            known.state.standing = if stop { AssistantStanding::Stopped } else { AssistantStanding::Idle };
            // What it waits for is refused: the way back for the answer is gone.
            known.answer = None;
        }
        self.tell_of_assistant(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    /// A host, and the states of assistants it pushed.
    fn host() -> (Host, Arc<Mutex<Vec<AssistantState>>>) {
        let told: Arc<Mutex<Vec<AssistantState>>> = Arc::default();
        let telling = Arc::clone(&told);
        let host = Host::new(move |push| {
            if let Event::Assistant(state) = push.event {
                locked(&telling).push(state);
            }
        });
        (host, told)
    }

    #[test]
    fn the_person_answers_the_question_that_is_asked() {
        let (host, told) = host();
        assert!(host.assistant_starts("a", "Helper", SessionId(1)));
        let asking = host.clone();
        let asked = thread::spawn(move || asking.assistant_asks("a", "Write a.pdf?", || true));
        let question = loop {
            let found = locked(&told).iter().rev().find_map(|state| state.question.clone());
            if let Some(question) = found {
                break question;
            }
            thread::sleep(Duration::from_millis(5));
        };
        let answer = |question, said| host.call(Call::AnswerAssistant { id: "a".into(), question, said });
        answer(question.number + 1, PersonSaid::WhileRunning);
        answer(question.number, PersonSaid::Once);
        assert_eq!(asked.join().expect("answered"), PersonSaid::Once);
        assert!(locked(&told).last().expect("a state").question.is_none());
    }

    #[test]
    fn an_assistant_that_was_stopped_stays_out_until_it_is_let_in() {
        let (host, told) = host();
        host.assistant_starts("a", "Helper", SessionId(1));
        host.assistant_did("a", SessionId(1), "Split slide 3");
        assert_eq!(locked(&told).last().expect("a state").last, "Split slide 3");
        host.call(Call::StopAssistant { id: "a".into(), stop: true });
        assert_eq!(host.assistant_asks("a", "May I?", || false), PersonSaid::No);
        host.assistant_leaves("a");
        assert!(!host.assistant_starts("a", "Helper", SessionId(1)));
        host.call(Call::StopAssistant { id: "a".into(), stop: false });
        assert!(host.assistant_starts("a", "Helper", SessionId(1)));
    }
}
