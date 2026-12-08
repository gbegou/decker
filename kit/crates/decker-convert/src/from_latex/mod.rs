//! A LaTeX document read as a decker document.
//!
//! `decker-tex` reads the source into a tree (groups, commands with their arguments,
//! environments, formulas), with the author's macros already expanded. This module
//! says what that tree means: `\section{…}` is a heading, `figure` an environment
//! that holds pictures and a caption, `\citep{…}` a citation.
//!
//! The modules are read in this order:
//!
//! | file | reads |
//! |---|---|
//! | `mod.rs` (this file) | the interface, and what the others share |
//! | `front.rs` | the title, the authors, the abstract, the class |
//! | `blocks.rs` | the body: paragraphs, headings, lists, theorems, formulas |
//! | `floats.rs` | figures, tables and code |
//! | `inline.rs` | a text: words and their styles, citations, references, notes |
//! | `characters.rs` | the characters LaTeX writes as commands (`\'e`, `\ss`, `---`) |
//! | `formula.rs` | formulas, given to `crate::math` |
//!
//! Reading never fails: LaTeX is a programming language and nobody reads all of it.
//! What is not understood is left out or kept as text, and said: each such place is
//! a [`Diagnostic`] in what [`read`] gives, with the line of the source.

mod blocks;
mod characters;
mod floats;
mod formula;
mod front;
mod inline;

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::{BlockAttrs, BlockKind, Diagnostic, Document, Place};
use decker_tex::{inline_inputs, Node, Reader, Span};

use crate::ConvertError;

/// The name of the file of the text in a document's folder.
const DOCUMENT_FILE: &str = "document.md";

/// How deep `\input` files may read other files before reading stops: a file that
/// reads itself would otherwise never end.
const INPUT_DEPTH: usize = 20;

/// A LaTeX document read as a decker document.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The document.
    pub document: Document,
    /// The files the document names: its pictures and its bibliographies, as they are
    /// written in the document (relative to its folder).
    pub files: Vec<String>,
    /// What was not understood, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
}

/// What the functions of this module share while a document is read.
struct Importer<'a> {
    /// The source, for the lines of the diagnostics.
    source: &'a str,
    /// The name of the source file, for the diagnostics.
    file: &'a str,
    /// The document being built: its title block and its layout.
    document: Document,
    /// Its blocks, in order, before they are given to the document.
    blocks: Vec<(BlockAttrs, BlockKind)>,
    /// The environments that are theorems, with the kind of each: those every paper
    /// uses, and those the preamble declares with `\newtheorem`.
    theorems: Vec<(String, String)>,
    /// Whether `\appendix` was met: the headings after it are appendices.
    appendix: bool,
    /// The pictures met.
    pictures: Vec<String>,
    /// The commands already reported as unknown: each is said once.
    unknown: BTreeSet<String>,
    /// What was not understood.
    diagnostics: Vec<Diagnostic>,
}

/// Reads LaTeX source as a decker document. `file` is the name of the source, for the
/// diagnostics; the files it reads with `\input` are to be put in place first (see
/// [`import`], which does it).
///
/// ```
/// let source = r"\documentclass{article}
/// \title{Waves}
/// \begin{document}
/// \maketitle
/// \section{Introduction}
/// Deep \emph{water}, see~\cite{stokes1847}.
/// \end{document}";
/// let imported = decker_convert::from_latex::read(source, "main.tex");
/// let written = decker_doc::format::write(&imported.document)?;
/// assert!(written.contains("# Introduction"));
/// assert!(written.contains("Deep *water*, see\u{a0}[@stokes1847]."));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn read(source: &str, file: &str) -> Imported {
    let tree = Reader::new().read_document(source);
    let mut importer = Importer {
        source,
        file,
        document: Document::new(),
        blocks: Vec::new(),
        theorems: blocks::usual_theorems(),
        appendix: false,
        pictures: Vec::new(),
        unknown: BTreeSet::new(),
        diagnostics: Vec::new(),
    };
    for problem in &tree.problems {
        importer.remark(problem.kind.code(), problem.span, problem.message.clone());
    }
    importer.front(&tree);
    importer.body(&tree.body);
    for (attrs, kind) in std::mem::take(&mut importer.blocks) {
        let end = importer.document.blocks().len();
        importer.document.insert(end, attrs, kind);
    }
    let mut files = importer.document.meta.bibliography.clone();
    files.extend(importer.pictures);
    let mut seen = BTreeSet::new();
    // `retain` keeps the names the function says yes to; `insert` says whether the
    // name is new to the set.
    files.retain(|name| seen.insert(name.clone()));
    Imported { document: importer.document, files, diagnostics: importer.diagnostics }
}

/// Reads the LaTeX file `from`, with the files it reads with `\input`, and writes the
/// decker document in the folder `to`: `document.md`, and beside it the pictures and
/// the bibliographies, copied from the folder of `from`.
///
/// # Errors
///
/// [`ConvertError::Io`] when `from` cannot be read or a file cannot be written. A
/// picture that is not there is not an error: it is a diagnostic.
pub fn import(from: &Path, to: &Path) -> Result<Imported, ConvertError> {
    let io = |source| ConvertError::Io { path: from.display().to_string(), source };
    let main = std::fs::read_to_string(from).map_err(io)?;
    let folder = from.parent().unwrap_or(Path::new("."));
    // LaTeX adds `.tex` to a name that has no extension.
    let input = |name: &str| {
        std::fs::read_to_string(folder.join(name))
            .or_else(|_| std::fs::read_to_string(folder.join(format!("{name}.tex"))))
            .ok()
    };
    let inlined = inline_inputs(&main, &input, INPUT_DEPTH);
    let name = from.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let mut imported = read(&inlined.text, &name);
    for problem in &inlined.problems {
        let place = Place::File { name: name.clone(), line: Some(problem.line(&inlined.text)) };
        imported.diagnostics.push(Diagnostic::warning(problem.kind.code(), place, problem.message.clone()));
    }
    let text = decker_doc::format::write(&imported.document).map_err(|error| ConvertError::Io {
        path: DOCUMENT_FILE.to_string(),
        source: std::io::Error::other(error.to_string()),
    })?;
    crate::files::write(to, DOCUMENT_FILE, text.as_bytes())?;
    for file in &imported.files {
        match std::fs::read(folder.join(file)) {
            Ok(content) => crate::files::write(to, file, &content)?,
            Err(_) => imported.diagnostics.push(Diagnostic::warning(
                "latex.missing-file",
                Place::File { name: file.clone(), line: None },
                format!("The file {file} is not beside the LaTeX source: it was not copied."),
            )),
        }
    }
    Ok(imported)
}

impl Importer<'_> {
    /// Notes something that was not understood, at a place of the source.
    fn remark(&mut self, code: &'static str, span: Span, message: String) {
        let place = Place::File { name: self.file.to_string(), line: Some(span.line(self.source)) };
        self.diagnostics.push(Diagnostic::warning(code, place, message));
    }

    /// Notes a command that is not known, once for each name.
    fn unknown_command(&mut self, name: &str, span: Span) {
        if self.unknown.insert(name.to_string()) {
            self.remark("latex.unknown-command", span, format!("The command \\{name} is not known: it was left out."));
        }
    }
}

/// The text of nodes without the spaces around it.
fn trimmed(nodes: &[Node]) -> String {
    decker_tex::text_of(nodes).trim().to_string()
}

#[cfg(test)]
mod tests;
