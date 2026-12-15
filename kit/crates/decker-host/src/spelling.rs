//! The spell checking calls: suggestions, accepting words, the languages in use.
//!
//! What they do is in `decker-session` (`spelling.rs`, `open/spell.rs`); this file carries
//! the calls to a session and its answers back. What is misspelt is not asked: it comes
//! with each delta. An action that changes what is misspelt ends by asking the session for
//! a new delta.

use decker_session::Request;
use decker_spell::SpellError;

use crate::host::{unknown, Host};
use crate::messages::{Call, Reply};

/// `Reply::Done`, or `Reply::Failed` with what went wrong.
fn done_or_failed(result: Result<(), SpellError>) -> Reply {
    result.map_or_else(|error| Reply::Failed(error.to_string()), |()| Reply::Done)
}

impl Host {
    /// Answers a call about spelling. Any other call is given back (`Err`), for the rest
    /// of the host to answer.
    pub(crate) fn spelling_call(&self, call: Call) -> Result<Reply, Call> {
        let (session, answer) = match call {
            Call::Suggest { session, at } => {
                (session, self.change_for(session, move |open| (Reply::Suggestions(open.suggestions(&at)), None)))
            }
            Call::ReplaceWord { session, at, with } => {
                let replace = move |open: &mut decker_session::OpenDocument| match open.replace_word(
                    &at,
                    &with,
                    Some(at.clone()),
                ) {
                    Ok(done) => (Reply::Done, Some(done)),
                    Err(error) => (Reply::Failed(error.to_string()), None),
                };
                (session, self.change_for(session, replace))
            }
            Call::IgnoreWordOnce { session, word } => {
                let ignore = move |open: &mut decker_session::OpenDocument| {
                    open.ignore_word_once(&word);
                    (Reply::Done, None)
                };
                (session, self.changing_misspelt(session, ignore))
            }
            Call::IgnoreWordInDocument { session, word } => {
                let ignore = move |open: &mut decker_session::OpenDocument| {
                    (done_or_failed(open.ignore_word_in_document(&word)), None)
                };
                (session, self.changing_misspelt(session, ignore))
            }
            Call::AddWordToDictionary { session, word } => {
                let add = move |open: &mut decker_session::OpenDocument| {
                    (done_or_failed(open.add_word_to_dictionary(&word)), None)
                };
                (session, self.changing_misspelt(session, add))
            }
            Call::SetSpelling { session, on } => {
                let set = move |open: &mut decker_session::OpenDocument| {
                    open.set_spelling(on);
                    (Reply::Done, None)
                };
                (session, self.changing_misspelt(session, set))
            }
            Call::Languages { session } => {
                (session, self.change_for(session, |open| (Reply::Languages(open.languages_used()), None)))
            }
            Call::Squiggles { session, first, last } => {
                (session, self.change_for(session, move |open| (Reply::Squiggles(open.squiggles(first, last)), None)))
            }
            Call::DictionaryFolder { session } => {
                let ask = |open: &mut decker_session::OpenDocument| {
                    let folder = open.dictionary_folder();
                    let reply = folder.map_or_else(
                        || Reply::Failed("the settings folder is not known".to_string()),
                        |folder| Reply::Path(folder.display().to_string()),
                    );
                    (reply, None)
                };
                (session, self.change_for(session, ask))
            }
            other => return Err(other),
        };
        Ok(answer.unwrap_or_else(|| unknown(session)))
    }

    /// Runs something that changes what is misspelt without changing the document, then
    /// asks the session for a new delta so that the window sees it.
    fn changing_misspelt(
        &self,
        session: crate::SessionId,
        change: impl FnOnce(&mut decker_session::OpenDocument) -> (Reply, Option<decker_session::Done>) + Send + 'static,
    ) -> Option<Reply> {
        let answer = self.change_for(session, change);
        self.send(session, Request::Refresh);
        answer
    }
}
