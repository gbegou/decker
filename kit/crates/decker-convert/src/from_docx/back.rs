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
//! So the export keeps the document as it was in the file (`docx/kept.rs`). That is the base. It is also *seen
//! through Word* here: written as a Word file and read back, with the same code. What the format loses is then lost
//! in it and in theirs alike, and only what the co-author did differs between the two. Whatever they left is put back
//! as it was sent ([`decker_doc::translated`]): a notation is a notation again, in a sentence they changed too.
//!
//! A Word file that decker did not write has no document kept: there is no base, and
//! the caller compares the file with the open document as it is.

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::edit::{Decision, Editor, Scope, Stamp};
use decker_doc::{resaved, signed_words, translated, Asked, Diagnostic, Document, Place, Printed, SignedWords};
use decker_science::NotationSet;

use super::package::Package;
use super::{read, File};
use crate::ConvertError;

/// A Word file read for a merge.
#[derive(Debug, Clone, PartialEq)]
pub struct Back {
    /// The document the co-author started from, in the file format; `None` when the file does not hold it (decker did
    /// not write it).
    pub base: Option<String>,
    /// The document the co-author has now, in the file format.
    pub theirs: String,
    /// Who saved the file last, as Word names them. When the file does not say, whoever tracked changes in it, or
    /// "Word".
    pub from: String,
    /// The words whose change was tracked in Word, with who changed them.
    pub signed: Vec<SignedWords>,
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
    let package = Package::open(bytes)?;
    let mut diagnostics = imported.diagnostics;
    // The changes of the co-author are signed with who saved the file, and dated now.
    diagnostics.retain(|said| said.code != super::UNSIGNED);
    let sent = imported.original.as_ref().and_then(|original| {
        let sent = settled(decker_doc::format::read(original, &acronyms(notations)).ok()?);
        let printed = Printed::new(&sent, Asked { notations, ..Asked::default() }).ok()?;
        let file = crate::docx::write(&printed, folder).ok()?;
        Some((sent, settled(read(&file.bytes).ok()?.document)))
    });
    if imported.original.is_some() && sent.is_none() {
        diagnostics.push(Diagnostic::warning("docx.base", Place::Document, NO_BASE.to_string()));
    }
    let signed = signed_words(&imported.document);
    let mut theirs = settled(imported.document);
    if let Some((_, seen)) = sent.as_ref().filter(|_| package.is_from_libreoffice()) {
        resaved(seen, &mut theirs);
        diagnostics.retain(|said| said.code != super::LIBREOFFICE);
        diagnostics.push(Diagnostic::warning(super::LIBREOFFICE, Place::Document, RESIZED.to_string()));
    }
    let theirs = sent.as_ref().map_or_else(|| theirs.clone(), |(sent, seen)| translated(sent, seen, &theirs));
    let from = last_saved_by(&package).or_else(|| signed.first().map(|one| one.author.clone()));
    Ok(Back {
        base: sent.map(|(sent, _)| written(sent)).transpose()?,
        theirs: written(theirs)?,
        from: from.unwrap_or_else(|| String::from("Word")),
        signed,
        files: imported.files,
        diagnostics,
    })
}

/// What is said when the document kept in the file cannot be read.
const NO_BASE: &str =
    "Could not read the original document kept in the Word file. The file is compared with the current \
                       document, so details that Word does not keep may show as changes.";

/// What is said of a file LibreOffice saved: what it changes by itself is not told from what the co-author did.
const RESIZED: &str = "LibreOffice saved this file. Pictures and columns without a set width stay that way, even if \
                       your co-author resized them.";

/// The names of the acronyms, which the reader of a document has to know.
fn acronyms(notations: Option<&NotationSet>) -> BTreeSet<String> {
    notations.map(NotationSet::acronym_names).unwrap_or_default().into_iter().collect()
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

/// Who saved the file last (`cp:lastModifiedBy` in `docProps/core.xml`).
fn last_saved_by(package: &Package) -> Option<String> {
    let name = package.text("docProps/core.xml").and_then(|text| {
        let tree = roxmltree::Document::parse(&text).ok()?;
        let node = tree.descendants().find(|node| node.tag_name().name() == "lastModifiedBy")?;
        Some(node.text().unwrap_or_default().trim().to_string())
    });
    name.filter(|name| !name.is_empty())
}
