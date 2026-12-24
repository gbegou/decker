//! A document as LaTeX: a `main.tex` a journal or a co-author can take.
//!
//! The export writes what the document *is* (sections, formulas, figures, citations),
//! and leaves to LaTeX what LaTeX does itself: numbering, cross-references, the list of
//! entries cited. The result is meant to be read and edited by a person:
//!
//! ```text
//! exported/
//!   main.tex         the document
//!   notations.tex    its notations as commands, when it has some
//!   references.bib   the bibliography, and every picture, at the paths the
//!   figures/…        document names them by
//! ```
//!
//! The modules are read in this order: `inline` (a text: words, styles, formulas,
//! citations), `blocks` (paragraphs, headings, lists, formulas), `floats` (figures,
//! tables, code), `preamble` (the class, the packages), `title` (the title block, as
//! the journal's record says), and this file, which puts them together.
//!
//! What LaTeX cannot be told is not dropped silently: each such place is a
//! [`Diagnostic`] in what [`write()`] gives.
//!
//! Tracked changes are written as if they were all accepted.

mod blocks;
mod floats;
mod formula;
mod inline;
mod languages;
mod preamble;
mod title;

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::{Diagnostic, Document};
use decker_layout::{resolve, ResolvedLayout};
use decker_science::notations::{LatexTarget, NotationSet};

use crate::ConvertError;

/// The folder of a document whose files go beside `main.tex`: a journal's class, its BibTeX
/// style.
pub(crate) const CLASS_FOLDER: &str = "latex";
/// The name of the main file of a document written as LaTeX.
pub const MAIN_FILE: &str = "main.tex";

/// The name of the file of the notations beside it.
pub const NOTATIONS_FILE: &str = "notations.tex";

/// A document written as LaTeX.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The LaTeX source: a whole file, from `\documentclass` to `\end{document}`.
    pub tex: String,
    /// What could not be written as the document has it, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
    /// The `babel` names of the languages the source loads (the document's among them):
    /// the notations may switch between those only.
    pub languages: BTreeSet<&'static str>,
}

/// What the functions of this module share while a document is written.
struct Writer<'a> {
    /// The document.
    document: &'a Document,
    /// Its layout, worked out.
    layout: ResolvedLayout,
    /// Its notations, if it has some.
    notations: Option<&'a NotationSet>,
    /// The packages the body turned out to need, besides those always loaded.
    packages: BTreeSet<&'static str>,
    /// The kinds of theorems the body uses: each is declared in the preamble.
    theorems: BTreeSet<String>,
    /// Whether an appendix was started: `\appendix` is written once.
    appendix: bool,
    /// Whether the document has an index: marks in its text, or the list itself.
    indexed: bool,
    /// Whether an entry is cited somewhere.
    cited: bool,
    /// Whether the list of the entries cited is written.
    listed: bool,
    /// The `babel` names of the languages the text uses besides the document's.
    languages: BTreeSet<&'static str>,
    /// The language in force where the writer is: the document's, or that of the block
    /// being written.
    language: String,
    /// The languages already said not to be writable, each is said once.
    unwritten_languages: BTreeSet<String>,
    /// What could not be written as it is.
    diagnostics: Vec<Diagnostic>,
}

/// Writes a document as LaTeX.
///
/// ```
/// use std::collections::BTreeSet;
///
/// let document = decker_doc::format::read("# Waves\n\nDeep *water*.\n", &BTreeSet::new())?;
/// let written = decker_convert::latex::write(&document, None);
/// assert!(written.tex.contains("\\section{Waves}"));
/// assert!(written.tex.contains("Deep \\emph{water}."));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn write(document: &Document, notations: Option<&NotationSet>) -> Written {
    let layout = resolve(&document.layout, &document.meta.language);
    let mut writer = Writer {
        document,
        layout,
        notations,
        packages: BTreeSet::new(),
        theorems: BTreeSet::new(),
        appendix: false,
        indexed: false,
        cited: false,
        listed: false,
        languages: BTreeSet::new(),
        language: document.meta.language.clone(),
        unwritten_languages: BTreeSet::new(),
        diagnostics: Vec::new(),
    };
    // The body first: it tells which packages and theorems the preamble declares.
    let body = writer.body();
    let title = writer.title();
    let preamble = writer.preamble();
    let tex = format!("{preamble}\n\\begin{{document}}\n\n{title}{body}\\end{{document}}\n");
    let mut languages = writer.languages;
    languages.extend(crate::languages::babel_or_english(&document.meta.language));
    Written { tex, diagnostics: writer.diagnostics, languages }
}

/// Writes `document` as LaTeX in the folder `to`, with its notations, its bibliography
/// and its pictures, which are copied from `from`, the folder of the document. Gives
/// what [`write()`] gives, and the names of the files written, the main one first.
///
/// # Errors
///
/// [`ConvertError::Io`] when a file cannot be written. A picture or a bibliography
/// that is not there is not an error: it is a diagnostic, and the rest is exported.
pub fn export(
    document: &Document,
    notations: Option<&NotationSet>,
    from: &Path,
    to: &Path,
) -> Result<(Written, Vec<String>), ConvertError> {
    // LaTeX knows no drawing of decker: each is written as a PDF beside its folder.
    let pictured = crate::drawings::as_pictures(document, from, crate::drawings::Kind::Pdf, "latex.drawing");
    let document = pictured.document.as_ref();
    let mut written = write(document, notations);
    written.diagnostics.extend(pictured.diagnostics);
    written.diagnostics.extend(crate::files::definitions_problem(from, "latex.definitions"));
    log::info!("writing a LaTeX project in {}", to.display());
    let mut files = vec![MAIN_FILE.to_string()];
    crate::files::write(to, MAIN_FILE, written.tex.as_bytes())?;
    for (name, content) in &pictured.pictures {
        crate::files::write(to, name, content)?;
    }
    if let Some(set) = notations {
        // A symbol that differs per language switches between the languages loaded.
        let loaded = |language: &str| {
            crate::languages::babel(language).filter(|name| written.languages.contains(name)).map(String::from)
        };
        match set.to_latex(&document.meta.language, LatexTarget::NomenclAcro, "", &loaded) {
            Ok(commands) => {
                crate::files::write(to, NOTATIONS_FILE, commands.as_bytes())?;
                files.push(NOTATIONS_FILE.to_string());
            }
            Err(error) => written.diagnostics.push(Diagnostic::error(
                "latex.notations",
                decker_doc::Place::Document,
                format!("Could not convert the notations to LaTeX: {error}."),
            )),
        }
    }
    for name in crate::files::companions(document) {
        if pictured.pictures.iter().any(|(made, _)| *made == name) {
            files.push(name);
            continue;
        }
        match std::fs::read(from.join(&name)) {
            Ok(content) => {
                crate::files::write(to, &name, &content)?;
                files.push(name);
            }
            Err(_) => written.diagnostics.push(Diagnostic::warning(
                "latex.missing-file",
                decker_doc::Place::File { name: name.clone(), line: None },
                format!("The file {name} is not in the document folder: it was not copied."),
            )),
        }
    }
    files.extend(class_files(from, to)?);
    Ok((written, files))
}

/// Copies the files of the folder `latex/` of the document beside `main.tex`: a journal's class
/// and styles that LaTeX does not come with. Gives their names.
fn class_files(from: &Path, to: &Path) -> Result<Vec<String>, ConvertError> {
    // No folder: nothing to copy.
    let Ok(entries) = std::fs::read_dir(from.join(CLASS_FOLDER)) else { return Ok(Vec::new()) };
    let mut copied = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == MAIN_FILE || name.starts_with('.') || !entry.path().is_file() {
            continue;
        }
        if let Ok(content) = std::fs::read(entry.path()) {
            crate::files::write(to, &name, &content)?;
            copied.push(name);
        }
    }
    copied.sort();
    Ok(copied)
}

/// A text with the characters LaTeX reads as commands written so that they print.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str(r"\textbackslash{}"),
            '{' | '}' | '$' | '&' | '#' | '%' | '_' => {
                out.push('\\');
                out.push(character);
            }
            '~' => out.push_str(r"\textasciitilde{}"),
            '^' => out.push_str(r"\textasciicircum{}"),
            // A space that does not break: LaTeX writes it `~`.
            '\u{a0}' => out.push('~'),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod journal_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_languages;
