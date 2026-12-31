//! Documents and presentations kept as one file (`.dkw`, `.dks`).
//!
//! The sessions only know folders. This is the thin layer that lets a person name a file
//! wherever they name a folder (`decker_container` holds the pieces):
//!
//! - **Opening** a file unpacks it into a working folder, locks it, and opens the session
//!   on that folder. `Reply::Opened` says which folder, for the pictures and the videos.
//! - **Saving**, saving as, and what someone else writes meanwhile are in `saving.rs`.
//! - **Closing** removes the working folder when it holds nothing the file does not.
//! - **Making** a file (`Create`, `CreatePresentation`, `Import`, `Join`, `SaveAs`) makes
//!   the folder in the place the working folders are kept and packs it, so that a new
//!   document is the same thing whether it is a folder or a file.
//!
//! A drawing of a document is opened as a folder inside the working folder; saving it
//! packs the file of its document.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use decker_container::{
    recover, recovered_name, ContainerError, Home, KeptWork, Kind, LeftPlaces, OnlyWindow, Working,
};
use decker_history::Access;
use decker_session::{create_exam, create_presentation_with, Folder};

use crate::chapter::inside_file;
use crate::host::Host;
use crate::messages::{Call, Reply, SessionId};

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

/// Locks a mutex, taking it even when a thread that panicked left it: the data is still good.
pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Host {
    /// Answers the calls that name a file, or that a file changes the meaning of. Any other
    /// call is given back (`Err`), for the sessions to answer as they answer for folders.
    pub(crate) fn file_call(&self, call: Call) -> Result<Reply, Call> {
        let is_file = |path: &str| self.is_file(path);
        let reply = match call {
            Call::Open { path, author } if is_file(&path) => {
                self.tidy_once();
                self.open_file(Path::new(&path), &author)
            }
            Call::Open { path, author } => {
                self.tidy_once();
                if let Some((file, inside)) = inside_file(Path::new(&path)) {
                    return Ok(self.open_chapter_in(&file, &inside, &author));
                }
                return Err(Call::Open { path, author });
            }
            Call::Create { path, title, locale, exam, .. } if is_file(&path) => {
                let starting = decker_layout::starting_for(&locale);
                self.make_document_file(&path, |folder| {
                    let create = if exam { create_exam } else { Folder::create_with };
                    create(folder, &title, &starting).map(|_| ()).map_err(|error| error.to_string())
                })
            }
            Call::CreatePresentation { path, title, theme, locale } if is_file(&path) => {
                let starting = decker_layout::starting_for(&locale);
                self.make_file(&path, Kind::Presentation, |folder| {
                    create_presentation_with(folder, &title, &theme, &starting)
                        .map(|_| ())
                        .map_err(|error| Failure::Said(error.to_string()))
                })
            }
            Call::Import { source, path } if is_file(&path) => self.import_into_file(&source, &path),
            Call::Join { place, path, key } if is_file(&path) => self.join_into_file(&place, &path, &key),
            Call::SaveAs { session, path, go_on } => self.save_as(session, &path, go_on),
            Call::SaveOver { session } => self.save_over(session),
            Call::Reload { session } => self.reread(session),
            Call::Recover { session, take: false } => self.drop_earlier(session),
            Call::Close { session } => self.close_with_file(session),
            Call::LeftAt { session } => self.left_at(session),
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Why a file was not opened. What is whole in a damaged one is saved in a new file beside it, for the
    /// person to open: work saved in the damaged one would make the loss final. The new file is made once.
    fn not_opened(&self, file: &Path, error: &ContainerError) -> String {
        if self.viewing || !matches!(error, ContainerError::Damaged { .. }) {
            return error.to_string();
        }
        let target = recovered_name(file);
        match recover(&self.area, file, &target) {
            Ok(done) => format!("{error} {done}"),
            Err(ContainerError::Taken { path }) => {
                format!("{error} What could be read may already be in {path}. To recover it again, rename that file.")
            }
            Err(why) => {
                log::warn!("nothing recovered from {}: {why}", file.display());
                format!("{error} Nothing could be recovered from it.")
            }
        }
    }

    /// Once per run, removes the working folders a crash left with nothing unsaved in them, the
    /// unsaved work of documents that have been gone for long, and the places noted long ago.
    fn tidy_once(&self) {
        if !self.swept.swap(true, std::sync::atomic::Ordering::Relaxed) {
            self.area.sweep();
            KeptWork::beside(&self.area).sweep();
            LeftPlaces::beside(&self.area).sweep();
        }
    }

    /// Where the unsaved work of documents that are folders is kept; `None` for an app that only
    /// looks at files, which has none and takes none.
    pub(crate) fn kept_work(&self) -> Option<KeptWork> {
        (!self.viewing).then(|| KeptWork::beside(&self.area))
    }

    /// Makes the caller the only one with a text that is in a folder, as long as it keeps what is given.
    /// An app that only looks at files does not ask, and stops nobody.
    pub(crate) fn held_text(&self, text: &Path, shown: &Path) -> Result<Option<OnlyWindow>, ContainerError> {
        self.kept_work().map_or(Ok(None), |kept| kept.hold(text, shown))
    }

    /// Notes what a session holds from now on; what it held before is let go.
    pub(crate) fn note_held(&self, session: SessionId, held: Option<OnlyWindow>) {
        let mut all = locked(&self.held);
        match held {
            Some(held) => all.insert(session, held),
            None => all.remove(&session),
        };
    }

    /// Has a session that is to open hold its text; the reply that refuses it when a window has it already.
    pub(crate) fn hold(&self, session: SessionId, text: &Path, shown: &Path) -> Result<(), Reply> {
        let held = self.held_text(text, shown).map_err(|busy| Reply::Failed(busy.to_string()))?;
        self.note_held(session, held);
        Ok(())
    }

    /// Lets other windows open what a session had.
    pub(crate) fn let_other_windows(&self, session: SessionId) {
        self.note_held(session, None);
    }

    /// Unpacks a file in a working folder and locks it; a sentence when it cannot be.
    pub(crate) fn unpacked(&self, file: &Path) -> Result<Working, String> {
        let working = if self.viewing { Working::view(&self.area, file) } else { Working::open(&self.area, file) };
        working.map_err(|error| self.not_opened(file, &error))
    }

    /// Unpacks a file to be looked at, open somewhere or not; the copy goes with what is given.
    pub(crate) fn private_copy(&self, file: &Path) -> Result<Working, String> {
        Working::view(&self.area, file).map_err(|error| self.not_opened(file, &error))
    }

    /// Opens a `.dkw` or `.dks` file: unpacks it, and opens the session on the working folder.
    fn open_file(&self, file: &Path, author: &str) -> Reply {
        if let Some(working) = self.open_by_chapters(file) {
            return self.open_beside_chapters(working, author);
        }
        let mut working = match self.unpacked(file) {
            Ok(working) => working,
            Err(why) => return Reply::Failed(why),
        };
        let folder = working.folder().display().to_string();
        let mut reply = match working.kind() {
            Kind::Layouts => Reply::Failed(format!(
                "{} holds layouts, not slides. Apply the layouts to a presentation, or start a new presentation \
                 from them.",
                file.display()
            )),
            Kind::Document => self.open_document(&folder, author),
            Kind::Presentation => self.open_presentation(&folder, author),
        };
        match &mut reply {
            Reply::Opened { session, recovery, .. } => {
                log::info!("s{} is the {:?} of {}", session.0, working.kind(), working.file().display());
                // Work that an earlier run wrote in the folder and not in the file (a picture, the
                // notations, a save that stopped half way) is as unsaved as a recovery copy.
                // That of a chapter's own window is not: the document says where it is.
                let left = working.has_earlier_work() && working.has_changed_files();
                *recovery = *recovery || (left && self.offer_folder(*session));
                let working = Arc::new(Mutex::new(working));
                locked(&self.files).insert(*session, Arc::clone(&working));
                if !self.viewing {
                    self.watch_file(*session, working);
                }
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

    /// Whether a document at a path is a file, by its ending, and not a folder.
    pub(crate) fn is_file(&self, path: &str) -> bool {
        Home::of(Path::new(path)).is_file()
    }

    /// Makes a new document file, whose content `make` writes in a folder.
    pub(crate) fn make_document_file(&self, path: &str, make: impl FnOnce(&Path) -> Result<(), String>) -> Reply {
        self.make_file(path, Kind::Document, |folder| make(folder).map_err(Failure::Said))
    }

    /// Reads a file of another format as a new document or presentation file.
    fn import_into_file(&self, source: &str, path: &str) -> Reply {
        let format = decker_convert::SourceFormat::of(Path::new(source));
        let presentation = format.is_some_and(decker_convert::SourceFormat::is_presentation);
        let kind = if presentation { Kind::Presentation } else { Kind::Document };
        let mut problems = Vec::new();
        let made = self.make_file(path, kind, |folder| {
            let read = if presentation {
                decker_convert::import_presentation(Path::new(source), folder, false).map(|(_, problems)| problems)
            } else {
                decker_convert::import(Path::new(source), folder).map(|(_, problems)| problems)
            };
            read.map(|found| problems = found).map_err(|error| Failure::Said(error.to_string()))
        });
        if matches!(made, Reply::Done) {
            Reply::Imported(problems)
        } else {
            made
        }
    }

    /// Makes a file of a shared document, with its history.
    fn join_into_file(&self, place: &str, path: &str, key: &Access) -> Reply {
        let joined = |folder: &Path| match decker_history::Versions::join(place, folder, key) {
            Ok(_) => {
                self.agreed(place, Path::new(path));
                Ok(())
            }
            Err(decker_history::HistoryError::Access) => Err(Failure::NeedsKey),
            Err(error) => Err(Failure::Said(error.to_string())),
        };
        self.make_file(path, Kind::Document, joined)
    }

    /// The file a session was opened from, with the session of the document it belongs to:
    /// a drawing belongs to the document that holds it.
    pub(crate) fn owner_of(&self, session: SessionId) -> Option<(SessionId, Arc<Mutex<Working>>)> {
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

    /// Closes a session; the working folder of its file goes with it when it holds nothing
    /// unsaved.
    fn close_with_file(&self, session: SessionId) -> Reply {
        let reply = self.dispatch_in_folder(Call::Close { session });
        locked(&self.drawings).remove(&session);
        // Once its thread has ended: it wrote what was not saved.
        self.let_other_windows(session);
        // In a statement of its own, so that the list is free again for `let_go`.
        let working = locked(&self.files).remove(&session);
        if let Some(working) = working {
            self.let_go(&working);
        }
        reply
    }
}

/// A sentence when the ending of `path` is not the one of files of `kind`.
pub(crate) fn wrong_ending(path: &str, kind: Kind) -> Option<String> {
    match Kind::of_path(Path::new(path)) {
        Some(found) if found == kind => None,
        _ => {
            let what = match kind {
                Kind::Document => "A document",
                Kind::Presentation => "A presentation",
                Kind::Layouts => "A layout file",
            };
            Some(format!("Could not save {path}. {what} needs a name that ends in .{}.", kind.extension()))
        }
    }
}
