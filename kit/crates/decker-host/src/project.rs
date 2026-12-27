//! Typst projects among the open sessions.
//!
//! A path that ends in `.typ` opens a Typst project instead of a decker document (see
//! `decker_session::ProjectSession`). A window shows it as source only, so few calls
//! mean something for it: its source, saving, its pages, a PDF. The others are
//! answered with a sentence saying so.

use std::path::Path;
use std::sync::Arc;

use decker_session::{OpenProject, ProjectRequest, ProjectSession, SourceView};

use crate::host::Host;
use crate::messages::{Call, OpenedKind, Push, Reply, SessionId};

/// Whether a path names the main file of a Typst project.
pub(crate) fn is_project(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("typ"))
}

impl Host {
    /// Opens a Typst project.
    pub(crate) fn open_project(&self, path: &str) -> Reply {
        let id = self.next_id();
        if let Err(busy) = self.hold(id, Path::new(path), Path::new(path)) {
            return busy;
        }
        let pusher = Arc::clone(&self.pusher);
        let listener = move |event| pusher(Push { session: id, event: crate::diagnosis::noted(id, event) });
        match ProjectSession::open(Path::new(path), Arc::clone(&self.engine), listener) {
            Ok(session) => {
                self.projects().insert(id, Arc::new(session));
                let folder = decker_session::Folder::at(Path::new(path)).path().display().to_string();
                Reply::Opened {
                    session: id,
                    recovery: false,
                    source_only: true,
                    kind: OpenedKind::Project,
                    folder,
                    chapter: None,
                }
            }
            Err(error) => {
                self.let_other_windows(id);
                Reply::Failed(error.to_string())
            }
        }
    }

    /// Asks a project something. The list of the projects is free again at once: one that waits for its code
    /// keeps nobody waiting, least of all the answer it waits for ([`Call::AnswerLong`]).
    fn ask_project<T: Send + 'static>(
        &self,
        session: SessionId,
        question: impl FnOnce(&OpenProject) -> T + Send + 'static,
    ) -> Option<T> {
        let project = self.projects().get(&session).cloned();
        project?.ask(question)
    }

    /// Answers a call about an open project. A call about something else is given
    /// back (`Err`), for the rest of the host to answer.
    pub(crate) fn project_call(&self, call: Call) -> Result<Reply, Call> {
        let is_open = |session: &SessionId| self.projects().contains_key(session);
        let request = match call {
            Call::Close { session } if is_open(&session) => {
                let closed = self.projects().remove(&session);
                // Dropping the session stops its thread, once nobody asks it anything any more.
                if let Some(closed) = closed {
                    closed.answer_long(false);
                }
                return Ok(Reply::Done);
            }
            Call::Source { session } if is_open(&session) => {
                let source = self.ask_project(session, |project| project.source().to_string());
                return Ok(Reply::Source(source.unwrap_or_default()));
            }
            Call::SourceView { session, .. } if is_open(&session) => {
                // Its source is all there is: another form of it, or places in it, are not known.
                let source = self.ask_project(session, |project| project.source().to_string());
                return Ok(Reply::SourceView(SourceView {
                    text: source.unwrap_or_default(),
                    places: Vec::new(),
                    files: Vec::new(),
                }));
            }
            Call::ExportPdf { session, path, choices } if is_open(&session) => {
                let pdf = self.ask_project(session, move |project| project.pdf(&choices));
                return Ok(written(pdf.flatten(), &path));
            }
            Call::SetSource { session, text } => (session, ProjectRequest::SetSource(text)),
            Call::Save { session } => (session, ProjectRequest::Save),
            Call::Reload { session } => (session, ProjectRequest::Reload),
            Call::ShowAll { session } => (session, ProjectRequest::ShowAll),
            other => return Err(other),
        };
        match (self.projects().get(&request.0), request) {
            (Some(project), (_, request)) => {
                project.send(request);
                Ok(Reply::Done)
            }
            // Not a project: the call is made again as it was, for a document.
            (None, (session, request)) => Err(match request {
                ProjectRequest::SetSource(text) => Call::SetSource { session, text },
                ProjectRequest::Save => Call::Save { session },
                ProjectRequest::Reload => Call::Reload { session },
                _ => Call::ShowAll { session },
            }),
        }
    }
}

/// Writes the PDF of a project at a path.
fn written(pdf: Option<Result<Vec<u8>, String>>, path: &str) -> Reply {
    let pdf = match pdf {
        Some(Ok(pdf)) => pdf,
        Some(Err(error)) => return Reply::Failed(error.to_string()),
        None => return Reply::Failed("The project has no pages to export.".to_string()),
    };
    match std::fs::write(path, pdf) {
        Ok(()) => Reply::Done,
        Err(error) => Reply::Failed(decker_disk::not_saved(path, &error)),
    }
}
