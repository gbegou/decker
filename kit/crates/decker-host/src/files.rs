//! Documents and presentations kept as one file (`.dkw`, `.dks`).
//!
//! The sessions only know folders. This is the thin layer that lets a person name a file
//! wherever they name a folder (`decker_container` holds the pieces):
//!
//! - **Opening** a file unpacks it into a working folder, locks it, and opens the session
//!   on that folder. `Reply::Opened` says which folder, for the pictures and the videos.
//! - **Saving** (`Save`, and what keeps versions or shares them) lets the session write
//!   the folder, then packs the folder over the file. If someone else changed the file
//!   meanwhile, nothing is written: the window is told ([`Event::FileChanged`]) and asks
//!   the person, who may [`Call::SaveOver`], save a copy elsewhere, or go on working.
//! - **Closing** removes the working folder when it holds nothing the file does not.
//! - **Making** a file (`Create`, `CreatePresentation`, `Import`, `Join`, `SaveAs`) makes
//!   the folder in the place the working folders are kept and packs it, so that a new
//!   document is the same thing whether it is a folder or a file.
//!
//! A drawing of a document is opened as a folder inside the working folder; saving it
//! packs the file of its document.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use decker_container::{ContainerError, Home, Kind, Working};
use decker_history::Access;
use decker_session::{create_presentation, Event, Folder, Request};

use crate::host::Host;
use crate::messages::{Call, Push, Reply, SessionId};

/// Why a new file could not be made: a sentence, or the shared place wants a key.
pub(crate) enum Failure {
    /// What went wrong, for the person.
    Said(String),
    /// The shared place asks who is there (see [`Reply::NeedsKey`]).
    NeedsKey,
}

impl From<ContainerError> for Failure {
    /// The sentence of the error.
    fn from(error: ContainerError) -> Failure {
        Failure::Said(error.to_string())
    }
}

impl Failure {
    /// The reply that says it.
    fn reply(self) -> Reply {
        match self {
            Failure::Said(why) => Reply::Failed(why),
            Failure::NeedsKey => Reply::NeedsKey,
        }
    }
}

/// The session a call saves, when what it does must end with the file packed: the saving
/// itself, and the calls that add versions to the history, which the file carries.
pub(crate) fn repacked_by(call: &Call) -> Option<SessionId> {
    match call {
        Call::Save { session }
        | Call::SaveVersion { session, .. }
        | Call::RestoreVersion { session, .. }
        | Call::ShareWith { session, .. }
        | Call::Send { session, .. }
        | Call::Receive { session, .. } => Some(*session),
        _ => None,
    }
}

/// The reply when the session could not write its own files. Why it could not was said to the
/// window by the session itself.
fn not_saved() -> Reply {
    Reply::Failed("the changes could not be written on the disk: nothing was saved".to_string())
}

/// Locks a mutex, taking it even when a thread that panicked left it: the data is still good.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Host {
    /// Answers the calls that name a file, or that a file changes the meaning of. Any other
    /// call is given back (`Err`), for the sessions to answer as they answer for folders.
    pub(crate) fn file_call(&self, call: Call) -> Result<Reply, Call> {
        let is_file = |path: &str| Home::of(Path::new(path)).is_file();
        let reply = match call {
            Call::Open { path, author } if is_file(&path) => self.open_file(Path::new(&path), &author),
            Call::Create { path, title, locale } if is_file(&path) => {
                let starting = decker_layout::starting_for(&locale);
                self.make_file(&path, Kind::Document, |folder| {
                    Folder::create_with(folder, &title, &starting)
                        .map(|_| ())
                        .map_err(|error| Failure::Said(error.to_string()))
                })
            }
            Call::CreatePresentation { path, title, theme } if is_file(&path) => {
                self.make_file(&path, Kind::Presentation, |folder| {
                    create_presentation(folder, &title, &theme)
                        .map(|_| ())
                        .map_err(|error| Failure::Said(error.to_string()))
                })
            }
            Call::Import { source, path } if is_file(&path) => self.import_into_file(&source, &path),
            Call::Join { place, path, key } if is_file(&path) => self.join_into_file(&place, &path, &key),
            Call::SaveAs { session, path } => self.save_as(session, &path),
            Call::SaveOver { session } => self.save_over(session),
            Call::Close { session } => self.close_with_file(session),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Opens a `.dkw` or `.dks` file: unpacks it, and opens the session on the working folder.
    fn open_file(&self, file: &Path, author: &str) -> Reply {
        // Working folders a crash left, with nothing unsaved in them, are removed once per run.
        if !self.swept.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.area.sweep();
        }
        let working = if self.viewing { Working::view(&self.area, file) } else { Working::open(&self.area, file) };
        let mut working = match working {
            Ok(working) => working,
            Err(error) => return Reply::Failed(error.to_string()),
        };
        let folder = working.folder().display().to_string();
        let reply = match working.kind() {
            Kind::Layouts => Reply::Failed(format!(
                "{}: this file holds layouts, not slides. Apply it to a presentation, or start a new one from it.",
                file.display()
            )),
            Kind::Document => self.open_document(&folder, author),
            Kind::Presentation => self.open_presentation(&folder, author),
        };
        match &reply {
            Reply::Opened { session, .. } => {
                log::info!("s{} is the {:?} of {}", session.0, working.kind(), working.file().display());
                locked(&self.files).insert(*session, Arc::new(Mutex::new(working)));
            }
            // Nothing opened: nothing of the person's is in the working folder.
            _ => {
                working.finish();
            }
        }
        reply
    }

    /// Makes a new file of a kind: `make` fills an empty folder, which is packed as the file.
    pub(crate) fn make_file(&self, path: &str, kind: Kind, make: impl FnOnce(&Path) -> Result<(), Failure>) -> Reply {
        if let Some(wrong) = wrong_ending(path, kind) {
            return Reply::Failed(wrong);
        }
        match Working::create(&self.area, Path::new(path), kind, make) {
            Ok(()) => Reply::Done,
            Err(failure) => failure.reply(),
        }
    }

    /// Reads a file of another format as a new document or presentation file.
    fn import_into_file(&self, source: &str, path: &str) -> Reply {
        let format = decker_convert::SourceFormat::of(Path::new(source));
        let presentation = format.is_some_and(decker_convert::SourceFormat::is_presentation);
        let kind = if presentation { Kind::Presentation } else { Kind::Document };
        let mut remarks = Vec::new();
        let made = self.make_file(path, kind, |folder| {
            let read = if presentation {
                decker_convert::import_presentation(Path::new(source), folder).map(|(_, remarks)| remarks)
            } else {
                decker_convert::import(Path::new(source), folder).map(|(_, remarks)| remarks)
            };
            read.map(|found| remarks = found).map_err(|error| Failure::Said(error.to_string()))
        });
        if matches!(made, Reply::Done) {
            Reply::Imported(remarks)
        } else {
            made
        }
    }

    /// Makes a file of a shared document, with its history.
    fn join_into_file(&self, place: &str, path: &str, key: &Access) -> Reply {
        let joined = |folder: &Path| match decker_history::Versions::join(place, folder, key) {
            Ok(_) => Ok(()),
            Err(decker_history::HistoryError::Access) => Err(Failure::NeedsKey),
            Err(error) => Err(Failure::Said(error.to_string())),
        };
        self.make_file(path, Kind::Document, joined)
    }

    /// The file a session was opened from, with the session of the document it belongs to:
    /// a drawing belongs to the document that holds it.
    fn owner_of(&self, session: SessionId) -> Option<(SessionId, Arc<Mutex<Working>>)> {
        let owner = locked(&self.drawings).get(&session).copied().unwrap_or(session);
        locked(&self.files).get(&owner).map(|working| (owner, Arc::clone(working)))
    }

    /// Whether a session is a drawing of a document.
    pub(crate) fn is_drawing(&self, session: SessionId) -> bool {
        locked(&self.drawings).contains_key(&session)
    }

    /// The file a session was opened from; `None` for a folder. The consent to the macros
    /// of a document is given to this path, which stays the same from one opening to the
    /// next, rather than to the working folder.
    pub(crate) fn file_of(&self, session: SessionId) -> Option<std::path::PathBuf> {
        self.owner_of(session).map(|(_, working)| locked(&working).file().to_path_buf())
    }

    /// How the file of a session stands, for the diagnostics.
    pub(crate) fn file_state(&self, session: SessionId) -> Vec<(String, String)> {
        let Some((_, working)) = self.owner_of(session) else {
            return vec![("file".to_string(), "none: a folder".to_string())];
        };
        let working = locked(&working);
        vec![("file".to_string(), working.file().display().to_string()), ("container".to_string(), working.state())]
    }

    /// Waits until the session has done what it was sent before, a save asked a moment ago,
    /// and gives whether it still has changes that are not on the disk: a save it could not do.
    fn settled(&self, session: SessionId) -> bool {
        let presentation = || self.ask_slides_later(session, |open| open.is_modified())?.recv().ok();
        self.ask_for(session, |open| open.is_modified()).or_else(presentation).unwrap_or(false)
    }

    /// Packs the file of a session after the session saved: the reply of the call that
    /// saved is given back, or says why the file was not written.
    /// With `whole`, the call was to save all there is: changes that are left are a failure.
    pub(crate) fn repack(&self, session: SessionId, reply: Reply, whole: bool) -> Reply {
        let Some((owner, working)) = self.owner_of(session) else { return reply };
        if self.settled(session) && whole {
            return not_saved();
        }
        let saved = locked(&working).save();
        match saved {
            Ok(()) => reply,
            Err(error @ ContainerError::Changed { .. }) => {
                // The window asks the person what to do; the reply says it too, for the
                // callers that have no window (a script).
                (self.pusher)(Push { session: owner, event: Event::FileChanged });
                Reply::Failed(error.to_string())
            }
            Err(error) => Reply::Failed(error.to_string()),
        }
    }

    /// Saves over a file that someone else changed, because the person said so.
    fn save_over(&self, session: SessionId) -> Reply {
        let Some((_, working)) = self.owner_of(session) else { return Reply::Done };
        self.send(session, Request::Save);
        if self.settled(session) {
            return not_saved();
        }
        let saved = locked(&working).save_over();
        saved.map_or_else(|error| Reply::Failed(error.to_string()), |()| Reply::Done)
    }

    /// Closes a session; the working folder of its file goes with it when it holds nothing
    /// unsaved.
    fn close_with_file(&self, session: SessionId) -> Reply {
        let reply = self.dispatch_in_folder(Call::Close { session });
        locked(&self.drawings).remove(&session);
        if let Some(working) = locked(&self.files).remove(&session) {
            locked(&working).finish();
        }
        reply
    }

    /// Save as: saves the document or presentation, then keeps a copy where the person says:
    /// a file when the path ends in `.dkw` or `.dks`, a folder otherwise. A file or a folder
    /// becomes the other this way.
    fn save_as(&self, session: SessionId, path: &str) -> Reply {
        // The files must hold the document as the person sees it: the session saves, then the
        // file of the session is packed (the session does what it is sent in order).
        self.send(session, Request::Save);
        if self.settled(session) {
            // A copy made now would be of the text before the changes.
            return not_saved();
        }
        if let Some((_, working)) = self.owner_of(session) {
            match locked(&working).save() {
                Ok(()) => {}
                // The person is saving a copy because someone else changed the file: the copy
                // is what they asked for, and their file is left as it is.
                Err(ContainerError::Changed { .. }) => {}
                Err(error) => return Reply::Failed(error.to_string()),
            }
        }
        let Some((folder, kind)) = self.folder_and_kind(session) else { return crate::host::unknown(session) };
        let copied = match Home::of(Path::new(path)) {
            Home::File { path, kind: wanted } => {
                if wanted != kind {
                    return Reply::Failed(wrong_ending(&path.display().to_string(), kind).unwrap_or_default());
                }
                self.copy_to_file(session, &folder, &path, kind)
            }
            Home::Folder(path) => decker_container::copy_folder(&folder, &path),
        };
        copied.map_or_else(|error| Reply::Failed(error.to_string()), |()| Reply::Done)
    }

    /// Packs the folder of a session as a file for "Save as": a file that is there is replaced
    /// only if it is a decker file, and never the file the session is open from.
    fn copy_to_file(&self, session: SessionId, folder: &Path, target: &Path, kind: Kind) -> Result<(), ContainerError> {
        let taken = || ContainerError::Taken { path: target.display().to_string() };
        if target.exists() {
            let same = self.file_of(session).is_some_and(|open| target.canonicalize().is_ok_and(|full| full == open));
            if same || decker_container::peek(target).is_err() {
                return Err(taken());
            }
        }
        if let Some(parent) = target.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|error| ContainerError::io(parent, error))?;
        }
        decker_container::pack(folder, target, kind)
    }

    /// The folder the files of a session are in, and whether it holds a document or a
    /// presentation.
    fn folder_and_kind(&self, session: SessionId) -> Option<(std::path::PathBuf, Kind)> {
        if let Some(folder) = self.ask_for(session, |open| open.folder().path().to_path_buf()) {
            return Some((folder, Kind::Document));
        }
        match self.ask_slides(session, Box::new(|open| Reply::Path(open.folder().path().display().to_string()))) {
            Reply::Path(folder) => Some((folder.into(), Kind::Presentation)),
            _ => None,
        }
    }
}

/// A sentence when the ending of `path` is not the one of files of `kind`.
fn wrong_ending(path: &str, kind: Kind) -> Option<String> {
    match Kind::of_path(Path::new(path)) {
        Some(found) if found == kind => None,
        _ => {
            let what = match kind {
                Kind::Document => "A document",
                Kind::Presentation => "A presentation",
                Kind::Layouts => "A set of layouts",
            };
            Some(format!("{path}: {what} is saved as a .{} file.", kind.extension()))
        }
    }
}
