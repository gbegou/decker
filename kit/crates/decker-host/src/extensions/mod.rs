//! Extensions: folders that add something to decker, such as macros for exams and an exam to start from.
//!
//! An extension is data and Python macros: `extension.toml` declares what it adds, by kind, and nothing of it runs in
//! the windows. Macros run as every macro does (`macros/`), and ask with `decker.ask`. The whole design, with
//! the kinds that may come, is in `docs/dev/architecture/extensions.md`.
//!
//! | File | What it holds |
//! |---|---|
//! | `types.rs` | what a window is told |
//! | `manifest.rs` | reading `extension.toml` |
//! | `find.rs` | the three places of extensions: with decker, the person's, the document's |
//! | `copy.rs` | a person's own copy of a macro, to change it |

mod copy;
mod find;
mod manifest;
mod types;

use std::path::{Path, PathBuf};

use decker_session::{create_from, Settings};

pub(crate) use copy::{copy, is_outdated};
pub(crate) use find::{all, Beside};
pub use types::{Extension, ExtensionScope, InLanguage, TemplateEntry};

use crate::host::Host;
use crate::messages::{Call, Reply};

/// The folder and the name of the person's extension a file is in; `None` when it is in none.
pub(crate) fn of_person_with(file: &Path, settings: &Settings) -> Option<(PathBuf, String)> {
    let mine = find::of_person(settings)?.canonicalize().ok()?;
    let file = file.canonicalize().ok()?;
    let folder = mine.join(file.strip_prefix(&mine).ok()?.components().next()?);
    let name =
        all(settings, None).into_iter().find(|one| Path::new(&one.folder).canonicalize().is_ok_and(|at| at == folder));
    let named = name.map(|one| one.name).unwrap_or_default();
    Some((folder, named))
}

impl Host {
    /// Answers the calls about extensions. Any other call is given back (`Err`), for the rest of the host to answer.
    pub(crate) fn extensions_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::Extensions => Reply::Extensions(all(&self.macros.settings(), None)),
            Call::SetExtension { id, on } => {
                let kept = self.macros.settings().set_extension(&id, on);
                kept.map_or_else(|error| Reply::Failed(error.to_string()), |()| Reply::Done)
            }
            Call::Create { path, title, locale, template: Some(template), .. } => {
                let made = self.create_from_template(&path, &title, &locale, &template);
                made.unwrap_or_else(Reply::Failed)
            }
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Makes a document, a file or a folder, from a template.
    fn create_from_template(&self, path: &str, title: &str, locale: &str, template: &str) -> Result<Reply, String> {
        let starting = decker_layout::starting_for(locale);
        let model = find::template(&all(&self.macros.settings(), None), template, &starting.language)?;
        let model = crate::bank::Copied::of(&self.area, &model)?;
        let make =
            |folder: &Path| create_from(model.folder(), folder, title, &starting).map_err(|error| error.to_string());
        if self.is_file(path) {
            return Ok(self.make_document_file(path, make));
        }
        make(Path::new(path)).map(|()| Reply::Done)
    }
}
