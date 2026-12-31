//! A macro asks the person something (`decker.ask` in Python): the form goes to the window, and the macro waits for
//! the answer.
//!
//! The call comes on the macro's own connection, whose thread waits here. The window's answer comes as a call of its
//! own ([`Call::AnswerMacro`](crate::Call::AnswerMacro)). Stop, and the end of the interpreter, end the wait.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use decker_session::{MacroAnswer, MacroEvent, MacroForm};

use super::Run;
use crate::host::Host;
use crate::messages::{Reply, SessionId};

/// How often a macro that waits for an answer looks whether it was stopped.
const LOOK: Duration = Duration::from_millis(50);

/// What a run asks now, and what the person answered.
#[derive(Default)]
pub(super) struct Asking {
    /// The question and its answer.
    now: Mutex<Asked>,
    /// Told when there is an answer.
    answered: Condvar,
}

/// A question that waits, and its answer.
#[derive(Default)]
struct Asked {
    /// What is asked; `None` when nothing is.
    form: Option<MacroForm>,
    /// The answer, once there is one: `Some(None)` when the person gave up.
    answers: Option<Option<Vec<MacroAnswer>>>,
}

impl Asking {
    /// The question and its answer, for the caller alone.
    fn now(&self) -> MutexGuard<'_, Asked> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is asked now.
    pub fn form(&self) -> Option<MacroForm> {
        self.now().form.clone()
    }
}

impl Host {
    /// Shows a form in the window of a session and waits for the answers. `over` says that the macro has ended.
    pub(super) fn ask_person(&self, session: SessionId, form: MacroForm, over: &AtomicBool) -> Reply {
        let Some(run) = self.macros.runs().get(&session).cloned() else { return Reply::MacroAnswers(None) };
        if !run.has_person {
            return Reply::Failed("This macro asks questions: run it from the Macros menu.".to_string());
        }
        *run.asking.now() = Asked { form: Some(form.clone()), answers: None };
        self.push_macro(session, MacroEvent::Asks(form));
        let mut asked = run.asking.now();
        let answers = loop {
            if let Some(answers) = asked.answers.take() {
                break answers;
            }
            if over.load(Ordering::SeqCst) || run.stop.load(Ordering::SeqCst) {
                break None;
            }
            asked = run.asking.answered.wait_timeout(asked, LOOK).unwrap_or_else(PoisonError::into_inner).0;
        };
        asked.form = None;
        Reply::MacroAnswers(answers)
    }

    /// Gives the macro of a session what the person answered.
    pub(super) fn answer_macro(&self, session: SessionId, answers: Option<Vec<MacroAnswer>>) -> Reply {
        let Some(run) = self.macros.runs().get(&session).cloned() else {
            return Reply::Failed("The macro that asked has ended.".to_string());
        };
        give(&run, answers)
    }
}

/// Gives the answers to a run that waits for them.
fn give(run: &Run, answers: Option<Vec<MacroAnswer>>) -> Reply {
    let mut asked = run.asking.now();
    if asked.form.is_none() {
        return Reply::Failed("The macro asks nothing now.".to_string());
    }
    asked.answers = Some(answers);
    run.asking.answered.notify_all();
    Reply::Done
}
