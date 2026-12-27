//! A Typst project open as source: its main `.typ` file, typeset as it is typed.
//!
//! decker Write also opens documents written directly in Typst. There is no visual
//! editing of those: the window shows the source in a code editor and the pages beside
//! it. What the two kinds of open file share is what a window receives: the same
//! [`Event`]s, with the pages in a [`Delta`].
//!
//! The file is read in two halves, like the rest of the crate: [`OpenProject`] is the
//! logic as plain calls, [`ProjectSession`] the thread that makes them.
//!
//! What a project does not have (yet): undo on the Rust side (the code editor of the
//! window has its own), a recovery copy, a watch on changes made by other programs,
//! Typst packages (`@preview/…`), and a main file that is not at the top of its
//! folder.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use decker_doc::{ChaptersKept, Diagnostic, Metadata, Place};
use decker_typeset::{Compiled, Engine, Files, Moment, Patience, PdfRequest};

use crate::count::Counts;
use crate::folder::FolderError;
use crate::listener::Listener;
use crate::open::Delta;
use crate::pdf_choices::PdfChoices;
use crate::requests::Event;
use crate::view::page;

/// A Typst project that is open.
#[derive(Debug)]
pub struct OpenProject {
    /// Its main file.
    file: PathBuf,
    /// The source as it is in the window.
    text: String,
    /// The source as it is in the file.
    saved: String,
    /// The number of the present state: up by one with every change.
    revision: u64,
    /// The files of the project's folder, as the typesetter reads them.
    files: Files,
    /// The last pages that could be typeset.
    compiled: Option<Compiled>,
    /// The fingerprint of each page already reported (see `view.rs`).
    reported: Vec<u128>,
}

impl OpenProject {
    /// Opens the project whose main file is at `file`.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be read.
    pub fn open(file: &Path) -> Result<OpenProject, FolderError> {
        let text = std::fs::read_to_string(file)
            .map_err(|source| FolderError::Io { path: file.display().to_string(), source })?;
        let folder = file.parent().unwrap_or(Path::new("."));
        Ok(OpenProject {
            file: file.to_path_buf(),
            saved: text.clone(),
            text,
            revision: 0,
            files: Files::folder(folder),
            compiled: None,
            reported: Vec::new(),
        })
    }

    /// The folder of the project.
    pub fn folder(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new("."))
    }

    /// The source as it is now.
    pub fn source(&self) -> &str {
        &self.text
    }

    /// Whether the source has changes that are not saved.
    pub fn is_modified(&self) -> bool {
        self.text != self.saved
    }

    /// Takes the source as typed. Says whether it changed anything.
    pub fn set_source(&mut self, text: String) -> bool {
        if text == self.text {
            return false;
        }
        self.text = text;
        self.revision += 1;
        true
    }

    /// Writes the source to its file.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be written.
    pub fn save(&mut self) -> Result<(), FolderError> {
        std::fs::write(&self.file, &self.text)
            .map_err(|source| FolderError::Io { path: self.file.display().to_string(), source })?;
        self.saved = self.text.clone();
        Ok(())
    }

    /// Reads the source again from its file, dropping unsaved changes.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be read.
    pub fn reload(&mut self) -> Result<(), FolderError> {
        let fresh = OpenProject::open(&self.file)?;
        self.text = fresh.text;
        self.saved = fresh.saved;
        self.revision += 1;
        Ok(())
    }

    /// Forgets which pages were reported: the next [`OpenProject::refresh`] gives them
    /// all.
    pub fn forget_reported(&mut self) {
        self.reported.clear();
    }

    /// Typesets the source and gives what a window needs to show it. When Typst
    /// refuses the source, the pages of the run before stay and its errors are the
    /// diagnostics.
    pub fn refresh(&mut self, engine: &Engine) -> Delta {
        let mut pages = Vec::new();
        let diagnostics = match engine.compile(&self.text, &self.files) {
            Ok(compiled) => {
                let fingerprints: Vec<u128> =
                    (0..compiled.page_count()).filter_map(|at| compiled.page_fingerprint(at)).collect();
                // Only the pages that differ from those reported before are sent.
                let changed =
                    fingerprints.iter().enumerate().filter(|(at, print)| self.reported.get(*at) != Some(print));
                pages = changed.filter_map(|(at, _)| page(&compiled, at)).collect();
                self.reported = fingerprints;
                let said = self.said(&compiled.warnings);
                self.compiled = Some(compiled);
                said
            }
            Err(refused) => self.said(&refused.0),
        };
        Delta {
            revision: self.revision,
            page_count: self.compiled.as_ref().map_or(0, Compiled::page_count),
            pages,
            blank: Vec::new(),
            diagnostics,
            // The words of the source, markup included: a rough length.
            counts: Counts { words: self.text.split_whitespace().count(), characters: self.text.chars().count() },
            modified: self.is_modified(),
            numbers_on_demand: false,
            old_numbers: false,
            chapters: ChaptersKept::default(),
            undo: None,
            redo: None,
            misspelt: None,
        }
    }

    /// The project as PDF, from the pages as last typeset; `None` when there are none.
    ///
    /// The metadata is what its Typst source says (`set document(…)`), unless `choices` has some:
    /// a project has no title block to take the rest from.
    pub fn pdf(&self, choices: &PdfChoices) -> Option<Result<Vec<u8>, String>> {
        let compiled = self.compiled.as_ref()?;
        let metadata = choices.metadata.as_ref().map(|_| choices.written(&Metadata::default()));
        let write = |pages: Option<Vec<usize>>| {
            let asked = PdfRequest {
                standard: choices.standard.as_deref().unwrap_or(""),
                tagged: choices.tagged,
                pages: pages.as_deref(),
                metadata: metadata.as_ref(),
                now: Moment::now(),
                symbols: None,
            };
            compiled.pdf_as(&asked).map_err(|error| error.to_string())
        };
        Some(choices.ranks(compiled.page_count()).and_then(write))
    }

    /// What Typst says, as diagnostics placed at a line of the main file.
    fn said(&self, found: &[decker_typeset::Diagnostic]) -> Vec<Diagnostic> {
        let name = self.file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let one = |found: &decker_typeset::Diagnostic| {
            // The line of a place given in bytes: one more than the line ends before it.
            let line = found.source.as_ref().and_then(|range| self.text.get(..range.start));
            let line = line.map(|before| before.matches('\n').count() + 1);
            let place = Place::File { name: name.clone(), line };
            let diagnostic = if found.warning {
                Diagnostic::warning("typst.warning", place, &found.message)
            } else {
                Diagnostic::error("typst.error", place, &found.message)
            };
            match found.hints.first() {
                Some(hint) => diagnostic.with_hint(hint),
                None => diagnostic,
            }
        };
        found.iter().map(one).collect()
    }
}

/// A function run on the thread with the open project: see [`ProjectSession::ask`].
type Question = Box<dyn FnOnce(&OpenProject) + Send>;

/// What an app asks of an open project.
pub enum ProjectRequest {
    /// The source as the person typed it.
    SetSource(String),
    /// Save the source.
    Save,
    /// Read the source again from its file.
    Reload,
    /// Send every page again.
    ShowAll,
    /// Run a function on the project: made by [`ProjectSession::ask`].
    Ask(Question),
    /// Stop the thread.
    Close,
}

/// An open project on its thread, as the app holds it. It works like
/// [`Session`](crate::Session), which `worker.rs` explains.
pub struct ProjectSession {
    /// The end of the channel requests are sent into.
    requests: Sender<ProjectRequest>,
    /// The thread, to wait for when closing.
    thread: Option<JoinHandle<()>>,
    /// How long its code is waited for.
    patience: Arc<Patience>,
}

impl ProjectSession {
    /// Opens the project whose main file is at `file` and starts its thread. The first
    /// event is a [`Event::Delta`] with every page.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the file cannot be read; no thread is started.
    pub fn open(
        file: &Path,
        engine: Arc<Engine>,
        listener: impl FnMut(Event) + Send + 'static,
    ) -> Result<ProjectSession, FolderError> {
        let mut project = OpenProject::open(file)?;
        let listener = Listener::new(listener);
        let patience = listener.patience();
        project.files = std::mem::take(&mut project.files).waited_for_by(Arc::clone(&patience));
        let (requests, received) = channel();
        let thread = crate::room::spawn(move || work(project, &engine, &listener, &received));
        Ok(ProjectSession { requests, thread: Some(thread), patience })
    }

    /// The answer to [`Event::TakesLong`]: see [`crate::Session::answer_long`].
    pub fn answer_long(&self, wait: bool) {
        crate::worker::answer(&self.patience, wait);
    }

    /// Sends a request; what it did comes back as events.
    pub fn send(&self, request: ProjectRequest) {
        // Fails only when the thread is gone: there is nobody to do the request.
        let _ = self.requests.send(request);
    }

    /// Runs `question` on the project's thread, after the requests sent before, and
    /// waits for its answer. `None` when the session is closed.
    pub fn ask<T: Send + 'static>(&self, question: impl FnOnce(&OpenProject) -> T + Send + 'static) -> Option<T> {
        let (answer, answered) = channel();
        let question: Question = Box::new(move |project| {
            let _ = answer.send(question(project));
        });
        self.requests.send(ProjectRequest::Ask(question)).ok()?;
        answered.recv().ok()
    }
}

// A session nobody holds any more does not leave its thread behind.
impl Drop for ProjectSession {
    fn drop(&mut self) {
        self.patience.close();
        let _ = self.requests.send(ProjectRequest::Close);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The life of the thread: do what is asked; when nothing more is, typeset if needed.
fn work(mut project: OpenProject, engine: &Engine, listener: &Listener, received: &Receiver<ProjectRequest>) {
    // Whether the source changed since it was last typeset.
    let mut stale = true;
    loop {
        // With work waiting to be shown, only what is already asked is done first:
        // three changes made while typesetting are typeset once.
        let next = if stale { received.try_recv().ok() } else { received.recv().ok().or(Some(ProjectRequest::Close)) };
        match next {
            None => {
                listener.tell(Event::Delta(project.refresh(engine)));
                stale = false;
            }
            Some(ProjectRequest::Close) => break,
            Some(ProjectRequest::SetSource(text)) => stale |= project.set_source(text),
            Some(ProjectRequest::Save) => match project.save() {
                Ok(()) => {
                    listener.tell(Event::Saved);
                    // The delta says whether the source is modified.
                    stale = true;
                }
                Err(error) => listener.tell(Event::Refused(error.to_string())),
            },
            Some(ProjectRequest::Reload) => match project.reload() {
                Ok(()) => stale = true,
                Err(error) => listener.tell(Event::Refused(error.to_string())),
            },
            Some(ProjectRequest::ShowAll) => {
                project.forget_reported();
                stale = true;
            }
            Some(ProjectRequest::Ask(question)) => question(&project),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::sync::Arc;
    use std::time::Duration;

    use decker_doc::Place;
    use decker_typeset::Engine;

    use super::{ProjectRequest, ProjectSession};
    use crate::pdf_choices::PdfChoices;
    use crate::requests::Event;

    #[test]
    fn a_project_is_typeset_as_it_is_typed_and_says_where_typst_stops() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("main.typ");
        std::fs::write(&file, "= Waves\n\nDeep water.\n").expect("written");
        let (events, received) = channel();
        let listener = move |event| {
            let _ = events.send(event);
        };
        let session = ProjectSession::open(&file, Arc::new(Engine::new()), listener).expect("opened");
        let delta = |wanted_revision: u64| loop {
            match received.recv_timeout(Duration::from_secs(60)).expect("an event") {
                Event::Delta(delta) if delta.revision >= wanted_revision => return delta,
                _ => {}
            }
        };
        let first = delta(0);
        assert_eq!((first.page_count, first.pages.len(), first.modified), (1, 1, false));

        // A mistake on the third line: the pages stay, the error names the line.
        session.send(ProjectRequest::SetSource("= Waves\n\n#nothing()\n".to_string()));
        let broken = delta(1);
        assert_eq!((broken.page_count, broken.pages.len(), broken.modified), (1, 0, true));
        let place = Place::File { name: "main.typ".to_string(), line: Some(3) };
        assert_eq!(broken.diagnostics[0].place, place);

        // Mended and saved.
        session.send(ProjectRequest::SetSource("= Waves\n\nShallow water.\n".to_string()));
        session.send(ProjectRequest::Save);
        assert!(!delta(2).diagnostics.iter().any(|one| one.code == "typst.error"));
        assert_eq!(session.ask(|project| project.is_modified()), Some(false));
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "= Waves\n\nShallow water.\n");
        assert!(session
            .ask(|project| project.pdf(&PdfChoices::default()).is_some_and(|pdf| pdf.is_ok()))
            .expect("answered"));
    }
}
