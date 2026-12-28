//! The chapters that are open alone, in windows of their own.
//!
//! `Open` on the file of a chapter opens that chapter: the session finds its document and cuts it
//! out (`decker-session`, `open/alone.rs`). What is left for here:
//!
//! - A chapter inside a `.dkw` file has a path too, `thesis.dkw/chapters/tank.md`. The windows of
//!   one program share the working folder and the lock of the file; it is let go when the last of
//!   them closes.
//! - What is written of the document as another file (a PDF, a Typst project, Word…) is made of the
//!   whole document, with the chapter as its window has it.
//! - What changes every chapter at once is refused, with a sentence that says where it is done.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use decker_container::{full_path, Home, Kind, Working};
use decker_history::{HistoryError, Signer, VersionId, Versions};
use decker_session::{ChapterAt, Event, Folder, OpenDocument};
use serde::Serialize;
use ts_rs::TS;

use crate::files::locked;
use crate::host::{Host, Question};
use crate::messages::{Call, Reply, SessionId};
use crate::versions;

/// Which chapter was opened, when it is a chapter alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct OpenedChapter {
    /// Its file, from the folder of the document: `chapters/tank.md`.
    pub file: String,
    /// What to open to have the whole document: the file of its text, or the `.dkw` file.
    pub main: String,
}

/// The chapters that have windows of their own, by session: the folder of the document and the file.
/// A list apart from that of the sessions, since it is asked on the threads of the sessions, which a
/// caller may be waiting for with that list locked.
#[derive(Debug, Default)]
pub(crate) struct OpenAlone(Mutex<HashMap<SessionId, (PathBuf, String)>>);

impl OpenAlone {
    /// Notes that a chapter of the document in `folder` has a window.
    pub(crate) fn opened(&self, session: SessionId, folder: &Path, file: &str) {
        locked(&self.0).insert(session, (full_path(folder), file.to_string()));
    }

    /// Forgets a window that was closed.
    pub(crate) fn closed(&self, session: SessionId) {
        locked(&self.0).remove(&session);
    }

    /// Leaves the chapters that have a window here out of what a document says it read again: the
    /// person saved them there, and each of those windows tells of what someone else did to it.
    pub(crate) fn without_ours(&self, folder: &Path, event: Event) -> Event {
        let Event::ChaptersRead(files) = event else { return event };
        let (folder, alone) = (full_path(folder), locked(&self.0));
        let ours = |file: &String| alone.values().any(|(of, name)| *of == folder && name == file);
        Event::ChaptersRead(files.into_iter().filter(|file| !ours(file)).collect())
    }
}

impl From<ChapterAt> for OpenedChapter {
    /// A chapter of a document that is a folder.
    fn from(at: ChapterAt) -> OpenedChapter {
        OpenedChapter { file: at.file, main: at.main.display().to_string() }
    }
}

/// The `.dkw` file that a path goes into, and the rest of the path; `None` when it goes into none.
pub(crate) fn inside_file(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let file =
        path.ancestors().skip(1).find(|above| Kind::of_path(above) == Some(Kind::Document) && above.is_file())?;
    Some((file.to_path_buf(), path.strip_prefix(file).ok()?.to_path_buf()))
}

/// What a path names, the same for each way to name it: the file of the text of a document that is
/// a folder, the `.dkw` file, or the file of a chapter in either.
///
/// ```
/// use decker_host::place_of;
///
/// let home = tempfile::tempdir()?;
/// std::fs::write(home.path().join("document.md"), "Deep water.\n")?;
/// assert_eq!(place_of(home.path()), place_of(&home.path().join("document.md")));
/// # Ok::<(), std::io::Error>(())
/// ```
#[must_use]
pub fn place_of(path: &Path) -> PathBuf {
    match inside_file(path) {
        Some((file, inside)) => full_path(&file).join(inside),
        None if Home::of(path).is_file() => full_path(path),
        None => full_path(Folder::at(path).file()),
    }
}

impl Host {
    /// The path that opens a chapter of the document at `path` alone, or a sentence. The document is
    /// read from its files, whether it is open or not.
    pub(crate) fn chapter_path(&self, path: &Path, name: &str) -> Result<String, String> {
        let is_file = Home::of(path).is_file();
        let copy = if is_file { Some(self.private_copy(path)?) } else { None };
        let folder = copy.as_ref().map_or(path, |copy| copy.folder());
        let (open, _) = OpenDocument::open(folder, "").map_err(|error| error.to_string())?;
        let file = open.chapter_file(name)?;
        let above = if is_file { path.to_path_buf() } else { open.folder().path().to_path_buf() };
        // Name by name, for the separators of the system.
        Ok(file.split('/').fold(above, |path, name| path.join(name)).display().to_string())
    }

    /// Opens a chapter of a `.dkw` file, whose file in the archive is `inside`.
    pub(crate) fn open_chapter_in(&self, file: &Path, inside: &Path, author: &str) -> Reply {
        let shared = self.working_on(file);
        let working = match shared {
            Some(working) => working,
            None => match self.unpacked(file) {
                Ok(working) => Arc::new(Mutex::new(working)),
                Err(why) => return Reply::Failed(why),
            },
        };
        let path = locked(&working).folder().join(inside);
        let mut reply = self.open_document(&path.display().to_string(), author);
        match &mut reply {
            Reply::Opened { session, chapter: Some(chapter), .. } => {
                chapter.main = file.display().to_string();
                locked(&self.files).insert(*session, Arc::clone(&working));
                if !self.viewing {
                    self.watch_file(*session, working);
                }
            }
            // It is no chapter, or could not be read.
            other => {
                if let Reply::Opened { session, .. } = other {
                    self.call(Call::Close { session: *session });
                    *other = Reply::Failed(format!("{} is no chapter of {}.", inside.display(), file.display()));
                }
                self.let_go(&working);
            }
        }
        reply
    }

    /// The working folder of a file whose chapters alone are open in this program.
    pub(crate) fn open_by_chapters(&self, file: &Path) -> Option<Arc<Mutex<Working>>> {
        let working = self.working_on(file)?;
        let shared: Vec<SessionId> = {
            let files = locked(&self.files);
            files.iter().filter(|(_, other)| Arc::ptr_eq(other, &working)).map(|(session, _)| *session).collect()
        };
        shared.into_iter().all(|session| self.is_chapter(session)).then_some(working)
    }

    /// Opens the whole document of a file whose chapters are open: their windows go on.
    pub(crate) fn open_beside_chapters(&self, working: Arc<Mutex<Working>>, author: &str) -> Reply {
        let folder = locked(&working).folder().display().to_string();
        let reply = self.open_document(&folder, author);
        if let Reply::Opened { session, .. } = &reply {
            locked(&self.files).insert(*session, Arc::clone(&working));
            self.watch_file(*session, working);
        }
        reply
    }

    /// The working folder of a file that a window of this program has open.
    fn working_on(&self, file: &Path) -> Option<Arc<Mutex<Working>>> {
        let file = full_path(file);
        let open: Vec<_> = locked(&self.files).values().cloned().collect();
        open.into_iter().find(|working| full_path(locked(working).file()) == file)
    }

    /// Lets a working folder go, unless another window has it.
    pub(crate) fn let_go(&self, working: &Arc<Mutex<Working>>) {
        let shared = locked(&self.files).values().any(|other| Arc::ptr_eq(other, working));
        if !shared {
            locked(working).finish();
        }
    }

    /// Whether a session is a chapter open alone.
    pub(crate) fn is_chapter(&self, session: SessionId) -> bool {
        self.chapter_of(session).is_some()
    }

    /// Has a question answered about the whole document: in the window of a chapter, the document is
    /// read for this answer, with the chapter as it is there; and typeset, when `pages` says so.
    pub(crate) fn about_whole(
        &self,
        session: SessionId,
        pages: bool,
        question: impl FnOnce(&OpenDocument) -> Reply + Send + 'static,
    ) -> Question {
        if !self.is_chapter(session) {
            return Box::new(question);
        }
        let engine = Arc::clone(&self.engine);
        Box::new(move |open| match open.whole() {
            Ok(mut whole) => {
                if pages {
                    whole.refresh(&engine);
                }
                question(&whole)
            }
            Err(error) => Reply::Failed(error.to_string()),
        })
    }

    /// Refuses the calls that change every chapter at once in the window of one.
    pub(crate) fn chapter_guard(&self, call: &Call) -> Option<Reply> {
        let (session, what) = match call {
            Call::Receive { session, .. } => (session, "receive changes"),
            Call::MergeWord { session, .. } => (session, "merge a Word file"),
            Call::Choose { session, .. } => (session, "choose between two versions"),
            Call::SaveAs { session, .. } => (session, "save the document under another name"),
            _ => return None,
        };
        self.is_chapter(*session).then(|| {
            Reply::Failed(format!("Could not {what} here: only a chapter is open. Do it in the main document."))
        })
    }
}

/// Brings the chapter that is open alone back as it was in a version; the other files stay as they
/// are. As for a whole document, nothing is lost: what there is now is a version first.
pub(crate) fn restore(open: &OpenDocument, file: &str, version: &VersionId, signer: &Signer) -> Reply {
    let folder = open.folder();
    let restored = || -> Result<bool, HistoryError> {
        let versions = Versions::start(folder.path())?;
        let wanted = versions::wanted(&versions, version)?;
        if versions.file_at(version, file)?.is_none() {
            return Ok(false);
        }
        let day = versions::day_of(&wanted);
        versions.save(&format!("Before restoring {file} from the version of {day}"), signer)?;
        versions.restore_file(version, file)?;
        versions.save(&format!("Restored {file} from the version of {day}"), signer)?;
        Ok(true)
    };
    match restored() {
        Ok(true) => versions::listed(folder),
        Ok(false) => Reply::Failed(format!("This version has no {file}.")),
        Err(error) => Reply::Failed(error.to_string()),
    }
}
