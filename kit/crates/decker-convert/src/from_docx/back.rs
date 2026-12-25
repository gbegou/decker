//! A Word file that comes back from a co-author.
//!
//! The person sent their document as a Word file; a co-author changed it in Word and
//! sent it back. [`back`] reads the file for a *merge*: it gives the text the co-author
//! has now (`theirs`) and the text they started from (`base`), both as decker documents,
//! so that the session can show what they changed as tracked changes in the open
//! document (`decker_doc::merge`, the same that receives the changes of a co-author who
//! works in decker).
//!
//! # Why a base is needed
//!
//! A Word file does not hold everything a document has: notations and acronyms are
//! written as what they print, the layout is not kept, code loses its language (the
//! list is in the documentation of [`super`]). Comparing the file with the open
//! document would show all of that as changes the co-author never made.
//!
//! So the export keeps the document as it was in the file (`docx/kept.rs`), and the
//! base is that document *seen through Word*: written as a Word file and read back,
//! here, with the same code. What the format loses is then lost in the base and in
//! theirs alike, and only what the co-author did differs between the two. Where they
//! changed nothing, the merge keeps our block, whole.
//!
//! A Word file that decker did not write has no document kept: there is no base, and
//! the caller compares the file with the open document as it is.

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::edit::{Decision, Editor, Scope, Stamp};
use decker_doc::{Diagnostic, Document, Place};
use decker_science::NotationSet;

use super::package::Package;
use super::{read, File};
use crate::ConvertError;

/// A Word file read for a merge.
#[derive(Debug, Clone, PartialEq)]
pub struct Back {
    /// The document the co-author started from, as Word shows it, in the file format;
    /// `None` when the file does not hold it (decker did not write it).
    pub base: Option<String>,
    /// The document the co-author has now, in the file format.
    pub theirs: String,
    /// Who saved the file last, as Word names them; "Word" when the file does not say.
    pub from: String,
    /// The files the co-author's document needs beside it: its pictures.
    pub files: Vec<File>,
    /// What was not understood in the file, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
}

/// Reads a Word file that comes back, for a merge with the document it was made from.
///
/// `notations` and `folder` are those of the open document: the base is made with them,
/// as the export was.
///
/// # Errors
///
/// Those of [`read`], when the bytes are not a Word file.
pub fn back(bytes: &[u8], notations: Option<&NotationSet>, folder: &Path) -> Result<Back, ConvertError> {
    let imported = read(bytes)?;
    let mut diagnostics = imported.diagnostics;
    // The changes of the co-author are signed with who saved the file, and dated now.
    diagnostics.retain(|said| said.code != super::UNSIGNED);
    let base = match &imported.original {
        Some(original) => through_word(original, notations, folder, &mut diagnostics),
        None => None,
    };
    Ok(Back {
        base,
        theirs: written(settled(imported.document))?,
        from: last_saved_by(bytes),
        files: imported.files,
        diagnostics,
    })
}

/// A document, given in the file format, as it comes back from a Word file nobody
/// touched. `None`, with a problem reported, when the text kept in the file cannot be read: the
/// merge then goes without a base.
fn through_word(
    original: &str,
    notations: Option<&NotationSet>,
    folder: &Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<String> {
    let acronyms: BTreeSet<String> =
        notations.map(NotationSet::acronym_names).unwrap_or_default().into_iter().collect();
    let seen = decker_doc::format::read(original, &acronyms)
        .ok()
        .and_then(|document| crate::docx::write(&document, notations, folder).ok())
        .and_then(|file| read(&file.bytes).ok())
        .and_then(|imported| written(settled(imported.document)).ok());
    if seen.is_none() {
        let message = "Could not read the original document kept in the Word file. The file is compared with the \
         current document, so details that Word does not keep may show as changes.";
        diagnostics.push(Diagnostic::warning("docx.base", Place::Document, message.to_string()));
    }
    seen
}

/// A document with its tracked changes accepted.
///
/// The merge shows what differs between the base and theirs as tracked changes of its
/// own; marks already in the texts would be in its way. The changes a co-author tracked
/// in Word are therefore taken as made, and show again as changes to the open document.
fn settled(mut document: Document) -> Document {
    // The stamp signs tracked changes the editor would make; accepting makes none.
    let stamp = Stamp { author: String::new(), date: String::new() };
    // Accepting cannot fail for the whole document (an error names a block that is not
    // there); if it did, the document is given as it is.
    let _ = Editor::new(&mut document, stamp).decide(&Scope::All, Decision::Accept);
    document
}

/// A document in the file format.
fn written(document: Document) -> Result<String, ConvertError> {
    decker_doc::format::write(&document).map_err(|error| ConvertError::Io {
        path: super::DOCUMENT_FILE.to_string(),
        source: std::io::Error::other(error.to_string()),
    })
}

/// Who saved the file last (`cp:lastModifiedBy` in `docProps/core.xml`), or "Word".
fn last_saved_by(bytes: &[u8]) -> String {
    let name = Package::open(bytes).ok().and_then(|package| package.text("docProps/core.xml")).and_then(|text| {
        let tree = roxmltree::Document::parse(&text).ok()?;
        let node = tree.descendants().find(|node| node.tag_name().name() == "lastModifiedBy")?;
        Some(node.text().unwrap_or_default().trim().to_string())
    });
    name.filter(|name| !name.is_empty()).unwrap_or_else(|| String::from("Word"))
}
