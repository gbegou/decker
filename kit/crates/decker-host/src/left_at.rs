//! Going on where a document was left: the place of the caret is noted when the document is saved
//! and when it is closed, on this computer only (`decker_container::LeftPlaces`), and the window
//! asks for it at the next opening.

use std::path::PathBuf;

use decker_container::LeftPlaces;
use decker_session::LeftAt;

use crate::files::locked;
use crate::host::Host;
use crate::messages::{Call, Reply, SessionId};

impl Host {
    /// Notes where the person is, before a call that saves or closes a document. An app that only
    /// looks at files notes nothing.
    pub(crate) fn note_place(&self, call: &Call) {
        let (Call::Save { session } | Call::Close { session }) = call else { return };
        if self.viewing {
            return;
        }
        let Some(Some(place)) = self.ask_for(*session, decker_session::OpenDocument::left_at) else { return };
        let Some(document) = self.home_of(*session) else { return };
        if let Err(error) = LeftPlaces::beside(&self.area).note(&document, &place) {
            log::warn!("s{}: where it was left is not kept: {error}", session.0);
        }
    }

    /// Where the document was left the last time, as it is now: see [`Call::LeftAt`].
    pub(crate) fn left_at(&self, session: SessionId) -> Reply {
        let place = self.home_of(session).and_then(|home| LeftPlaces::beside(&self.area).of::<LeftAt>(&home));
        let found = place.and_then(|place| self.ask_for(session, move |open| open.found_again(&place)));
        Reply::LeftAt(found.flatten())
    }

    /// What a document is known by from one opening to the next: its file, or its text when it is a
    /// folder, or the file of the chapter that is open alone.
    fn home_of(&self, session: SessionId) -> Option<PathBuf> {
        let folder =
            self.ask_for(session, |open| (open.folder().path().to_path_buf(), open.folder().file().to_path_buf()));
        let (folder, text) = folder?;
        if let Some(chapter) = self.chapter_of(session) {
            return Some(folder.join(chapter));
        }
        let packed = locked(&self.files).get(&session).cloned();
        Some(packed.map_or(text, |working| locked(&working).file().to_path_buf()))
    }
}
