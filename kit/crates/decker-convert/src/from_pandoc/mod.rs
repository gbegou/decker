//! A pandoc Markdown file read as a decker document.
//!
//! decker's own file, `document.md`, is already Markdown in pandoc's dialect (see
//! [`decker_doc::format`]). So this importer does not parse Markdown a second time: it
//! rewrites the file people write for pandoc into the file decker reads, and gives that
//! to [`decker_doc::format::read`]. The rewriting goes in three passes:
//!
//! 1. **The front** (`header.rs`): the TeX definitions some files start with
//!    (`\newcommand{\velocity}{…}`, as the pandoc export writes them), and the YAML
//!    header between two `---` lines, which becomes the [`decker_doc::Metadata`].
//! 2. **The blocks** (`blocks.rs`, `lists.rs`, `tables.rs`), line by line: what pandoc
//!    reads and decker does not is written as decker has it, or kept and reported. The
//!    notes written apart (`[^1]: …`) and the targets of links written apart
//!    (`[id]: https://…`) are taken out, to be put back where they are used.
//! 3. **The texts** (`inline.rs`, `math.rs`): in every line that is not code, the
//!    formulas, which are TeX in pandoc, become Typst math (with
//!    [`crate::math::from_latex::to_typst`]); `_emphasis_` becomes `*emphasis*`, a note
//!    `[^1]` becomes `^[its text]`, a link `[text][id]` becomes `[text](target)`.
//!
//! | pandoc writes | decker reads |
//! |---|---|
//! | `$\alpha^2$`, `\(…\)`; `$$…$$`, `\[…\]`, `\begin{equation}…` | `$alpha^2$`; `$$ … $$ {#eq:x}` on lines of their own |
//! | `Title` over `=====` or `-----` | `# Title`, `## Title` |
//! | `* item`, `+ item`, `#. item`, `(1) item`, nested by two or three spaces | `- item`, `1. item`, four spaces a level |
//! | `[^1]` and `[^1]: The note.` | `^[The note.]` |
//! | `[text][id]`, `[id]`, `<https://…>` | `[text](https://…)` |
//! | `_italic_`, `__bold__`, `<em>`, `<sup>` | `*italic*`, `**bold**`, `^…^` |
//! | ```` ~~~ {.python #lst:x caption="…"} ```` | ```` ```python ```` then `: … {#lst:x}` |
//! | code indented by four spaces | code between backticks |
//! | `::: proof`, `::: {.theorem #thm:x}` | `::: {.proof}`, the same |
//! | `Table: caption` before or after a table, a table without outer `\|` | `: caption` after it, `\| … \|` |
//! | a term then `:   definition` | the term in bold, then the definition |
//! | `\begin{tikzpicture}…` and other LaTeX environments | raw LaTeX |
//! | `\ref{x}`, `\cite{x}`, `\citet{x}` | `@x`, `[@x]`, `@x` |
//! | `\| line` (a line block) | lines ended by a backslash |
//!
//! Kept and reported, since decker has no such thing: grid tables and simple tables
//! (kept as code, to be redone as pipe tables), horizontal rules and HTML comments (left
//! out), divs of a class decker does not know (their content kept, the class dropped),
//! HTML tags it cannot translate, TeX commands it does not know, keys of the YAML header
//! it does not use.
//!
//! # What comes back different
//!
//! The pandoc export ([`crate::pandoc::write`]) read back with [`read`] gives the same
//! document, apart from what that export changes on purpose (tracked changes accepted,
//! comments dropped, acronyms as words, index marks dropped, layout left out) and these:
//!
//! - a displayed formula is numbered when it has a label or a numbering environment, as
//!   pandoc-crossref has it: a numbered formula without a label comes back unnumbered;
//! - a formula goes to TeX and back, so its Typst may be written differently (the same
//!   formula, with other spaces or parentheses), and a notation comes back expanded;
//! - the authors' e-mail addresses and ORCID identifiers are not in the export;
//! - a table of contents (`toc: true`) comes back at the start of the document.
//!
//! Reading never fails: what is not understood is kept as text, and said.

mod blocks;
mod header;
mod inline;
mod lists;
mod math;
mod tables;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use decker_doc::{Diagnostic, Document, Place};

use crate::{ConvertError, Imported};

/// The name of the file of the text in a document's folder.
const DOCUMENT_FILE: &str = "document.md";

/// A line of the body as decker reads it, after the pass over the blocks.
struct Line {
    /// The text of the line.
    text: String,
    /// The number of the line of the source it comes from, from 1.
    number: usize,
    /// Whether the line is code, a raw block or a fence of one: its text is not
    /// Markdown, and the pass over the texts leaves it as it is.
    verbatim: bool,
}

/// A note written apart from the text, `[^id]: The note.`.
struct Note {
    /// Its text, as Markdown on one line.
    text: String,
    /// The line it starts on.
    number: usize,
}

/// What the passes share while a file is read.
struct Importer<'a> {
    /// The name of the source file, for the diagnostics.
    file: &'a str,
    /// The notes written apart, by their identifier.
    notes: BTreeMap<String, Note>,
    /// The targets of the links written apart, by their identifier in lower case.
    links: BTreeMap<String, String>,
    /// The TeX definitions of the file (`\newcommand…`), put before each formula so that
    /// the conversion expands them.
    macros: String,
    /// How many notes are being read inside one another: a note that names itself would
    /// otherwise be read for ever.
    depth: usize,
    /// What was already reported, so that each thing is said once.
    reported: BTreeSet<String>,
    /// What was not understood, and what was done instead.
    diagnostics: Vec<Diagnostic>,
}

/// Reads pandoc Markdown as a decker document. `file` is the name of the source, for the
/// diagnostics.
///
/// ```
/// let source = "---\ntitle: Waves\nauthor: Ana Le Gall\n---\n\nOverview\n========\n\n\
///               Deep _water_ $\\alpha \\leq 1$.[^1]\n\n[^1]: A note.\n";
/// let imported = decker_convert::from_pandoc::read(source, "paper.md");
/// assert_eq!(imported.document.meta.title.to_plain(), "Waves");
/// let written = decker_doc::format::write(&imported.document)?;
/// assert!(written.contains("# Overview"));
/// assert!(written.contains("Deep *water* $alpha <= 1$.^[A note.]"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn read(source: &str, file: &str) -> Imported {
    let source = tidy(source);
    let lines: Vec<&str> = source.lines().collect();
    let mut importer = Importer {
        file,
        notes: BTreeMap::new(),
        links: BTreeMap::new(),
        macros: String::new(),
        depth: 0,
        reported: BTreeSet::new(),
        diagnostics: Vec::new(),
    };
    let front = importer.front(&lines);
    let body = importer.blocks(&lines[front.body..], front.body + 1);
    let markdown = importer.texts(&body);
    let mut document = importer.document(&markdown);
    if let Some(yaml) = &front.yaml {
        importer.metadata(yaml, &mut document);
    }
    let files = crate::files::companions(&document);
    Imported { document, files, made: Vec::new(), diagnostics: importer.diagnostics }
}

/// Reads the pandoc Markdown file `from` and writes the decker document in the folder
/// `to`: `document.md`, and beside it the pictures and the bibliographies, copied from
/// the folder of `from`.
///
/// # Errors
///
/// [`ConvertError::Io`] when `from` cannot be read or a file cannot be written;
/// [`ConvertError::Outside`] when a picture is named by a path that leads out of the
/// folder. A picture that is not there is not an error: it is a diagnostic.
pub fn import(from: &Path, to: &Path) -> Result<Imported, ConvertError> {
    let io = |source| ConvertError::Io { path: from.display().to_string(), source };
    let bytes = std::fs::read(from).map_err(io)?;
    // A file that is not UTF-8 is read all the same, its odd bytes replaced.
    let source = String::from_utf8_lossy(&bytes);
    let folder = from.parent().unwrap_or(Path::new("."));
    let name = from.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let mut imported = read(&source, &name);
    let text = decker_doc::format::write(&imported.document).map_err(|error| ConvertError::Io {
        path: DOCUMENT_FILE.to_string(),
        source: std::io::Error::other(error.to_string()),
    })?;
    crate::files::write(to, DOCUMENT_FILE, text.as_bytes())?;
    for file in &imported.files {
        match std::fs::read(folder.join(file)) {
            Ok(content) => crate::files::write(to, file, &content)?,
            Err(_) => imported.diagnostics.push(Diagnostic::warning(
                "pandoc.missing-file",
                Place::File { name: file.clone(), line: None },
                format!("The file {file} is not beside the Markdown file: it was not copied."),
            )),
        }
    }
    Ok(imported)
}

/// The source with its lines ended by one character, and the tabs that start a line
/// made spaces (four a tab, as pandoc counts them), so that indentation is counted once.
fn tidy(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for line in source.replace("\r\n", "\n").split_inclusive('\n') {
        let tabs = line.len() - line.trim_start_matches([' ', '\t']).len();
        out.push_str(&line[..tabs].replace('\t', "    "));
        out.push_str(&line[tabs..]);
    }
    out
}

impl Importer<'_> {
    /// Notes something that was not understood, or was changed, at a line of the source.
    fn remark(&mut self, code: &'static str, line: usize, message: String) {
        let place = Place::File { name: self.file.to_string(), line: Some(line) };
        self.diagnostics.push(Diagnostic::warning(code, place, message));
    }

    /// Notes something done to the source that loses nothing that matters (a note,
    /// not a warning), once for each `key`.
    fn mention(&mut self, key: &str, code: &'static str, line: usize, message: String) {
        if self.reported.insert(key.to_string()) {
            let place = Place::File { name: self.file.to_string(), line: Some(line) };
            self.diagnostics.push(Diagnostic::note(code, place, message));
        }
    }

    /// Notes something that was not understood, once for each `key`.
    fn remark_once(&mut self, key: &str, code: &'static str, line: usize, message: String) {
        if self.reported.insert(key.to_string()) {
            self.remark(code, line, message);
        }
    }

    /// The pass over the texts: each run of lines that are not code, up to an empty
    /// line, is rewritten as a whole (a formula or an emphasis may go over several
    /// lines); the code is kept. Gives the body as decker reads it.
    fn texts(&mut self, lines: &[Line]) -> String {
        let mut out = String::new();
        let mut at = 0;
        while at < lines.len() {
            let line = &lines[at];
            if line.verbatim || line.text.trim().is_empty() {
                out.push_str(&line.text);
                out.push('\n');
                at += 1;
                continue;
            }
            let count = lines[at..].iter().take_while(|line| !line.verbatim && !line.text.trim().is_empty()).count();
            let chunk: Vec<&str> = lines[at..at + count].iter().map(|line| line.text.as_str()).collect();
            out.push_str(&self.inline(&chunk.join("\n"), line.number));
            out.push('\n');
            at += count;
        }
        out
    }

    /// The document decker reads from the rewritten body.
    fn document(&mut self, markdown: &str) -> Document {
        // A body that starts with `+++` would be read as decker's own header.
        let markdown = if markdown.starts_with("+++") { format!("\n{markdown}") } else { markdown.to_string() };
        match decker_doc::format::read(&markdown, &BTreeSet::new()) {
            Ok(document) => document,
            Err(error) => {
                let message = format!("The text could not be read: {error}.");
                self.diagnostics.push(Diagnostic::error("pandoc.body", Place::Document, message));
                Document::new()
            }
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_blocks;
