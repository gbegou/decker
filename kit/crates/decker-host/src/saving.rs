//! Saving, "Save as", and what someone else writes in the file meanwhile. What a person is promised
//! is in `docs/dev/architecture/files.md`.
//!
//! - **Saving** lets the session write its folder, waits until it has, then, for a `.dkw` or `.dks`
//!   file, packs the folder over the file. A version someone else wrote meanwhile is not written
//!   over: the window is told ([`Event::FileChanged`]) and asks the person, who may replace it
//!   ([`Call::SaveOver`]), save a copy elsewhere, read it ([`Call::Reload`]), or go on working.
//! - **Save as** writes the work, saved or not, at a new place, and nothing at the old one.
//!   The session of a window then goes on with the copy (`going_on.rs`).
//! - **The file of a document that is open is looked at** now and then: what a synchronizer brings
//!   is read when there is no unsaved work here, and asked about when there is.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use decker_container::{full_path, make_folder_of, ContainerError, CopiedText, Home, Kind, Saved, Working};
use decker_session::{
    Done, Event, Folder, FolderError, OpenDocument, OpenPresentation, Request, SlideRequest, DOCUMENT_FILE,
    PRESENTATION_FILE,
};

use crate::files::{locked, wrong_ending};
use crate::host::Host;
use crate::messages::{Call, Push, Reply, SessionId};

/// The session a call saves, when what it does must end with the file packed: the saving
/// itself, and the calls that add versions to the history, which the file carries.
pub(crate) fn repacked_by(call: &Call) -> Option<SessionId> {
    match call {
        Call::Save { session }
        | Call::SaveVersion { session, .. }
        | Call::RestoreVersion { session, .. }
        | Call::ShareWith { session, .. }
        | Call::Send { session, .. }
        | Call::Receive { session, .. }
        | Call::MergeWord { session, .. } => Some(*session),
        _ => None,
    }
}

/// The reply when the session could not write its own files. Why it could not was said to the
/// window by the session itself.
fn not_saved() -> Reply {
    Reply::Failed(
        "Could not save: the changes could not be written to the disk. Check the free space, then save again."
            .to_string(),
    )
}

/// The work of a session as it is now, to copy it elsewhere.
struct Work {
    /// The folder of the document.
    folder: PathBuf,
    /// What it is.
    kind: Kind,
    /// Its text, whole, unsaved changes included.
    whole: String,
    /// The texts of its files: the main one, and those of the chapters that have one.
    texts: Vec<CopiedText>,
    /// The state of the session this is.
    revision: u64,
}

impl Work {
    /// The work of a document.
    fn of_document(open: &OpenDocument) -> Result<Work, FolderError> {
        let texts = open.texts()?;
        let mut copied = vec![main_text(open.folder(), DOCUMENT_FILE, texts.main)];
        copied.extend(texts.chapters.into_iter().map(|(name, text)| CopiedText {
            read_from: name.clone(),
            name,
            text: Some(text),
        }));
        // The files of chapters that are no more: the original keeps them until it is saved.
        copied.extend(open.chapters_gone().into_iter().map(|name| CopiedText {
            read_from: name.clone(),
            name,
            text: None,
        }));
        let folder = open.folder().path().to_path_buf();
        Ok(Work { folder, kind: Kind::Document, whole: open.text()?, texts: copied, revision: open.revision() })
    }

    /// The work of a presentation.
    fn of_slides(open: &OpenPresentation) -> Result<Work, FolderError> {
        let (folder, whole) = (open.folder(), open.text()?);
        let texts = vec![main_text(folder, PRESENTATION_FILE, whole.clone())];
        let (kind, revision) = (Kind::Presentation, open.revision());
        Ok(Work { folder: folder.path().to_path_buf(), kind, whole, texts, revision })
    }
}

/// The main text of a copy, which has the usual name: the opening of a file or a folder looks for
/// it there.
fn main_text(folder: &Folder, name: &str, text: String) -> CopiedText {
    let read_from = folder.file().file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    CopiedText { read_from, name: name.to_string(), text: Some(text) }
}

impl Host {
    /// Why a session that was asked to save did not, `None` when it did. It is asked once it has
    /// done what it was sent before: whatever is still not on the disk is a save that failed.
    fn unsaved(&self, session: SessionId) -> Option<Reply> {
        // Whether there is unsaved work, and the file someone else wrote, when that is why.
        let slides = || {
            let asked = move |open: &mut OpenPresentation| (open.is_modified(), open.changed_outside());
            self.ask_slides_later(session, asked)?.recv().ok()
        };
        let document = self.ask_for(session, |open| (open.is_modified(), open.changed_outside()));
        match document.or_else(slides) {
            Some((true, Some(path))) => Some(Reply::Failed(ContainerError::Changed { path }.to_string())),
            Some((true, None)) => Some(not_saved()),
            _ => None,
        }
    }

    /// Ends a call that saved: waits until the session has written its folder, then packs the
    /// file it was opened from, if it is one. The reply of the call is given back, or says why
    /// the work is not on the disk.
    /// With `whole`, the call was to save all there is: changes that are left are a failure.
    pub(crate) fn repack(&self, session: SessionId, reply: Reply, whole: bool) -> Reply {
        let unsaved = self.unsaved(session);
        if let Some(why) = unsaved.filter(|_| whole) {
            return why;
        }
        let Some((owner, working)) = self.owner_of(session) else { return reply };
        let saved = locked(&working).save();
        if matches!(saved, Err(ContainerError::Changed { .. })) {
            // The window asks the person what to do; the reply says it too, for the
            // callers that have no window (a script).
            (self.pusher)(Push { session: owner, event: Event::FileChanged(Vec::new()) });
        }
        self.packed(owner, &working, saved).unwrap_or(reply)
    }

    /// Saves over a file that someone else changed, because the person said so.
    pub(crate) fn save_over(&self, session: SessionId) -> Reply {
        if self.presentations().contains_key(&session) {
            self.send_slides(session, SlideRequest::SaveOver);
        } else {
            self.send(session, Request::SaveOver);
        }
        if let Some(why) = self.unsaved(session) {
            return why;
        }
        let Some((owner, working)) = self.owner_of(session) else { return Reply::Done };
        let saved = locked(&working).save_over();
        self.packed(owner, &working, saved).unwrap_or(Reply::Done)
    }

    /// What there is to say of a file that was packed: why it was not, as a reply; and to the
    /// window, that it was made again.
    fn packed(
        &self,
        session: SessionId,
        working: &Arc<Mutex<Working>>,
        saved: Result<Saved, ContainerError>,
    ) -> Option<Reply> {
        match saved {
            Ok(Saved::Written) => None,
            Ok(Saved::MadeAgain) => {
                let path = locked(working).file().display().to_string();
                (self.pusher)(Push { session, event: Event::MadeAgain(path) });
                None
            }
            Err(error) => Some(Reply::Failed(error.on_saving())),
        }
    }

    /// Save as: writes the document or presentation as the person sees it at a new place: a file
    /// when the path ends in `.dkw` or `.dks`, a folder otherwise. The file or folder it comes
    /// from stays as it was last saved, and the work it did not have is not offered there again.
    /// With `go_on`, the session goes on with the copy (see `going_on.rs`).
    pub(crate) fn save_as(&self, session: SessionId, path: &str, go_on: bool) -> Reply {
        if go_on && locked(&self.drawings).values().any(|owner| *owner == session) {
            return Reply::Failed(format!(
                "Could not save {path}: a drawing of the document is open. Close the drawing, then try again."
            ));
        }
        let work = match self.work_of(session) {
            Some(Ok(work)) => work,
            Some(Err(why)) => return Reply::Failed(why),
            None => return crate::host::unknown(session),
        };
        let own = self.owner_of(session).filter(|(owner, _)| *owner == session).map(|(_, working)| working);
        // Before the copy: what is written in the folder from now on may not be in it.
        let contents = own.as_ref().and_then(|working| locked(working).contents());
        let copied = match Home::of(Path::new(path)) {
            Home::File { path, kind } if kind != work.kind => {
                return Reply::Failed(wrong_ending(&path.display().to_string(), work.kind).unwrap_or_default());
            }
            Home::File { path, .. } => self.copy_to_file(session, &work, &path),
            Home::Folder(path) => decker_container::copy_folder(&work.folder, &path, &work.texts),
        };
        if let Err(error) = copied {
            return Reply::Failed(error.on_saving());
        }
        if let Some(working) = own {
            locked(&working).kept_elsewhere(contents);
        }
        let revision = work.revision;
        if go_on {
            return self.go_on(session, Path::new(path), work.kind, revision);
        }
        if self.change_for(session, move |open| (open.kept_elsewhere(revision), None)).is_none() {
            self.change_slides(session, move |open| {
                open.kept_elsewhere(revision);
                (Reply::Done, false)
            });
        }
        Reply::Done
    }

    /// The work of a session as it is now; an error when it cannot be written as text, `None`
    /// when no such document or presentation is open.
    fn work_of(&self, session: SessionId) -> Option<Result<Work, String>> {
        let document = self.ask_for(session, |open| Work::of_document(open).map_err(|error| error.to_string()));
        document.or_else(|| {
            let asked = |open: &mut OpenPresentation| Work::of_slides(open).map_err(|error| error.to_string());
            self.ask_slides_later(session, asked)?.recv().ok()
        })
    }

    /// Packs the work of a session as a file for "Save as": a file that is there is replaced
    /// only if it is a decker file, and never the file the session is open from.
    fn copy_to_file(&self, session: SessionId, work: &Work, target: &Path) -> Result<(), ContainerError> {
        let taken = || ContainerError::Taken { path: target.display().to_string() };
        if target.exists() {
            let same = self.file_of(session).is_some_and(|open| full_path(target) == open);
            if same || decker_container::peek(target).is_err() {
                return Err(taken());
            }
        }
        make_folder_of(target)?;
        decker_container::pack_with(&work.folder, target, work.kind, &work.texts)
    }

    /// Reads a document or a presentation again from the disk, dropping unsaved changes: for a
    /// `.dkw` or `.dks` file, from the file, which someone else may have written.
    pub(crate) fn reread(&self, session: SessionId) -> Reply {
        let own = self.owner_of(session).filter(|(owner, _)| *owner == session);
        let Some((_, working)) = own else { return self.dispatch_in_folder(Call::Reload { session }) };
        // On the thread of the session, so that nothing is written in the folder meanwhile.
        let read = move |reload: &mut dyn FnMut() -> Result<(), FolderError>| {
            let read = locked(&working).reread().map_err(|error| error.to_string());
            read.and_then(|()| reload().map_err(|error| error.to_string())).map_or_else(Reply::Failed, |()| Reply::Done)
        };
        if self.presentations().contains_key(&session) {
            return self.change_slides(session, move |open| (read(&mut || open.reload()), true));
        }
        let changed = self.change_for(session, move |open| {
            let reply = read(&mut || open.reload());
            (reply, Some(Done { revision: open.revision(), caret: None }))
        });
        changed.unwrap_or_else(|| crate::host::unknown(session))
    }

    /// The person dropped the work of an earlier run: its recovery copy goes, and what it had
    /// written in the working folder of a file is replaced by what the file holds. When something
    /// was typed here before the answer, the folder stays: it holds that too.
    pub(crate) fn drop_earlier(&self, session: SessionId) -> Reply {
        let reply = self.dispatch_in_folder(Call::Recover { session, take: false });
        let earlier = self
            .owner_of(session)
            .is_some_and(|(owner, working)| owner == session && locked(&working).has_earlier_work())
            // What the file holds is that of every chapter: the main window answers for it.
            && !self.is_chapter(session);
        if earlier && self.unsaved(session).is_none() {
            return self.reread(session);
        }
        reply
    }

    /// Offers the text in the folder of a session as the work of an earlier run: it is there, and
    /// not in the file. Says whether it can be.
    pub(crate) fn offer_folder(&self, session: SessionId) -> bool {
        let Some(Ok(work)) = self.work_of(session) else { return false };
        match work.kind {
            Kind::Document => self.offer(session, work.whole),
            _ => self.offer_slides(session, work.whole),
        }
        true
    }

    /// Has the file of a session looked at now and then, by the thread of the session: a version
    /// someone else wrote is read when nothing here would be lost, else the window is told, once.
    pub(crate) fn watch_file(&self, session: SessionId, working: Arc<Mutex<Working>>) {
        let (pusher, drawings) = (Arc::clone(&self.pusher), Arc::clone(&self.drawings));
        let mut told = false;
        let watch = move |modified: bool| {
            // The file is being saved: it is looked at next time.
            let Ok(mut file) = working.try_lock() else { return };
            if !file.is_changed_outside() {
                told = false;
            } else if !told {
                let drawing = locked(&drawings).values().any(|owner| *owner == session);
                if modified || drawing || file.is_unsaved() {
                    told = true;
                    pusher(Push { session, event: Event::FileChanged(Vec::new()) });
                } else if let Err(error) = file.reread() {
                    // It may be on its way, half written: it is tried again at the next look.
                    log::debug!("the version of someone else cannot be read yet: {error}");
                }
            }
        };
        if self.presentations().contains_key(&session) {
            self.change_slides(session, move |open| {
                open.watch(watch);
                (Reply::Done, false)
            });
        } else {
            self.change_for(session, move |open| (open.watch(watch), None));
        }
    }
}
