//! The spell checking calls for a presentation: the same calls as for a document
//! (`spelling.rs`), answered by its session.
//!
//! What is misspelled comes with each slides delta. The actions that change what is
//! misspelled without changing the presentation say so to the session (the `true` of
//! `change_slides`), which then sends a new delta.

use decker_session::OpenPresentation;
use decker_spell::SpellError;

use crate::host::Host;
use crate::messages::{Call, Reply, SessionId};
use crate::spelling::SpellPlace;

/// `Reply::Done`, or `Reply::Failed` with what went wrong.
fn done_or_failed(result: Result<(), SpellError>) -> Reply {
    result.map_or_else(|error| Reply::Failed(error.to_string()), |()| Reply::Done)
}

/// A place of a presentation, or `None` when the place is in a document.
fn slide_place(at: SpellPlace) -> Option<(decker_slides::SlideSite, usize)> {
    match at {
        SpellPlace::Slide { site, offset } => Some((site, offset)),
        SpellPlace::Document(_) => None,
    }
}

/// Why a document's place cannot be used on a presentation.
fn wrong_place() -> Reply {
    Reply::Failed("A place in a document names no text of a presentation.".to_string())
}

impl Host {
    /// Answers a spelling call that names a presentation. Any other call is given back.
    pub(crate) fn spelling_slides_call(&self, session: SessionId, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Suggest { at, .. } => match slide_place(at) {
                Some((site, offset)) => self
                    .change_slides(session, move |open| (Reply::Suggestions(open.suggestions(&site, offset)), false)),
                None => wrong_place(),
            },
            Call::ReplaceWord { at, with, .. } => match slide_place(at) {
                Some((site, offset)) => {
                    self.change_slides(session, move |open| match open.replace_word(&site, offset, &with) {
                        Ok(()) => (Reply::Done, true),
                        Err(error) => (Reply::Failed(error.to_string()), false),
                    })
                }
                None => wrong_place(),
            },
            Call::IgnoreWordOnce { word, .. } => self.changing_misspelt_slides(session, move |open| {
                open.ignore_word_once(&word);
                Reply::Done
            }),
            Call::IgnoreWordInDocument { word, .. } => self
                .changing_misspelt_slides(session, move |open| done_or_failed(open.ignore_word_in_presentation(&word))),
            Call::AddWordToDictionary { word, .. } => {
                self.changing_misspelt_slides(session, move |open| done_or_failed(open.add_word_to_dictionary(&word)))
            }
            Call::SetSpelling { on, .. } => self.changing_misspelt_slides(session, move |open| {
                open.set_spelling(on);
                Reply::Done
            }),
            Call::Languages { .. } => {
                self.change_slides(session, |open| (Reply::Languages(open.languages_used()), false))
            }
            Call::Squiggles { first, last, .. } => {
                self.change_slides(session, move |open| (Reply::SlideSquiggles(open.squiggles(first, last)), false))
            }
            Call::DictionaryFolder { .. } => self.change_slides(session, |open| {
                let reply = open.dictionary_folder().map_or_else(
                    || Reply::Failed("decker has no settings folder on this computer".to_string()),
                    |folder| Reply::Path(folder.display().to_string()),
                );
                (reply, false)
            }),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Runs something that changes what is misspelled without changing the presentation; the
    /// session then sends a new delta so that the window sees it.
    fn changing_misspelt_slides(
        &self,
        session: SessionId,
        change: impl FnOnce(&mut OpenPresentation) -> Reply + Send + 'static,
    ) -> Reply {
        self.change_slides(session, move |open| (change(open), true))
    }
}
