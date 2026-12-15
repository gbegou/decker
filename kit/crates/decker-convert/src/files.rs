//! Writing the files of an export in the folder the person chose, and knowing which
//! files of the document's folder go with it.

use std::collections::BTreeSet;
use std::path::{Component, Path};

use decker_doc::{BlockKind, Document};

use crate::ConvertError;

/// Writes one file of the export, making the folders it is in.
pub(crate) fn write(to: &Path, name: &str, content: &[u8]) -> Result<(), ConvertError> {
    // A name with `..` would write outside the folder the person chose.
    if !Path::new(name).components().all(|part| matches!(part, Component::Normal(_))) {
        return Err(ConvertError::Outside(name.to_string()));
    }
    let path = to.join(name);
    let io = |source| ConvertError::Io { path: path.display().to_string(), source };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    std::fs::write(&path, content).map_err(io)
}

/// The files a document names: its bibliographies and its pictures, each once. An export
/// copies them beside what it writes, at the same paths.
pub(crate) fn companions(document: &Document) -> Vec<String> {
    let mut names: Vec<String> = document.meta.bibliography.clone();
    for block in document.blocks() {
        if let BlockKind::Figure(figure) = &block.kind {
            names.extend(figure.pictures.iter().map(|picture| picture.source.clone()));
        }
    }
    let mut seen = BTreeSet::new();
    // `retain` keeps the elements the function says yes to; `insert` says whether the
    // name is new to the set.
    names.retain(|name| !name.is_empty() && seen.insert(name.clone()));
    names
}

/// The remark an export that cannot carry the Typst definitions of a document makes: they
/// are left out. `None` when the folder has none, or the file holds nothing.
pub(crate) fn definitions_remark(from: &Path, code: &'static str) -> Option<decker_doc::Diagnostic> {
    let text = std::fs::read_to_string(from.join(decker_typeset::DEFINITIONS_FILE)).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    let place = decker_doc::Place::File { name: decker_typeset::DEFINITIONS_FILE.to_string(), line: None };
    let message = "The Typst definitions of the document are left out: this format cannot use them.";
    Some(decker_doc::Diagnostic::warning(code, place, message))
}
