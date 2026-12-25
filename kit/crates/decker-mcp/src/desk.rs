//! The documents the tools work on, by the path the person gave them.
//!
//! Every tool names its document by its path: a `.dkw` or `.dks` file, or a folder. A path
//! says which document it is in every program and after a restart, which a number would not.
//! The [`Desk`] finds the open session behind a path, and opens the document when none is.
//!
//! There are two kinds of desk. `decker mcp` on its own opens documents itself. An app gives
//! its assistants a desk over the documents its windows have open, and opens nothing for
//! them.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use decker_host::{Call, Host, OpenedKind, OpenedPlace, Reply, SessionId};
use decker_session::{ChapterAt, Done, OpenDocument, OpenPresentation, Settled};

use crate::access;
use crate::consent::Caller;
use crate::outcome::{refuse, Stop};

/// The open documents and presentations, for the tools.
pub struct Desk {
    /// The host that has them open.
    host: Host,
    /// Whether the desk may open a document that is not open yet.
    opens: bool,
    /// The sessions with work a crash left, for which nobody said yet whether to take it.
    undecided: Mutex<HashSet<SessionId>>,
    /// Whether the call the desk works for still waits for its answer.
    wanted: Box<dyn Fn() -> bool + Send + Sync>,
}

/// How often a wait looks whether the call is still wanted.
const LOOK: Duration = Duration::from_millis(100);

/// What a call to open found.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The document or presentation.
    pub opened: OpenedPlace,
    /// Whether it was opened by this very call.
    pub fresh: bool,
}

/// What was changed, for the answer of an editing tool.
pub type Changed<T> = Result<T, Stop>;

impl Desk {
    /// The desk of a server on its own: it opens what it is asked for.
    pub fn alone(host: Host) -> Desk {
        Desk { host, opens: true, undecided: Mutex::default(), wanted: Box::new(|| true) }
    }

    /// The desk of an app: only what its windows have open.
    pub fn of_windows(host: Host) -> Desk {
        Desk { host, opens: false, undecided: Mutex::default(), wanted: Box::new(|| true) }
    }

    /// Tells the desk how to know whether the call it works for is still wanted: it stops waiting
    /// for the pages when it is not.
    pub fn work_while(&mut self, wanted: impl Fn() -> bool + Send + Sync + 'static) {
        self.wanted = Box::new(wanted);
    }

    /// The host.
    pub fn host(&self) -> &Host {
        &self.host
    }

    /// Whether what is open is shown in windows, where the person sees it change.
    pub fn is_shown(&self) -> bool {
        !self.opens
    }

    /// The sessions waiting for a word on the work a crash left.
    fn undecided(&self) -> MutexGuard<'_, HashSet<SessionId>> {
        self.undecided.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The document that is open at a full path, if there is one.
    pub fn open_at(&self, path: &Path) -> Option<OpenedPlace> {
        let mut places = self.host.opened_places();
        if let Some(rank) = places.iter().position(|opened| opened.place == path) {
            return Some(places.swap_remove(rank));
        }
        // A folder may be named by the file in it, unless that file is one of its chapters.
        let folder = path.parent().filter(|_| ChapterAt::of(path).is_none())?;
        places.into_iter().find(|opened| opened.place == folder)
    }

    /// The document of a tool, opened if it has to be. It stops when a crash left work that
    /// nobody decided about.
    ///
    /// # Errors
    ///
    /// A refusal in words, or the question to ask when the path is outside the folders given.
    pub fn find(&self, caller: &Caller, document: &str) -> Result<OpenedPlace, Stop> {
        let found = self.open(caller, document)?;
        if self.undecided().contains(&found.opened.session) {
            return Err(refuse(
                "This document has work that was not saved when decker last stopped. Ask the person whether to keep \
                 it, then call `open_document` with `recovery` set to \"take\" or \"drop\".",
            ));
        }
        Ok(found.opened)
    }

    /// The document of a path, opened if it has to be, whatever a crash left.
    ///
    /// # Errors
    ///
    /// As [`Desk::find`].
    pub fn open(&self, caller: &Caller, document: &str) -> Result<Found, Stop> {
        let path = access::resolve(caller, document)?;
        access::permit(caller, &path, "work on")?;
        // The file of a chapter says itself where its document is, which is read with it.
        if let Some(chapter) = ChapterAt::of(&path) {
            let main = decker_session::existing_path(&chapter.main).unwrap_or(chapter.main);
            access::permit(caller, &main, "work on")?;
        }
        if let Some(opened) = self.open_at(&path) {
            // What was just written (a chapter saved from its own session, a file another program
            // changed) is in what the tool reads.
            self.host.look_outside(opened.session);
            return Ok(Found { opened, fresh: false });
        }
        if !self.opens {
            return Err(refuse(format!("{} is not open in a window.", path.display())));
        }
        let reply = self.host.call(Call::Open { path: path.display().to_string(), author: String::new() });
        match reply {
            Reply::Opened { session, recovery, kind, .. } => {
                if kind == OpenedKind::Project {
                    self.host.call(Call::Close { session });
                    return Err(refuse("This is a Typst project: the tools work on documents and presentations."));
                }
                if recovery {
                    self.undecided().insert(session);
                }
                let known = self.host.opened_places().into_iter().find(|opened| opened.session == session);
                known.map(|opened| Found { opened, fresh: true }).ok_or_else(|| refuse("The document closed at once."))
            }
            Reply::Failed(why) => Err(refuse(format!("{why} `list_documents` shows what can be opened."))),
            _ => Err(refuse("The document could not be opened.")),
        }
    }

    /// The path that opens a chapter of a document alone. The chapter is read from its file, so what is
    /// not saved of the document would not be in it.
    ///
    /// # Errors
    ///
    /// As [`Desk::find`], or a refusal that says which chapters there are, or to save first.
    pub fn chapter(&self, caller: &Caller, document: &str, chapter: &str) -> Result<String, Stop> {
        let path = access::resolve(caller, document)?;
        access::permit(caller, &path, "work on")?;
        if self.holds_unsaved(&path) {
            return Err(refuse("The document has edits that are not saved: `save` it, then open the chapter."));
        }
        match self.call(Call::ChapterPath { path: path.display().to_string(), chapter: chapter.to_string() })? {
            Reply::Path(path) => Ok(path),
            _ => Err(refuse("The chapter could not be found.")),
        }
    }

    /// Whether a crash left work in this document that nobody decided about.
    pub fn is_undecided(&self, session: SessionId) -> bool {
        self.undecided().contains(&session)
    }

    /// Takes or drops the work a crash left.
    pub fn recover(&self, session: SessionId, take: bool) {
        if self.undecided().remove(&session) {
            self.host.call(Call::Recover { session, take });
        }
    }

    /// Makes a call that answers with nothing but done, or with a sentence.
    ///
    /// # Errors
    ///
    /// The sentence of the host, as a refusal.
    pub fn call(&self, call: Call) -> Result<Reply, Stop> {
        match self.host.call(call) {
            Reply::Failed(why) => Err(refuse(why)),
            reply => Ok(reply),
        }
    }

    /// Reads the open document of a session.
    ///
    /// # Errors
    ///
    /// A refusal when it was closed meanwhile.
    pub fn read_document<T: Send + 'static>(
        &self,
        session: SessionId,
        read: impl FnOnce(&OpenDocument) -> T + Send + 'static,
    ) -> Result<T, Stop> {
        self.host.on_document(session, |open| (read(open), None)).ok_or_else(closed)
    }

    /// Reads the open presentation of a session.
    ///
    /// # Errors
    ///
    /// A refusal when it was closed meanwhile.
    pub fn read_presentation<T: Send + 'static>(
        &self,
        session: SessionId,
        read: impl FnOnce(&mut OpenPresentation) -> T + Send + 'static,
    ) -> Result<T, Stop> {
        self.host.on_presentation(session, |open| (read(open), false)).ok_or_else(closed)
    }

    /// Changes the open document of a session. The function gives what it did, for the window
    /// to be shown.
    ///
    /// # Errors
    ///
    /// The refusal of the function, or that the document cannot be edited now.
    pub fn change_document<T: Send + 'static>(
        &self,
        session: SessionId,
        change: impl FnOnce(&mut OpenDocument) -> Result<(T, Option<Done>), String> + Send + 'static,
    ) -> Changed<T> {
        self.free(session)?;
        let changed = self.host.on_document(session, |open| match change(open) {
            Ok((given, done)) => (Ok(given), done),
            Err(why) => (Err(why), None),
        });
        Ok(changed.ok_or_else(closed)??)
    }

    /// Changes the open presentation of a session. The function says whether anything
    /// changed.
    ///
    /// # Errors
    ///
    /// As [`Desk::change_document`].
    pub fn change_presentation<T: Send + 'static>(
        &self,
        session: SessionId,
        change: impl FnOnce(&mut OpenPresentation) -> Result<(T, bool), String> + Send + 'static,
    ) -> Changed<T> {
        self.free(session)?;
        let changed = self.host.on_presentation(session, |open| match change(open) {
            Ok((given, changed)) => (Ok(given), changed),
            Err(why) => (Err(why), false),
        });
        Ok(changed.ok_or_else(closed)??)
    }

    /// The same, with another presentation at hand, read from `path` for the time of it.
    ///
    /// # Errors
    ///
    /// As [`Desk::change_document`], or that the other presentation cannot be read.
    pub fn change_presentation_from<T: Send + 'static>(
        &self,
        session: SessionId,
        path: &Path,
        change: impl FnOnce(&mut OpenPresentation, &OpenPresentation) -> Result<T, String> + Send + 'static,
    ) -> Changed<T> {
        self.free(session)?;
        let changed = self.host.on_presentation_and(session, path, |open, other| {
            let done = change(open, other);
            let changed = done.is_ok();
            (done, changed)
        });
        Ok(changed??)
    }

    /// Goes on when no macro works on the session.
    fn free(&self, session: SessionId) -> Result<(), Stop> {
        match self.host.kept_by_macro(session) {
            Some(why) => Err(refuse(why)),
            None => Ok(()),
        }
    }

    /// Waits until a session is typeset as it is now. When the call is given up, the typesetting goes on,
    /// for nothing can stop it, but the next call is not kept waiting by this one.
    ///
    /// # Errors
    ///
    /// A refusal when it was closed meanwhile, or the call given up.
    pub fn typeset(&self, session: SessionId) -> Result<Settled, Stop> {
        let typeset = self.host.typeset_later(session).ok_or_else(closed)?;
        loop {
            match typeset.recv_timeout(LOOK) {
                Ok(settled) => return Ok(settled),
                Err(RecvTimeoutError::Disconnected) => return Err(closed()),
                Err(RecvTimeoutError::Timeout) if (self.wanted)() => {}
                Err(RecvTimeoutError::Timeout) => return Err(refuse("The call was given up.")),
            }
        }
    }

    /// Whether the desk has the document at a path open with edits that are not saved.
    pub fn holds_unsaved(&self, path: &Path) -> bool {
        self.open_at(path).is_some_and(|opened| {
            let session = opened.session;
            let document = self.host.on_document(session, |open| (open.is_modified(), None));
            document.or_else(|| self.host.on_presentation(session, |open| (open.is_modified(), false))).unwrap_or(false)
        })
    }

    /// Closes the document at a path, if the desk has it open: a window has it now.
    pub fn let_go(&self, path: &Path) {
        if let Some(opened) = self.open_at(path) {
            self.host.call(Call::Close { session: opened.session });
        }
    }

    /// Closes everything the desk has open. What was not saved stays as a recovery copy
    /// beside each document.
    pub fn close_all(&self) {
        for opened in self.host.opened_places() {
            self.host.call(Call::Close { session: opened.session });
        }
    }
}

/// What is said of a document that was closed while a tool worked on it.
fn closed() -> Stop {
    refuse("The document was closed meanwhile. Call `open_document` to open it again.")
}

/// A path as an assistant is shown it: relative to the first folder given when it is in it,
/// so that it is short, and with `/` between the names.
pub fn shown(caller: &Caller, path: &Path) -> String {
    let root = caller.roots.first().and_then(|root| decker_session::existing_path(root).ok());
    let short: Option<PathBuf> = root.and_then(|root| path.strip_prefix(root).ok().map(Path::to_path_buf));
    let path = short.filter(|short| !short.as_os_str().is_empty()).unwrap_or_else(|| path.to_path_buf());
    path.display().to_string().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use decker_host::{Call, Reply};

    use super::*;

    #[test]
    fn a_call_given_up_does_not_wait_for_the_pages() {
        let home = tempfile::tempdir().expect("a folder");
        let path = home.path().join("tides.md");
        std::fs::write(&path, "The tide rises.\n").expect("written");
        let host = Host::new(|_| {}).with_area(decker_host::Area::at(&home.path().join("open")));
        let open = Call::Open { path: path.display().to_string(), author: "Ana".into() };
        let Reply::Opened { session, .. } = host.call(open) else { panic!("opened") };
        // The document is busy until the test lets it go, as with pages that take minutes.
        let (go, going) = channel::<()>();
        let (busy, is_busy) = channel();
        let other = host.clone();
        let working = std::thread::spawn(move || {
            other.on_document(session, move |_| {
                let _ = busy.send(());
                (going.recv().is_ok(), None)
            })
        });
        is_busy.recv().expect("the document is busy");
        let mut desk = Desk::of_windows(host);
        desk.work_while(|| false);
        assert!(matches!(desk.typeset(session), Err(Stop::Refused(why)) if why.contains("given up")));
        go.send(()).expect("still busy");
        assert_eq!(working.join().expect("no panic"), Some(true));
        desk.work_while(|| true);
        assert_eq!(desk.typeset(session).expect("typeset").page_count, 1);
    }
}
