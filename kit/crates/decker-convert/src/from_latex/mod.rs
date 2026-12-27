//! A LaTeX document read as a decker document.
//!
//! `decker-tex` reads the source into a tree (groups, commands with their arguments,
//! environments, formulas), with the author's macros already expanded, but those that
//! are symbols of formulas, which become notations. This module
//! says what that tree means: `\section{…}` is a heading, `figure` an environment
//! that holds pictures and a caption, `\citep{…}` a citation.
//!
//! The modules are read in this order:
//!
//! | file | reads |
//! |---|---|
//! | `mod.rs` (this file) | the interface, and what the others share |
//! | `authors.rs` | the authors and their institutions |
//! | `front.rs` | the title, the authors, the abstract, the class |
//! | `plain_front.rs` | the title block of LaTeX's own classes: institutions and addresses under the names, keywords |
//! | `page.rs` | the page of LaTeX's own classes: paper, size of type, columns, spacing |
//! | `geometry.rs` | the margins the preamble sets: `geometry`, `fullpage`, `\setlength` |
//! | `preamble.rs` | what the preamble and the styles beside the source say of the page |
//! | `blocks.rs` | the body: paragraphs, headings, lists, theorems, formulas |
//! | `floats.rs` | figures, tables and code |
//! | `inline.rs` | a text: words and their styles, citations, references, notes |
//! | `characters.rs` | the characters LaTeX writes as commands (`\'e`, `\ss`, `---`) |
//! | `formula.rs` | formulas, given to `crate::math` |
//! | `listed.rs` | the entries cited, when the source lists them itself (`thebibliography`) |
//! | `biblatex.rs` | the entries of a `.bbl` file biblatex made, as a `.bib` file |
//! | `macros.rs` | the macros and acronyms of a preamble, for the manager of notations |
//! | `notations.rs` | the macros of formulas kept as notations of the document |
//! | `styles.rs` | the macros of the author's own `.sty` files |
//! | `checks.rs` | the labels and the entries the text names, checked at the end |
//!
//! Reading never fails: LaTeX is a programming language and nobody reads all of it.
//! What is not understood is left out or kept as text, and said: each such place is
//! a [`Diagnostic`] in what [`read`] gives, with the line of the source.

mod authors;
mod biblatex;
mod blocks;
mod characters;
mod checks;
mod floats;
mod formula;
mod front;
mod geometry;
mod inline;
mod languages;
mod listed;
mod macros;
mod marked;
mod notations;
mod page;
mod plain_front;
mod preamble;
mod styles;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use decker_doc::{BlockAttrs, BlockKind, Diagnostic, Document, Place};
use decker_tex::{inline_inputs, Node, NodeKind, Reader, Span};
use decker_text::Text;

use styles::Styles;

use crate::chapters::{Chapters, Put};
use crate::ConvertError;

/// How deep `\input` files may read other files before reading stops: a file that
/// reads itself would otherwise never end.
const INPUT_DEPTH: usize = 20;

// What the importers give is shared by all of them: `pub use` makes it reachable from
// here too, as `from_latex::Imported`.
pub use crate::Imported;
pub use macros::{read_acronyms, read_macros, ReadAcronym, ReadMacro};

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
    /// The notes a title marks, by their marks.
    title_notes: BTreeMap<String, Text>,
    /// Whether `\appendix` was met: the headings after it are appendices.
    appendix: bool,
    /// The pictures met.
    pictures: Vec<String>,
    /// The folders `\graphicspath` names, where pictures are looked for too
    /// (`images/`).
    picture_folders: Vec<String>,
    /// The figures drawn in LaTeX itself: the file that keeps the source of each, and the
    /// source.
    drawings: Vec<(String, String)>,
    /// The works the source lists itself: the key of each, and its text.
    listed: Vec<(String, String)>,
    /// The entries of a `.bbl` file made by biblatex: the key of each, and its entry
    /// written for a `.bib` file.
    entries: Vec<(String, String)>,
    /// The labels that name no block of their own (one written in a paragraph names
    /// the section it is in), with the label that stands for each.
    aliases: BTreeMap<String, String>,
    /// The labels referred to, each with the place of its first reference: those that
    /// name nothing are said once the whole document is read.
    references: BTreeMap<String, Span>,
    /// The keys of the entries cited, each with the place of its first citation.
    citations: BTreeMap<String, Span>,
    /// The macros of formulas kept as notations.
    symbols: notations::Symbols,
    /// The acronyms the source defines, by name.
    acronyms: BTreeSet<String>,
    /// The names of the people who made the tracked changes, by the short name the changes
    /// give (`\definechangesauthor[name={Ana Ruiz}]{AR}`).
    reviewers: BTreeMap<String, String>,
    /// The files beside the source: its pictures, its bibliography.
    beside: &'a Beside<'a>,
    /// The files `\include` put in the source.
    chapters: Chapters,
    /// The environments already reported as unknown.
    unknown_environments: BTreeSet<String>,
    /// The commands already reported as unknown: each is said once.
    unknown: BTreeSet<String>,
    /// The language the blocks being read are in when it is not the document's
    /// (`otherlanguage`, `\selectlanguage`); `None` for the document's own.
    block_language: Option<String>,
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
    read_with(source, file, &Beside { picture: &|_| None, file: &|_| None, bbl: None, included: &[] })
}

/// What the importer may read beside the source: [`read`] has nothing beside it,
/// [`import`] reads the folder of the source.
struct Beside<'a> {
    /// The file a picture is in, from the name the source gives it (which may lack its
    /// extension), or `None` to keep the name as it is.
    picture: &'a dyn Fn(&str) -> Option<String>,
    /// The text of a file of the folder, by its name; `None` when it is not there.
    file: &'a dyn Fn(&str) -> Option<String>,
    /// The text of the file BibTeX made beside the source, if there is one: the entries
    /// are read from it when the `.bib` file is not there.
    bbl: Option<&'a str>,
    /// The files put in the source by `\include`: each chapter in them keeps a file of its own.
    included: &'a [Put],
}

/// Reads LaTeX source as [`read`] does, with the files beside it.
fn read_with(source: &str, file: &str, beside: &Beside) -> Imported {
    let mut reader = reader_for(source);
    let mut tree = reader.read_document(source);
    let own = Styles::of(&tree.packages, beside.file);
    // Read a first time to see which commands nothing knows, when a style may know them.
    let unknown = || {
        let mut names = interpret(source, file, beside, &tree, notations::Symbols::default()).1;
        // Known as commands of packages, but a style that defines them means its own.
        names.extend(notations::OF_PACKAGES.map(str::to_string));
        names
    };
    if !own.is_empty() && own.lend(&unknown(), &mut reader) {
        tree = reader.read_document(source);
    }
    let (symbols, kept) = notations::Symbols::of(&tree, &reader, source);
    if !kept.is_empty() {
        reader.kept = kept;
        tree = reader.read_document(source);
    }
    styles::add_theorems(&own, &mut tree);
    interpret(source, file, beside, &tree, symbols).0
}

/// Says what the tree of a source means. Gives the document, and the names of the commands nothing
/// knows.
fn interpret(
    source: &str,
    file: &str,
    beside: &Beside,
    tree: &decker_tex::Document,
    symbols: notations::Symbols,
) -> (Imported, BTreeSet<String>) {
    let mut importer = Importer {
        source,
        file,
        document: Document::new(),
        blocks: Vec::new(),
        theorems: blocks::usual_theorems(),
        title_notes: BTreeMap::new(),
        appendix: false,
        pictures: Vec::new(),
        picture_folders: floats::picture_folders(&tree.preamble),
        drawings: Vec::new(),
        listed: Vec::new(),
        entries: Vec::new(),
        aliases: BTreeMap::new(),
        references: BTreeMap::new(),
        citations: BTreeMap::new(),
        symbols,
        acronyms: BTreeSet::new(),
        reviewers: marked::reviewers(tree),
        beside,
        chapters: Chapters::of(beside.included),
        unknown_environments: BTreeSet::new(),
        unknown: BTreeSet::new(),
        block_language: None,
        diagnostics: Vec::new(),
    };
    for problem in &tree.problems {
        importer.report(problem.kind.code(), problem.span, problem.message.clone());
    }
    // Before the texts, which use the acronyms.
    let notations = importer.notation_file(tree);
    importer.front(tree);
    importer.body(&tree.body);
    importer.keyword_line();
    match beside.bbl {
        Some(bbl) if biblatex::is_biblatex(bbl) => importer.entries = biblatex::bib_entries(bbl),
        Some(bbl) => importer.listed_entries(&reader().read(bbl).nodes),
        None => {}
    }
    let mut made = importer.bibliography_files();
    importer.resolve_aliases();
    importer.unknown_references();
    importer.usable_labels();
    importer.unknown_citations(&made);
    made.extend(notations);
    made.append(&mut importer.drawings);
    for (attrs, kind) in std::mem::take(&mut importer.blocks) {
        let end = importer.document.blocks().len();
        importer.document.insert(end, attrs, kind);
    }
    crate::chapters::name(&mut importer.document);
    let mut files = importer.document.meta.bibliography.clone();
    files.extend(importer.pictures);
    let mut seen = BTreeSet::new();
    // `retain` keeps the names the function says yes to; `insert` says whether the
    // name is new to the set.
    files.retain(|name| seen.insert(name.clone()));
    // The files the import makes are not copied from beside the source.
    files.retain(|name| !made.iter().any(|(made, _): &(String, String)| made == name));
    let unknown = importer.unknown.iter().map(|name| name.trim_start_matches("math ").to_string()).collect();
    (Imported { document: importer.document, files, made, diagnostics: importer.diagnostics }, unknown)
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
    let main = decode(crate::files::source(from).map_err(io)?);
    let folder = from.parent().unwrap_or(Path::new("."));
    let file = |name: &str| crate::files::readable(folder, name).and_then(|path| std::fs::read(path).ok());
    // LaTeX adds `.tex` to a name that has no extension.
    let input = |name: &str| file(name).or_else(|| file(&format!("{name}.tex"))).map(decode);
    let inlined = inline_inputs(&main, &input, INPUT_DEPTH);
    let name = from.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    // BibTeX writes the entries it found in a `.bbl` file named after the source; arXiv
    // papers ship it, and seldom the `.bib` file. It is used when a `.bib` is missing.
    let bbl = from.with_extension("bbl");
    let bbl = bbl.file_name().and_then(|name| file(&name.to_string_lossy())).map(decode);
    let has_bib = |text: &str| !text.contains("\\bibliography{") || bib_files_exist(folder, text);
    let bbl = bbl.filter(|_| !has_bib(&inlined.text));
    let without_ending = |name: &str| name.strip_suffix(".tex").unwrap_or(name).to_string();
    let included: Vec<Put> = inlined.included.iter().map(|one| (without_ending(&one.name), one.text.clone())).collect();
    let beside = Beside {
        included: &included,
        picture: &|picture| picture_file(folder, picture),
        file: &|name| file(name).map(decode),
        bbl: bbl.as_deref(),
    };
    let mut imported = read_with(&inlined.text, &name, &beside);
    for (made, text) in &imported.made {
        crate::files::write(to, made, text.as_bytes())?;
    }
    keep_class(&imported.document, &inlined.text, folder, to)?;
    if inlined.text.contains("\\includeonly") {
        let place = Place::File { name: name.clone(), line: None };
        let message = "The source prints some of its chapters only (\\includeonly): all of them were imported.";
        imported.diagnostics.push(Diagnostic::note("latex.includeonly", place, message));
    }
    for problem in &inlined.problems {
        let place = Place::File { name: name.clone(), line: Some(problem.line(&inlined.text)) };
        imported.diagnostics.push(Diagnostic::warning(problem.kind.code(), place, problem.message.clone()));
    }
    crate::files::bring(folder, to, &mut imported, "latex.missing-file", "LaTeX source")?;
    Ok(imported)
}

/// Copies the journal's class and its BibTeX styles, when the source ships them, to the folder
/// `latex/` of the document: the LaTeX export puts them back beside `main.tex`.
fn keep_class(document: &Document, source: &str, folder: &Path, to: &Path) -> Result<(), ConvertError> {
    let class = &document.layout.output.latex_class.name;
    let styles = source.split("\\bibliographystyle{").skip(1).filter_map(|rest| rest.split('}').next());
    let mut names: Vec<String> = styles.map(|style| format!("{}.bst", style.trim())).collect();
    names.push(format!("{class}.cls"));
    // A name with a folder in it could lead outside: only a plain name is taken.
    for name in names.iter().filter(|name| !class.is_empty() && !name.contains(['/', '\\'])) {
        if let Some(content) = crate::files::readable(folder, name).and_then(|path| std::fs::read(path).ok()) {
            crate::files::write(to, &format!("{}/{name}", crate::latex::CLASS_FOLDER), &content)?;
        }
    }
    Ok(())
}

impl Importer<'_> {
    /// Notes something that was not understood, at a place of the source.
    fn report(&mut self, code: &'static str, span: Span, message: String) {
        let place = Place::File { name: self.file.to_string(), line: Some(span.line(self.source)) };
        self.diagnostics.push(Diagnostic::warning(code, place, message));
    }

    /// Notes a command that is not known, once for each name.
    fn unknown_command(&mut self, name: &str, span: Span) {
        if self.unknown.insert(name.to_string()) {
            self.report(
                "latex.unknown-command",
                span,
                format!(
                    "The command \\{name} is not supported: it was left \
             out."
                ),
            );
        }
    }
}

/// A name written in the source (a file, a label, the key of an entry, an address),
/// without the spaces around it. The characters LaTeX reads as commands elsewhere
/// (`_`, `^`, `&`) are part of such a name: `fig_one.pdf`.
fn trimmed(nodes: &[Node]) -> String {
    let mut out = String::new();
    name_into(nodes, &mut out);
    out.trim().to_string()
}

/// Adds the characters of a name to `out` (see [`trimmed`]).
fn name_into(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match &node.kind {
            NodeKind::Subscript(inside) => {
                out.push('_');
                name_into(inside, out);
            }
            NodeKind::Superscript(inside) => {
                out.push('^');
                name_into(inside, out);
            }
            NodeKind::AlignmentTab => out.push('&'),
            NodeKind::Group(inside) => name_into(inside, out),
            // `\_` and `\%` are the characters themselves.
            NodeKind::Command(command) => match characters::symbol(&command.name) {
                Some(character) => out.push_str(character),
                None => out.push_str(&node.text()),
            },
            _ => out.push_str(&node.text()),
        }
    }
}

/// The commands the importer knows the arguments of, besides those `decker-tex`
/// knows: without this, their arguments would be read as words of the text.
const SIGNATURES: [(&str, &str); 55] = [
    ("abstract", "mgggg"),
    ("shorttitle", "m"),
    ("shortauthor", "m"),
    ("shortauthors", "m"),
    ("texorpdfstring", "mm"),
    ("rotatebox", "omm"),
    ("raisebox", "moom"),
    ("parbox", "ooomm"),
    ("makebox", "oom"),
    ("makecell", "om"),
    ("resizebox", "smmm"),
    ("scalebox", "mom"),
    ("subref", "sm"),
    ("onlinecite", "m"),
    ("newcite", "m"),
    ("hyperlink", "mm"),
    ("hyperref", "om"),
    ("correspondingauthor", "m"),
    ("authorrunning", "m"),
    ("titlerunning", "m"),
    ("country", "m"),
    ("city", "m"),
    ("institution", "m"),
    ("fontsize", "mm"),
    ("fontfamily", "m"),
    ("pagerange", "mm"),
    ("vskip", ""),
    ("rule", "omm"),
    ("lstset", "m"),
    ("citetalias", "m"),
    ("citepalias", "oom"),
    ("captionsetup", "om"),
    ("addcontentsline", "mmm"),
    ("refstepcounter", "m"),
    ("newcolumntype", "mom"),
    ("addlinespace", "o"),
    ("doi", "m"),
    ("code", "m"),
    ("adjustbox", "mm"),
    ("diagbox", "omm"),
    ("graphicspath", "m"),
    ("linespread", "m"),
    ("setstretch", "m"),
    ("geometry", "m"),
    ("addtolength", "mm"),
    ("newgeometry", "m"),
    ("AtBeginDocument", "m"),
    // The languages of `babel` and `polyglossia`.
    ("foreignlanguage", "omm"),
    ("selectlanguage", "m"),
    ("textlang", "omm"),
    ("setmainlanguage", "om"),
    ("setdefaultlanguage", "om"),
    ("setotherlanguage", "om"),
    ("setotherlanguages", "om"),
    ("babeltags", "m"),
];

/// Macros of LaTeX's kernel that the definitions of papers and of the lists of entries
/// BibTeX makes rely on (`\providecommand\bibinfo[0]{\@secondoftwo}`): their name,
/// their number of arguments, and what they give.
const KERNEL: [(&str, usize, &str); 6] = [
    ("@firstofone", 1, "#1"),
    ("@firstoftwo", 2, "#1"),
    ("@secondoftwo", 2, "#2"),
    ("@gobble", 1, ""),
    ("@gobbletwo", 2, ""),
    ("@empty", 0, ""),
];

/// The reader of `decker-tex`, with the signatures of [`SIGNATURES`] and the macros of
/// [`KERNEL`].
fn reader() -> Reader {
    let mut reader = Reader::new();
    for (name, letters) in SIGNATURES.into_iter().chain(marked::SIGNATURES) {
        // The letters are written above and are valid: an error here cannot happen,
        // and would only leave the command without arguments.
        let _ = reader.signatures.add_command(name, letters);
    }
    // The commands of the journals' title blocks (`\ead`), as their records give them.
    for (name, letters) in front::journal_signatures() {
        let _ = reader.signatures.add_command(name, letters);
    }
    // A preamble that changes the looks of the headings does not make them something else.
    for name in ["part", "chapter", "section", "subsection", "subsubsection", "paragraph", "subparagraph"] {
        reader.macros.keep(name);
    }
    for name in ["otherlanguage", "otherlanguage*"] {
        let _ = reader.signatures.add_environment(name, "m");
    }
    // `\textfrench[options]{words}` of `polyglossia`: one command for each language.
    for name in crate::languages::polyglossia_names() {
        let _ = reader.signatures.add_command(&format!("text{name}"), "om");
    }
    for (name, parameters, body) in KERNEL {
        reader.macros.define(name, parameters, body);
    }
    reader
}

/// The reader for one source: [`reader`], which knows too that the environments the source
/// declares with `\newtheorem` take a name in brackets (`\begin{thm}[Stokes]`).
fn reader_for(source: &str) -> Reader {
    let mut reader = reader();
    for (at, declared) in source.match_indices("\\newtheorem") {
        let rest = source[at + declared.len()..].trim_start_matches('*').trim_start();
        let name = rest.strip_prefix('{').and_then(|rest| rest.split_once('}')).map(|(name, _)| name.trim());
        if let Some(name) = name.filter(|name| !name.is_empty() && name.chars().all(char::is_alphanumeric)) {
            let _ = reader.signatures.add_environment(name, "o");
        }
    }
    reader
}

/// The text of a file that may not be UTF-8: old sources are in Latin-1, where each
/// byte is the character of the same number.
fn decode(bytes: Vec<u8>) -> String {
    // `from_utf8` gives the bytes back in its error when they are not UTF-8.
    String::from_utf8(bytes).unwrap_or_else(|error| error.into_bytes().into_iter().map(char::from).collect())
}

/// Whether the `.bib` files a source names with `\bibliography{a,b}` are all in its
/// folder.
fn bib_files_exist(folder: &Path, source: &str) -> bool {
    let Some((_, after)) = source.split_once("\\bibliography{") else { return true };
    let names = after.split('}').next().unwrap_or_default();
    names.split(',').map(str::trim).filter(|name| !name.is_empty()).all(|name| {
        let file = if name.ends_with(".bib") { name.to_string() } else { format!("{name}.bib") };
        crate::files::readable(folder, &file).is_some()
    })
}

/// The file a picture is in: LaTeX lets the source name it without its extension, and
/// with `./` before it. Many papers are written on systems where `fig1.pdf` and
/// `Fig1.pdf` are the same file: when no file has the very name, one whose name differs
/// only by its capitals is taken. The name given back is always the one on the disk, also
/// where the disk does not tell capitals apart (Windows, macOS): the document then names the
/// file as it is, and still finds it on a disk that does.
fn picture_file(folder: &Path, name: &str) -> Option<String> {
    let name = name.trim_start_matches("./");
    let candidates: Vec<String> = std::iter::once(name.to_string())
        .chain(["pdf", "png", "jpg", "jpeg", "eps", "svg"].map(|extension| format!("{name}.{extension}")))
        .collect();
    // `find_map` gives the first candidate found: one with the very name first, then one
    // whose capitals differ.
    let exact = candidates.iter().find_map(|candidate| on_disk(folder, candidate, false));
    exact.or_else(|| candidates.iter().find_map(|candidate| on_disk(folder, candidate, true)))
}

/// The file of `folder` whose path is `name`, as the disk names it: the very name, or, with
/// `any_capitals`, a name that differs only by its capitals. Only the last part of the path
/// is compared this way; the folders before it are taken as written.
fn on_disk(folder: &Path, name: &str, any_capitals: bool) -> Option<String> {
    let (inner, file) = match name.rsplit_once('/') {
        Some((inner, file)) => (folder.join(inner), file),
        None => (folder.to_path_buf(), name),
    };
    let entries = std::fs::read_dir(&inner).ok()?;
    let same = |entry: &String| if any_capitals { entry.eq_ignore_ascii_case(file) } else { entry == file };
    // `flatten` skips the entries that could not be read.
    let found = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|entry| same(entry) && inner.join(entry).is_file())?;
    Some(match name.rsplit_once('/') {
        Some((before, _)) => format!("{before}/{found}"),
        None => found,
    })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_languages;
#[cfg(test)]
mod tests_notations;
