//! Going on with a copy: what a window does after "Save as".
//!
//! The session stays the same one, with what can be undone, what is selected and the windows that
//! show it; only the place of its files changes. Opening the copy as a new document would lose all
//! that: a person who saves under another name in the middle of their work expects nothing to move.

use std::path::Path;
use std::sync::{Arc, Mutex};

use decker_container::{Home, Kind, Working};
use decker_session::{Done, Folder};

use crate::files::locked;
use crate::host::Host;
use crate::messages::{Reply, SessionId};

impl Host {
    /// Has a session go on with the copy at `path`, just made of its state `revision`: the file is
    /// unpacked and locked as when it is opened, and the one the session came from is let go.
    pub(crate) fn go_on(&self, session: SessionId, path: &Path, kind: Kind, revision: u64) -> Reply {
        let taken = match Home::of(path) {
            Home::Folder(_) => {
                let own = if kind == Kind::Presentation { Folder::of_presentation(path) } else { Folder::at(path) };
                self.held_text(own.file(), own.path()).map(|held| (None, held))
            }
            Home::File { path, .. } => Working::open(&self.area, &path).map(|working| (Some(working), None)),
        };
        let (working, held) = match taken {
            Ok(taken) => taken,
            Err(error) => return Reply::Failed(format!("The copy was saved, but could not be opened. {error}")),
        };
        let folder = working.as_ref().map_or(path, Working::folder).to_path_buf();
        let place = folder.display().to_string();
        // Work of an earlier run that nobody answered for stays with the original.
        self.forget_offer(session);
        if kind == Kind::Presentation {
            self.change_slides(session, move |open| {
                open.goes_on(&folder, revision);
                (Reply::Done, true)
            });
        } else {
            self.change_for(session, move |open| {
                open.goes_on(&folder, revision);
                ((), Some(Done { revision: open.revision(), caret: None }))
            });
        }
        self.note_held(session, held);
        let working = working.map(|working| Arc::new(Mutex::new(working)));
        let before = match &working {
            Some(working) => locked(&self.files).insert(session, Arc::clone(working)),
            None => locked(&self.files).remove(&session),
        };
        if let Some(working) = working {
            log::info!("s{} goes on with {}", session.0, locked(&working).file().display());
            self.watch_file(session, working);
        }
        if let Some(before) = before {
            self.let_go(&before);
        }
        Reply::Path(place)
    }
}
