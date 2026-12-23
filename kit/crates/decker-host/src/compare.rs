//! What changed between two versions of an open presentation, or since one: the call of the
//! Versions panel of decker Stage. (A document is compared by its text, which then shows the
//! changes as tracked ones: `versions.rs`.)
//!
//! A version is read as a presentation of its own, in a folder of the area made for the time of
//! the call: the slides of a version are drawn with the pictures and the notations of that
//! version. Only a copy of the present state is taken on the thread of the session; the rest,
//! which takes a moment, keeps no key waiting.

use std::path::{Path, PathBuf};

use decker_container::Scratch;
use decker_history::{VersionId, Versions};
use decker_session::{compare_states, OpenPresentation, SlidesAt};

use crate::host::Host;
use crate::messages::{Reply, SessionId};

/// A state read, with the folder its files are in; `None` for the state that is open.
type State = (SlidesAt, Option<Scratch>);

impl Host {
    /// The slides that changed from a version to another, or, without one, to the presentation
    /// as it is now, what is not saved included.
    pub(crate) fn compare_slides(&self, session: SessionId, version: &VersionId, later: Option<&VersionId>) -> Reply {
        let now = move |open: &mut OpenPresentation| (open.folder().path().to_path_buf(), open.as_now());
        let answered = self.ask_slides_later(session, now).and_then(|answer| answer.recv().ok());
        let Some((folder, now)) = answered else {
            return Reply::Failed("The presentation was closed.".to_string());
        };
        let states = self.version_slides(&folder, version).and_then(|before| {
            let after = later.map_or(Ok((now, None)), |later| self.version_slides(&folder, later))?;
            Ok((before, after))
        });
        match states {
            // Both folders are there until the pages are made.
            Ok((before, after)) => Reply::SlidesCompared(Box::new(compare_states(&self.engine, &before.0, &after.0))),
            Err(why) => Reply::Failed(why),
        }
    }

    /// The presentation as it was in a version.
    ///
    /// # Errors
    ///
    /// A sentence: there is no such version, or it cannot be read.
    fn version_slides(&self, folder: &Path, version: &VersionId) -> Result<State, String> {
        let scratch = Scratch::new(&self.area).map_err(|error| error.to_string())?;
        let place: PathBuf = scratch.folder().to_path_buf();
        let written = Versions::start(folder).and_then(|versions| versions.write_to(version, &place));
        written.map_err(|error| error.to_string())?;
        let (open, _) = OpenPresentation::open(&place, "").map_err(|error| error.to_string())?;
        Ok((open.as_now(), Some(scratch)))
    }
}
