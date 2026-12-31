//! Questions picked from another document. How they are copied is in `decker-session` (`open/bank.rs`).
//!
//! The other document is only read, for the time of the call, from a private copy when it is a file: it can be open in
//! another window.

use std::path::{Path, PathBuf};

use decker_container::{Area, Home, Kind, Working};
use decker_session::{BroughtQuestions, Done, OpenDocument};

use crate::host::{unknown, Host};
use crate::messages::{Bank, Call, Reply, SessionId};

/// The folder of another document, only read, for as long as this value: that of a private copy when it is a file.
pub(crate) struct Copied {
    /// What was asked for.
    path: PathBuf,
    /// The private copy of its file, removed when this is dropped; `None` for a folder.
    copy: Option<Working>,
}

impl Copied {
    /// Finds a document: a `.dkw` file, or a folder, by its path or that of its text.
    pub(crate) fn of(area: &Area, path: &Path) -> Result<Copied, String> {
        let copy = match Home::of(path) {
            Home::File { path, kind: Kind::Document } => {
                Some(Working::view(area, &path).map_err(|error| error.to_string())?)
            }
            Home::File { .. } => return Err(format!("{} is not a document.", path.display())),
            Home::Folder(_) => None,
        };
        Ok(Copied { path: path.to_path_buf(), copy })
    }

    /// Its folder, or the path of its text in there.
    pub(crate) fn folder(&self) -> &Path {
        self.copy.as_ref().map_or(&self.path, Working::folder)
    }
}

/// Another document, only read, for as long as this value.
struct OtherDocument {
    /// What it holds.
    open: OpenDocument,
    /// Where it is.
    _copied: Copied,
}

impl OtherDocument {
    /// Reads a document: a `.dkw` file, or a folder, by its path or that of its text.
    fn read(area: &Area, path: &Path) -> Result<OtherDocument, String> {
        let copied = Copied::of(area, path)?;
        let (open, _) = OpenDocument::open(copied.folder(), "").map_err(|error| error.to_string())?;
        Ok(OtherDocument { open, _copied: copied })
    }
}

impl Host {
    /// Answers the calls about the questions of another document. Any other call is given back (`Err`), for the rest of
    /// the host to answer.
    pub(crate) fn bank_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Questions { path } => match OtherDocument::read(&self.area, Path::new(&path)) {
                Ok(other) => Reply::Questions(Bank {
                    title: other.open.document().meta.title.to_plain(),
                    questions: other.open.questions(),
                    beside: documents_beside(Path::new(&path)),
                }),
                Err(why) => Reply::Failed(why),
            },
            Call::BringQuestions { session, path, questions, after } => {
                match OtherDocument::read(&self.area, Path::new(&path)) {
                    Ok(other) => {
                        self.brought(session, move |open| open.bring_questions(&other.open, &questions, after))
                    }
                    Err(why) => Reply::Failed(why),
                }
            }
            Call::BringDocument { session, path, after, only } => {
                match OtherDocument::read(&self.area, Path::new(&path)) {
                    Ok(other) => self.brought(session, move |open| open.bring_document(&other.open, &only, after)),
                    Err(why) => Reply::Failed(why),
                }
            }
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Changes a document with what `bring` copies from another, and says what came.
    fn brought(
        &self,
        session: SessionId,
        bring: impl FnOnce(&mut OpenDocument) -> Result<(BroughtQuestions, Done), String> + Send + 'static,
    ) -> Reply {
        let answered = self.change_for(session, move |open| match bring(open) {
            Ok((brought, done)) => (Reply::QuestionsBrought(Box::new(brought)), Some(done)),
            Err(why) => (Reply::Failed(why), None),
        });
        answered.unwrap_or_else(|| unknown(session))
    }
}

/// The documents in the folder where a document is, itself included, by name.
fn documents_beside(path: &Path) -> Vec<String> {
    /// The text of a document kept as a folder.
    const TEXT: &str = "document.md";
    let place = if path.file_name().is_some_and(|name| name == TEXT) { path.parent().unwrap_or(path) } else { path };
    let entries = place.parent().and_then(|folder| std::fs::read_dir(folder).ok()).into_iter().flatten().flatten();
    let is_document = |path: &PathBuf| {
        let is_file = path.extension().is_some_and(|end| end.eq_ignore_ascii_case(Kind::Document.extension()));
        is_file && path.is_file() || path.join(TEXT).is_file()
    };
    let mut found: Vec<String> =
        entries.map(|entry| entry.path()).filter(is_document).map(|path| path.display().to_string()).collect();
    found.sort();
    found
}
