//! A comparison as an open document: the pages of the later version, with what changed since the earlier one marked.
//!
//! It is a document of its own, in a folder made for it, which nobody saves: the open document does not change by being
//! compared. The folder has the files of both versions, since a figure that was removed is still shown, struck.

use std::path::Path;
use std::sync::Arc;

use decker_doc::{Comparison, Document};
use decker_science::bib::{BibSource, KeyRule};
use decker_science::notations::NotationSource;
use decker_science::values::{with_value, Values, VALUES_FILE};
use decker_typeset::Earlier;

use super::OpenDocument;
use crate::folder::FolderError;

impl OpenDocument {
    /// Opens a comparison in its folder, which has the other files of the two versions. `name` is that of the file of
    /// the document.
    ///
    /// # Errors
    ///
    /// [`FolderError`] when the folder cannot be written or read.
    pub fn of_comparison(folder: &Path, name: &str, comparison: Comparison) -> Result<OpenDocument, FolderError> {
        // The files of the chapters are not there.
        let document = comparison.document.in_one_file();
        let file = folder.join(name);
        let written = |source| FolderError::Io { path: file.display().to_string(), source };
        std::fs::write(&file, empty_like(&document)?).map_err(written)?;
        let mut open = OpenDocument::open(&file, "")?.0;
        open.replace(document);
        let meta = comparison.before_meta;
        open.companions.compares_with(Arc::new(Earlier { meta, layout: comparison.before_layout }));
        Ok(open)
    }
}

/// The text of a document with the title block of another one and nothing in it: what the names of its bibliography
/// files are read from.
fn empty_like(document: &Document) -> Result<String, FolderError> {
    let mut empty = Document::new();
    empty.meta.bibliography.clone_from(&document.meta.bibliography);
    empty.meta.language.clone_from(&document.meta.language);
    decker_doc::format::write(&empty).map_err(|source| FolderError::Format { path: String::new(), source })
}

/// The text of a file that both versions have, for a comparison: the present one, with the entries, the notations or
/// the values that only the earlier one had. What cites them is struck, and is still printed. `None` for a file that is taken as
/// it is.
pub fn with_both(name: &str, earlier: &str, now: &str) -> Option<String> {
    let ends = |ending: &str| Path::new(name).extension().is_some_and(|found| found.eq_ignore_ascii_case(ending));
    if ends("bib") {
        let mut both = BibSource::parse(now);
        both.merge(&BibSource::parse(""), &BibSource::parse(earlier), &KeyRule::default());
        return Some(both.text());
    }
    if name == VALUES_FILE {
        let ((now_has, _), (earlier, _)) = (Values::parse(now).ok()?, Values::parse(earlier).ok()?);
        let gone = earlier.list.iter().filter(|value| now_has.get(&value.name).is_none());
        return Some(gone.fold(now.to_string(), |both, value| with_value(&both, &value.name, Some(value))));
    }
    if name == decker_science::notations::NOTATIONS_FILE {
        let mut both = NotationSource::parse(now);
        both.merge(&NotationSource::parse(""), &NotationSource::parse(earlier)).ok()?;
        return Some(both.text().to_string());
    }
    None
}
