//! The spell checking calls: suggestions, accepting words, the languages in use.
//!
//! What they do is in `decker-session` (`spelling.rs`, `open/spell.rs`); this file carries
//! the calls to a session and its answers back. What is misspelled is not asked: it comes
//! with each delta. An action that changes what is misspelled ends by asking the session for
//! a new delta.
//!
//! The calls are the same for a presentation: a call names a session, and when that is a
//! presentation `spelling_slides.rs` answers. A place is a [`SpellPlace`], which names a
//! text of either kind, so there is one set of calls and not two.

use decker_doc::Position;
use decker_session::Request;
use decker_slides::SlideSite;
use decker_spell::SpellError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::host::{unknown, Host};
use crate::messages::{Call, Reply, SessionId};

/// Where a word is: in a text of a document, or in a text of a presentation. One type
/// for both because the questions asked of a word (suggestions, replace) are the same, and
/// the window of each kind sends what it has; the host sends the call to the session that
/// can read it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum SpellPlace {
    /// A place in a block of a document.
    Document(Position),
    /// A place in a text of a slide: a paragraph, cell or caption of an element, or the
    /// notes.
    Slide {
        /// Which text.
        site: SlideSite,
        /// The place in it (a number of places from its start).
        offset: usize,
    },
}

/// `Reply::Done`, or `Reply::Failed` with what went wrong.
fn done_or_failed(result: Result<(), SpellError>) -> Reply {
    result.map_or_else(|error| Reply::Failed(error.to_string()), |()| Reply::Done)
}

/// The misspelled word after (or before) the selection, as a reply: F7 in Write.
fn next_misspelt(
    forward: bool,
) -> impl FnOnce(&mut decker_session::OpenDocument) -> (Reply, Option<decker_session::Done>) + Send + 'static {
    move |open| (Reply::NextMisspelt(open.next_misspelt(forward)), None)
}

/// The folder where the person can put a dictionary, as a reply.
fn dictionary_folder(open: &mut decker_session::OpenDocument) -> (Reply, Option<decker_session::Done>) {
    let reply = open.dictionary_folder().map_or_else(
        || Reply::Failed("decker has no settings folder on this computer".to_string()),
        |folder| Reply::Path(folder.display().to_string()),
    );
    (reply, None)
}

impl Host {
    /// Answers a call about spelling. Any other call is given back (`Err`), for the rest
    /// of the host to answer.
    pub(crate) fn spelling_call(&self, call: Call) -> Result<Reply, Call> {
        if let Some(session) = spelling_session(&call).filter(|session| self.is_presentation(*session)) {
            return self.spelling_slides_call(session, call);
        }
        let (session, answer) = match call {
            Call::Suggest { session, at: SpellPlace::Document(at) } => {
                (session, self.change_for(session, move |open| (Reply::Suggestions(open.suggestions(&at)), None)))
            }
            Call::ReplaceWord { session, at: SpellPlace::Document(at), with } => {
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
            Call::NextMisspelt { session, forward } => (session, self.change_for(session, next_misspelt(forward))),
            Call::Squiggles { session, first, last } => {
                (session, self.change_for(session, move |open| (Reply::Squiggles(open.squiggles(first, last)), None)))
            }
            Call::DictionaryFolder { session } => (session, self.change_for(session, dictionary_folder)),
            Call::Suggest { session, .. } | Call::ReplaceWord { session, .. } => {
                (session, Some(Reply::Failed("A place in a presentation names no text of a document.".to_string())))
            }
            other => return Err(other),
        };
        Ok(answer.unwrap_or_else(|| unknown(session)))
    }

    /// Runs something that changes what is misspelled without changing the document, then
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

/// The session a spelling call names; `None` for any other call.
fn spelling_session(call: &Call) -> Option<SessionId> {
    match call {
        Call::Suggest { session, .. }
        | Call::ReplaceWord { session, .. }
        | Call::IgnoreWordOnce { session, .. }
        | Call::IgnoreWordInDocument { session, .. }
        | Call::AddWordToDictionary { session, .. }
        | Call::SetSpelling { session, .. }
        | Call::Languages { session }
        | Call::Squiggles { session, .. }
        | Call::DictionaryFolder { session } => Some(*session),
        _ => None,
    }
}
