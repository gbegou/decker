//! A document as pandoc Markdown: one `.md` file that `pandoc` turns into Word, HTML,
//! EPUB and the rest.
//!
//! ```text
//! exported/
//!   paper.md         the document
//!   references.bib   the bibliography, and every picture, at the paths the
//!   figures/…        document names them by
//! ```
//!
//! and then, for instance:
//!
//! ```text
//! pandoc --filter pandoc-crossref --citeproc paper.md -o paper.docx
//! ```
//!
//! decker's own file, `document.md`, is already pandoc's dialect with the conventions of
//! pandoc-crossref (`@fig:tank`, `{#eq:one}`, `[@knuth1984, p. 3]`). So the export does
//! not write the blocks itself: it makes a copy of the document that pandoc can read
//! as it is, and gives that copy to [`decker_doc::format::write`]. The copy differs from
//! the document in this:
//!
//! - its formulas are TeX math, not Typst math (`crate::math::latex` converts them);
//!   one that cannot be converted keeps its Typst source in a code span, and is reported;
//! - its tracked changes are accepted, and its comments are dropped;
//! - an acronym (`@dns`) is the words of its short form (its long form where the text
//!   asks for it), from the notations, or its key without them;
//! - index marks are dropped: pandoc makes no index;
//! - labels and cross-references are those of pandoc-crossref, and theorems have their heading (`labels.rs`);
//! - a table has no widths, no merged cells and one header row: pandoc prints such attributes as text;
//! - it has no header and no layout: pandoc gets the title block from the YAML header
//!   this module writes (`header.rs`), and a layout is decker's.
//!
//! The notations become TeX commands (`\newcommand{\velocity}{…}`) written at the very
//! top of the file, before the YAML header: pandoc reads such definitions and expands
//! them in every formula that follows, whatever the output, and leaves them out of what
//! it writes. They come first so that the formulas of the title and of the abstract are
//! expanded too.
//!
//! The modules are read in this order: `prepare` (the copy), `labels` (cross-references), `header` (the YAML), and
//! this file, which puts them together.

mod header;
mod labels;
mod prepare;

use std::path::Path;

use decker_doc::{ApartParts, Diagnostic, Document, Place};
use decker_science::notations::{LatexTarget, NotationSet};
use decker_text::{InlineKind, Text};

use crate::anonymous::Cleaner;
use crate::ConvertError;
use prepare::Preparer;

/// The name the exports give the Markdown file when they are asked for a folder.
pub const MAIN_FILE: &str = "main.md";

/// A document written as pandoc Markdown.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The Markdown: a whole file, with its YAML header.
    pub markdown: String,
    /// What could not be written as the document has it, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
}

/// Writes a document as pandoc Markdown.
///
/// ```
/// use std::collections::BTreeSet;
///
/// let source = "+++\ntitle = \"Waves\"\n+++\n\nDeep $alpha$ water.\n";
/// let document = decker_doc::format::read(source, &BTreeSet::new())?;
/// let written = decker_convert::pandoc::write(&document, None);
/// assert!(written.markdown.starts_with("---\ntitle: \"Waves\"\n"));
/// assert!(written.markdown.contains("Deep $\\alpha$ water."));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn write(document: &Document, notations: Option<&NotationSet>) -> Written {
    let in_paper = notations.map(|set| document.notations_as_printed(set));
    let notations = in_paper.as_deref();
    let shown = crate::anonymous::document(document);
    let document = shown.as_ref();
    let mut preparer = Preparer::new(notations, document);
    let copy = preparer.document(document);
    let title = preparer.text(document.meta.title.clone(), &Place::Document);
    let summary = preparer.text(document.meta.summary.clone(), &Place::Document);
    preparer.diagnostics.extend(counted_together(document));
    let mut markdown = definitions(document, notations, &mut preparer.diagnostics);
    let header = header::Header {
        meta: &document.meta,
        title: &title,
        summary: &summary,
        packages: &preparer.packages,
        contents: preparer.contents,
        listings: preparer.listings,
        words: &preparer.labels.words,
    };
    markdown.push_str(&header.write());
    // The copy has no title block and no layout, so the writer gives its blocks alone. What
    // is exported is one file, whatever files the chapters are kept in.
    match decker_doc::format::write(&copy.in_one_file()) {
        Ok(body) if !body.is_empty() => {
            if !markdown.is_empty() {
                markdown.push('\n');
            }
            markdown.push_str(&languages_joined(&body));
        }
        Ok(_) => {}
        Err(error) => preparer.diagnostics.push(Diagnostic::error(
            "pandoc.body",
            Place::Document,
            format!("Could not write the document text: {error}."),
        )),
    }
    preparer.diagnostics.extend(crate::files::review_problem(document, "pandoc.review"));
    Written { markdown: preparer.labels.numbers_alone(markdown), diagnostics: preparer.diagnostics }
}

/// Writes `document` as pandoc Markdown in the file `to` (`exported/paper.md`), and
/// copies its bibliography and its pictures from `from`, the folder of the document, to
/// the folder of `to`. Gives what [`write()`] gives, and the names of the files written,
/// relative to that folder, the Markdown one first.
///
/// # Errors
///
/// [`ConvertError::Io`] when a file cannot be written; [`ConvertError::Outside`] when
/// `to` names no file. A picture or a bibliography that is not there is not an error:
/// it is a diagnostic, and the rest is exported.
pub fn export(
    document: &Document,
    notations: Option<&NotationSet>,
    from: &Path,
    to: &Path,
) -> Result<(Written, Vec<String>), ConvertError> {
    // `to` is a file: the companions go in its folder. `Path::new("")` is the current
    // folder, for a `to` given without one.
    let folder = to.parent().unwrap_or(Path::new(""));
    let Some(name) = to.file_name().and_then(|name| name.to_str()) else {
        return Err(ConvertError::Outside(to.display().to_string()));
    };
    log::info!("writing Markdown for pandoc: {}", to.display());
    let mut cleaner = Cleaner::of(document);
    let in_paper = notations.map(|set| document.notations_as_printed(set));
    let notations = in_paper.as_deref();
    let printed = document.as_printed();
    let document = printed.as_ref();
    // pandoc knows no drawing of decker: each is written as a PDF beside its folder.
    let pictured = crate::drawings::as_pictures(document, from, crate::drawings::Kind::Pandoc, "pandoc.drawing");
    let document = pictured.document.as_ref();
    let mut written = write(document, notations);
    written.diagnostics.extend(pictured.diagnostics);
    written.diagnostics.extend(crate::files::definitions_problem(from, "pandoc.definitions"));
    crate::files::write(folder, name, written.markdown.as_bytes())?;
    let mut files = vec![name.to_string()];
    for companion in crate::files::companions(document) {
        if let Some((_, content)) = pictured.pictures.iter().find(|(made, _)| *made == companion) {
            crate::files::write(folder, &companion, content)?;
            files.push(companion);
            continue;
        }
        match crate::files::own(from, &companion) {
            Ok(content) => {
                crate::files::write(folder, &companion, &cleaner.file(&companion, content))?;
                files.push(companion);
            }
            Err(_) => written.diagnostics.push(Diagnostic::warning(
                "pandoc.missing-file",
                Place::File { name: companion.clone(), line: None },
                format!("The file {companion} is not in the document folder: it was not copied."),
            )),
        }
    }
    written.diagnostics.extend(cleaner.finish());
    Ok((written, files))
}

/// What to say of a document where parts counted apart cite or have notes: pandoc has no footnote with a mark of its own, and
/// numbers the entries as they come.
fn counted_together(document: &Document) -> Option<Diagnostic> {
    let mut parts = ApartParts::of(&document.meta);
    let has_note = |text: &Text| text.inlines().iter().any(|inline| matches!(inline.kind, InlineKind::Note(_)));
    let counts = |text: &Text| has_note(text) || !decker_doc::citations(text).is_empty();
    let first = document
        .blocks()
        .iter()
        .filter(|block| parts.next(block).is_some())
        .find(|block| block.kind.parts().iter().filter_map(|part| block.kind.text(part)).any(counts))?;
    let message = "pandoc numbers the footnotes and the citations of every part together: their numbers may \
                   differ from those in another edition.";
    Some(Diagnostic::note("pandoc.edition-numbers", Place::Block(first.id), message))
}

/// The notations as TeX commands, one per line, then an empty line; empty without
/// notations.
///
/// They are the definitions of the file `NotationSet::to_latex` writes for LaTeX: the
/// lines after its comment `% Styles and notations`, up to the next empty line. The rest
/// of that file (the lists of notations, the acronyms) is for LaTeX packages pandoc does
/// not have.
fn definitions(document: &Document, notations: Option<&NotationSet>, diagnostics: &mut Vec<Diagnostic>) -> String {
    let Some(spelled) = notations.map(crate::notation_latex::spelled) else {
        return String::new();
    };
    for why in spelled.problems {
        diagnostics.push(Diagnostic::warning("pandoc.notation", Place::Document, why));
    }
    let set = &spelled.set;
    let latex = match set.to_latex(&document.meta.language, LatexTarget::NomenclAcro, "", &|_| None) {
        Ok(latex) => latex,
        Err(error) => {
            let message = format!("Could not convert the notations to TeX commands: {error}.");
            diagnostics.push(Diagnostic::error("pandoc.notations", Place::Document, message));
            return String::new();
        }
    };
    let lines: Vec<&str> = latex
        .lines()
        // `skip_while` drops lines until the first one the test says no to; `skip(1)`
        // then drops the comment itself.
        .skip_while(|line| line.trim() != "% Styles and notations")
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("{}\n\n", lines.join("\n"))
}

/// The text with one `:::` block for neighbors in a same language, where decker writes one around each: the items
/// of a list in an English chapter are then one list for pandoc, and its numbers go on.
fn languages_joined(body: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    // What the open blocks between `:::` are opened with, and the backticks of the code that is open.
    let mut open: Vec<&str> = Vec::new();
    let mut code: Option<&str> = None;
    // The language block that ended last, if nothing but an empty line was written since.
    let mut ended: Option<&str> = None;
    let is_item = |line: &str| {
        let line = line.trim_start().trim_start_matches(|letter: char| letter.is_ascii_digit());
        line.starts_with("- ") || line.starts_with(". ")
    };
    let mut lines = body.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(fence) = code {
            code = (line.trim() != fence).then_some(fence);
        } else if line.starts_with("```") {
            code = Some(&line[..line.len() - line.trim_start_matches('`').len()]);
        } else if line == ":::" {
            ended = open.pop().filter(|opened| opened.starts_with("::: {lang=\""));
            out.push(line);
            continue;
        } else if line.starts_with(":::") {
            open.push(line);
            if ended == Some(line) {
                // Without the end of the one before; two items follow each other without an empty line.
                out.truncate(out.len() - 2);
                let items = out.last().is_some_and(|before| is_item(before));
                if !(items && lines.peek().is_some_and(|next| is_item(next))) {
                    out.push("");
                }
                ended = None;
                continue;
            }
        }
        if !line.is_empty() {
            ended = None;
        }
        out.push(line);
    }
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_languages;
