//! Questions picked from another document. How they are copied is in `decker-session` (`open/bank.rs`).
//!
//! The other document is only read, for the time of the call, from a private copy when it is a file: it can be open in
//! another window.

use std::path::{Path, PathBuf};

use decker_container::{Area, Home, Kind, Working};
use decker_session::OpenDocument;

use crate::host::{unknown, Host};
use crate::messages::{Bank, Call, Reply};

/// Another document, only read, for as long as this value.
struct OtherDocument {
    /// What it holds.
    open: OpenDocument,
    /// The private copy of its file, removed when this is dropped; `None` for a folder.
    _copy: Option<Working>,
}

impl OtherDocument {
    /// Reads a document: a `.dkw` file, or a folder, by its path or that of its text.
    fn read(area: &Area, path: &Path) -> Result<OtherDocument, String> {
        let copy = match Home::of(path) {
            Home::File { path, kind: Kind::Document } => {
                Some(Working::view(area, &path).map_err(|error| error.to_string())?)
            }
            Home::File { .. } => return Err(format!("{} is not a document.", path.display())),
            Home::Folder(_) => None,
        };
        let folder = copy.as_ref().map_or(path, Working::folder);
        let (open, _) = OpenDocument::open(folder, "").map_err(|error| error.to_string())?;
        Ok(OtherDocument { open, _copy: copy })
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
                        let answered = self.change_for(session, move |open| {
                            match open.bring_questions(&other.open, &questions, after) {
                                Ok((brought, done)) => (Reply::QuestionsBrought(Box::new(brought)), Some(done)),
                                Err(why) => (Reply::Failed(why), None),
                            }
                        });
                        answered.unwrap_or_else(|| unknown(session))
                    }
                    Err(why) => Reply::Failed(why),
                }
            }
            other => return Err(other),
        };
        Ok(reply)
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
