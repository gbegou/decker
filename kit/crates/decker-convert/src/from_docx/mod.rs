//! A Word file (`.docx`) read as a decker document: a co-author's file, or one decker
//! exported that came back with tracked changes and comments.
//!
//! A Word file is a zip archive of XML parts (see [`crate::docx`] for its shape). The
//! text is `word/document.xml`; this module walks its body, paragraph by paragraph and
//! table by table, and says what each is from its style and its content:
//!
//! - headings by their style or outline level, numbered unless they say "no number";
//!   the title block from the styles `Title`, `Author`, `Affiliation`, `Date` and
//!   `Abstract` (decker's export writes them), or from "Abstract." and "Keywords:" typed
//!   at the start of a paragraph;
//! - lists from `word/numbering.xml`, ordered or not, with their levels and starts;
//!   quotations, code (`Source Code`), theorems (decker's styles, or a head in bold such
//!   as "Lemma 3 (Fourier)."), the paragraph styles of the document's own;
//! - characters: bold, italic, underline, strike, small capitals, scripts, color,
//!   highlight, code, character styles of the document's own, links;
//! - notes, from `word/footnotes.xml` and `word/endnotes.xml`;
//! - formulas, from Word's math ([`crate::math::from_omml`]): in the text, displayed,
//!   numbered by "(1)" after them or in a table as decker's export writes them;
//! - pictures as figures, their files taken out of `word/media/`; tables with their
//!   header rows, alignment, widths and merged cells; panels of a figure set in a table;
//!   captions put with the figure, table or listing they belong to;
//! - cross-references (`REF` and `PAGEREF` fields, links to `_Ref` bookmarks) as
//!   references, the bookmarks giving labels to the blocks they are in;
//! - citations of Zotero, Mendeley, EndNote and Word's own manager, with their entries
//!   written as a BibTeX file; those of decker's export by their keys;
//! - tracked changes (`w:ins`, `w:del`) with their authors and dates, on words or whole
//!   paragraphs; comments with their replies and whether they are resolved;
//! - page breaks, tables of contents, lists of figures and tables, the index.
//!
//! Reading never fails on what Word wrote: what is not understood is kept as text when
//! it is text, and said, as a [`Diagnostic`] whose code starts with `docx.`.
//!
//! # What comes back different from decker's own export
//!
//! A document exported with [`crate::docx::write`] and read back is the same document,
//! with these differences, which the format does not carry:
//!
//! - the layout: page, fonts, numbering patterns, notes as endnotes, title page (whose
//!   page break comes back as a page break);
//! - languages: the document's (with its region, but for the usual one of the language: `fr-FR`
//!   comes back `fr`), "no proofing" and the languages of passages come back, but a block's
//!   language comes back as the language of each of its runs (Word has none for a paragraph),
//!   and a stretch in another language needs four words to count: Word tags a stray word
//!   with the language it was typed in (`settle_languages` in `inline.rs`);
//! - labels, citation keys and the bibliography files come back as they were, from the
//!   part the export adds for that (`kept.rs`). When a program other than Word dropped
//!   that part, labels are rebuilt from the names of bookmarks, which keep letters and
//!   digits only (`fig:tank-a` comes back `fig:tank_a`, the key `doe:book` comes back
//!   `doe_book`), and the document names no bibliography file;
//! - a label nothing refers to and that has no bookmark is lost (a paragraph's);
//! - a citation's form is parenthetical or narrative only (year-only comes back
//!   parenthetical); the list of entries is not read (it is made again from the entries):
//!   one at the end of the document is left out, one elsewhere is a
//!   [`Listing::Bibliography`];
//! - comments are numbered again from 1 in their order;
//! - a figure without a width of its own comes back with the width it had on the page
//!   when that is not its natural size; column widths come back as fractions, or none
//!   when all columns are even;
//! - code loses its language; formulas come back in Typst written anew (`a/b` is
//!   `frac(a, b)`, `alpha` is `α`), and a tracked formula is not tracked;
//! - a block that continues another comes back on its own, except a paragraph under a
//!   list item, in a quotation, a theorem or a styled paragraph; two quotations (or two
//!   paragraphs of one style of the document's own) side by side come back as one of two
//!   paragraphs;
//! - a comment on words in two paragraphs takes all that is between them (the end of
//!   the first paragraph too), as Word marks one passage;
//! - the email of an author who is not the one to write to is lost; one institution is
//!   given to all authors; the start of the appendices is known only when the layout
//!   numbers headings; a table of one row has no header row;
//! - lists of symbols and acronyms come back as a heading and a table, raw blocks are
//!   not there (the export leaves them out), and acronyms and index marks come back as
//!   the words printed.
//!
//! # What is not read
//!
//! Shapes that are not in a SmartArt diagram (said, and left out), the layout of a
//! co-author's file (page, margins, columns, numbering patterns; of the fonts, only that of the text is, when
//! decker comes with one as wide: Calibri, Arial or Helvetica), and a list of
//! entries typed as text, which stays text.
//!
//! # The files of this module
//!
//! | file | reads |
//! |------|-------|
//! | `mod.rs` (this file) | the interface, and what the others share |
//! | `package.rs` | the zip archive, its parts and their relationships; XML helpers |
//! | `shapes.rs` | shapes drawn by hand, made drawings |
//! | `styles.rs` | `word/styles.xml`: what a paragraph is from its style |
//! | `lists.rs` | `word/numbering.xml`, and the numbers of list items |
//! | `blocks.rs` | the body: paragraphs as headings, lists, quotations, code, theorems |
//! | `heads.rs` | what a paragraph's start says: typed numbers, theorems' heads |
//! | `front.rs` | the title block: title, authors, affiliations, abstract, keywords |
//! | `inline.rs` | the runs of a paragraph: text, styles, notes, tracked changes |
//! | `pieces.rs` | the runs around citations, cut again after another program joined them |
//! | `fields.rs` | fields and links: references, citations, tables of contents |
//! | `citations.rs` | the citations of decker's export, gathered with their brackets |
//! | `bibliography.rs` | the entries of reference managers, as BibTeX |
//! | `floats.rs` | figures, pictures, captions and displayed formulas |
//! | `graphics.rs` | charts and SmartArt as drawings; text boxes |
//! | `tables.rs` | tables, and the tables that hold a formula or panels |
//! | `comments.rs` | `word/comments.xml` and the threads of replies |
//! | `labels.rs` | bookmarks made labels, and references pointed at them |
//! | `text.rs` | small changes to texts: trimming, cutting a head off |

mod back;
mod bibliography;
mod blocks;
mod citations;
mod comments;
mod fields;
mod floats;
mod front;
mod graphics;
mod heads;
mod inline;
mod kept;
mod labels;
mod lists;
pub(crate) mod package;
mod pieces;
mod shapes;
mod styles;
mod tables;
mod text;

pub use back::{back, Back};

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use decker_doc::{BlockAttrs, BlockKind, Diagnostic, Document, Listing, Operation, Place};
use decker_text::{Revision, Text};

use crate::ConvertError;
use package::{Package, Relationship};

/// The code of what is said of tracked changes without author or date.
const UNSIGNED: &str = "docx.unsigned";
/// The code of what is said of a file that LibreOffice saved.
const LIBREOFFICE: &str = "docx.libreoffice";
/// The name of the file of the text in a document's folder.
const DOCUMENT_FILE: &str = "document.md";

/// The width of the text of a page, in points, when the file does not say: an A4 page
/// with margins of 2.5 cm.
const USUAL_TEXT_WIDTH: f64 = 453.5;

/// A Word file read as a decker document.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The document.
    pub document: Document,
    /// The files the document needs beside it: its pictures, and the bibliography made
    /// from the citations of a reference manager, at the names the document gives them.
    pub files: Vec<File>,
    /// The document as it was when decker wrote the file, in the file format; `None`
    /// for a file decker did not write. A merge starts from it (see [`back()`]).
    pub original: Option<String>,
    /// What was not understood, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
}

/// A file to write in the document's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Its name, relative to the document's folder: `media/image1.png`.
    pub name: String,
    /// Its content.
    pub content: Vec<u8>,
}

/// A block read, before it is given to the document.
#[derive(Debug, Clone)]
struct Pending {
    /// What any block may have.
    attrs: BlockAttrs,
    /// What the block is.
    kind: BlockKind,
    /// The bookmarks in it, which name it: references point at them.
    bookmarks: Vec<String>,
    /// The bookmarks of the panels of a figure, with the rank of their panel.
    panels: Vec<(String, usize)>,
}

/// The block that the next paragraphs may continue ([`BlockAttrs::continues`]).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Container {
    /// None.
    Nothing,
    /// A quotation.
    Quote,
    /// A paragraph in a style of the document's own, by its name.
    Styled(String),
    /// A list item.
    Item,
    /// A theorem, by the id of its paragraph style.
    Theorem(&'static str),
}

/// What the functions of this module share while a file is read.
struct Importer<'p> {
    /// The parts of the file.
    package: &'p Package,
    /// Its styles.
    styles: styles::Styles,
    /// Its numberings.
    numbering: lists::Numbering,
    /// The numbers of the list items read so far.
    counter: lists::Counter,
    /// The document being built: its title block, its comments.
    document: Document,
    /// Its blocks, in order, before they are given to the document.
    blocks: Vec<Pending>,
    /// What the next paragraphs may continue.
    container: Container,
    /// The relationships of the part being read, by their ids.
    relationships: HashMap<String, Relationship>,
    /// The tracked change the runs being read are part of.
    revision: Option<Revision>,
    /// The comments whose passage is being read, by their ids in the document.
    open_comments: Vec<u64>,
    /// The id in the document of each comment, by its id in Word (a reply has the id of
    /// the comment it answers).
    comment_ids: HashMap<String, u64>,
    /// The fields being read, innermost last.
    fields: Vec<fields::Field>,
    /// The address of the link being read, if one is.
    link: Option<String>,
    /// The content of each note, by whether it is an endnote and its id.
    notes: HashMap<(bool, String), Text>,
    /// The caption read before the figure, table or listing it belongs to.
    pending_caption: Option<floats::Caption>,
    /// The rank in [`Importer::blocks`] of the last figure, table or listing, while it
    /// may still take a caption.
    last_float: Option<usize>,
    /// The drawings made of shapes.
    drawn: shapes::Drawn,
    /// Whether the text read is that of a text box, whose light words were on a dark ground.
    in_box: bool,
    /// The files to write beside the document.
    files: Vec<File>,
    /// The name each part of the package was written under, by the part's name.
    written: HashMap<String, String>,
    /// The width of a column of text, in points, for the widths of pictures and tables.
    text_width: f64,
    /// The number of columns of the pages.
    columns: f64,
    /// The width of the text across the columns, in points.
    full_width: f64,
    /// The width of the text of a page turned sideways, in points.
    landscape_width: f64,
    /// A heading has been read: the title block is over.
    headings_seen: bool,
    /// Inside a section titled "Abstract", whose paragraphs are the abstract.
    in_abstract: bool,
    /// The appendices have started.
    appendix: bool,
    /// Where the list of entries of decker's export was, when one was read.
    bibliography_at: Option<usize>,
    /// The first block of the section of pages being read.
    section_start: usize,
    /// The entries cited through reference managers.
    bibliography: bibliography::Bibliography,
    /// What decker's export kept in the file: bibliography files, exact labels.
    kept: kept::Kept,
    /// What was not understood.
    diagnostics: Vec<Diagnostic>,
    /// The kinds of things already reported, each said once.
    said: BTreeSet<&'static str>,
}

/// Reads a Word file, given as its bytes, as a decker document.
///
/// ```
/// use std::collections::BTreeSet;
///
/// let document = decker_doc::format::read("# Waves\n\nDeep *water*.\n", &BTreeSet::new())?;
/// let written = decker_convert::docx::write(&decker_doc::Printed::of(&document), std::path::Path::new("."))?;
/// let imported = decker_convert::from_docx::read(&written.bytes)?;
/// assert_eq!(imported.document, document);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`ConvertError::Zip`] when the bytes are not a zip archive, [`ConvertError::NotWord`]
/// when the archive is not a Word file or its text is not well-formed XML. Anything in
/// the text that is not understood is not an error: it is a diagnostic.
pub fn read(bytes: &[u8]) -> Result<Imported, ConvertError> {
    let package = Package::open(bytes)?;
    let mut importer = Importer::new(&package);
    let text = package.text("word/document.xml").unwrap_or_default();
    let tree = roxmltree::Document::parse(&text)
        .map_err(|error| ConvertError::NotWord(format!("word/document.xml is not well formed: {error}")))?;
    let body = tree.root_element().children().find(|node| package::is(*node, "body"));
    let body = body.ok_or_else(|| ConvertError::NotWord(String::from("word/document.xml has no body")))?;
    importer.page(body);
    importer.body(body);
    Ok(importer.finish())
}

/// Reads the Word file `from` and writes the decker document in the folder `to`:
/// `document.md`, and beside it its pictures and bibliography.
///
/// # Errors
///
/// [`ConvertError::Io`] when `from` cannot be read or a file cannot be written, and the
/// errors of [`read`].
pub fn import(from: &Path, to: &Path) -> Result<Imported, ConvertError> {
    let bytes =
        crate::files::source(from).map_err(|source| ConvertError::Io { path: from.display().to_string(), source })?;
    let imported = read(&bytes)?;
    let text = decker_doc::format::write(&imported.document).map_err(|error| ConvertError::Io {
        path: DOCUMENT_FILE.to_string(),
        source: std::io::Error::other(error.to_string()),
    })?;
    crate::files::write(to, DOCUMENT_FILE, text.as_bytes())?;
    for file in &imported.files {
        crate::files::write(to, &file.name, &file.content)?;
    }
    Ok(imported)
}

impl<'p> Importer<'p> {
    /// The font of the text, when decker comes with one as wide; else nothing, and the layout chooses.
    fn font_of_the_text(&self) -> String {
        let named = match &self.styles.font {
            styles::TextFont::Named(font) => Some(font.clone()),
            styles::TextFont::OfTheTheme => self.package.text("word/theme/theme1.xml").and_then(|theme| {
                let tree = roxmltree::Document::parse(&theme).ok()?;
                let minor = tree.descendants().find(|node| node.tag_name().name() == "minorFont")?;
                let latin = minor.children().find(|node| node.tag_name().name() == "latin")?;
                latin.attribute("typeface").map(str::to_string)
            }),
            styles::TextFont::Unsaid => None,
        };
        named.filter(|font| decker_typeset::bundled_as_wide(font).is_some()).unwrap_or_default()
    }

    /// An importer of a package, with its styles, numberings, comments and notes read.
    fn new(package: &'p Package) -> Importer<'p> {
        let styles = package.text("word/styles.xml").map(|text| styles::Styles::read(&text)).unwrap_or_default();
        let numbering =
            package.text("word/numbering.xml").map(|text| lists::Numbering::read(&text)).unwrap_or_default();
        let and = decker_layout::words(&styles.language).and.clone();
        let mut importer = Importer {
            package,
            styles,
            numbering,
            counter: lists::Counter::default(),
            document: Document::new(),
            blocks: Vec::new(),
            container: Container::Nothing,
            relationships: HashMap::new(),
            revision: None,
            open_comments: Vec::new(),
            comment_ids: HashMap::new(),
            fields: Vec::new(),
            link: None,
            notes: HashMap::new(),
            pending_caption: None,
            last_float: None,
            drawn: shapes::Drawn::default(),
            in_box: false,
            files: Vec::new(),
            written: HashMap::new(),
            text_width: USUAL_TEXT_WIDTH,
            columns: 1.0,
            full_width: USUAL_TEXT_WIDTH,
            landscape_width: USUAL_TEXT_WIDTH,
            headings_seen: false,
            in_abstract: false,
            appendix: false,
            bibliography_at: None,
            section_start: 0,
            bibliography: bibliography::Bibliography::default(),
            kept: kept::Kept::read(package, &and),
            diagnostics: Vec::new(),
            said: BTreeSet::new(),
        };
        importer.document.meta.language = importer.styles.language.clone();
        importer.document.layout.text.font = importer.font_of_the_text();
        importer.comments();
        importer.bibliography.sources(package);
        importer.notes();
        importer.relationships = package.relationships("word/document.xml");
        importer
    }

    /// Reports something about the whole document.
    fn warn(&mut self, code: &'static str, message: String) {
        self.diagnostics.push(Diagnostic::warning(code, Place::Document, message));
    }

    /// Reports something once for the whole file, however often it comes.
    fn once(&mut self, code: &'static str, message: &str) {
        if self.said.insert(code) {
            self.warn(code, message.to_string());
        }
    }

    /// Adds a block at the end, naming it by the bookmarks given, and gives its rank.
    fn push(&mut self, attrs: BlockAttrs, mut kind: BlockKind, bookmarks: Vec<String>) -> usize {
        let float = matches!(kind, BlockKind::Figure(_) | BlockKind::Table(_) | BlockKind::Code(_));
        if !float {
            if let Some(caption) = self.pending_caption.take() {
                self.lost_caption(caption);
            }
        }
        if let Some(revision) = &attrs.revision {
            // The words have the change of their block: it is said once, on the block.
            for part in kind.parts() {
                if let Some(text) = kind.text_mut(&part) {
                    *text = text::without_revision(std::mem::take(text), revision);
                }
            }
        }
        if !attrs.continues {
            self.container = match &kind {
                BlockKind::Quote(_) => Container::Quote,
                BlockKind::Styled(styled) => Container::Styled(styled.style.clone()),
                BlockKind::ListItem(_) => Container::Item,
                BlockKind::Theorem(theorem) => Container::Theorem(blocks::theorem_style(&theorem.kind)),
                _ => Container::Nothing,
            };
            if !matches!(kind, BlockKind::ListItem(_)) {
                self.counter.interrupt();
            }
        }
        if !float {
            self.last_float = None;
        }
        self.blocks.push(Pending { attrs, kind, bookmarks, panels: Vec::new() });
        self.blocks.len() - 1
    }

    /// Ends the reading: what is still pending is placed, labels and references are
    /// tied, and the blocks and comments are given to the document.
    fn finish(mut self) -> Imported {
        if let Some(caption) = self.pending_caption.take() {
            self.lost_caption(caption);
        }
        if let Some(at) = self.bibliography_at.filter(|at| *at < self.blocks.len()) {
            let kind = BlockKind::Listing(Listing::Bibliography);
            self.blocks.insert(at, Pending { attrs: BlockAttrs::default(), kind, bookmarks: vec![], panels: vec![] });
        }
        self.settings();
        self.tie_labels();
        self.saved_by_libreoffice();
        // The bibliography decker's export kept in the file, under its own name.
        self.document.meta.bibliography.append(&mut self.kept.bibliography);
        self.files.append(&mut self.kept.files);
        if let Some(file) = self.bibliography.file() {
            self.document.meta.bibliography.push(file.name.clone());
            self.files.push(file);
        }
        if self.document.meta.title.is_empty() {
            self.title_from_properties();
        }
        for pending in std::mem::take(&mut self.blocks) {
            let end = self.document.blocks().len();
            self.document.insert(end, pending.attrs, pending.kind);
        }
        // The comments after the blocks, as the file format reads them, so that the
        // blocks have the same ids as a document read from its file.
        for comment in std::mem::take(&mut self.document.comments) {
            // Putting a comment cannot fail.
            let _ = self.document.apply(Operation::PutComment { comment });
        }
        self.unsigned_changes();
        let original = self.kept.original.take();
        Imported { document: self.document, files: self.files, original, diagnostics: self.diagnostics }
    }

    /// Reads `word/settings.xml`: whether Word was tracking changes, which decker goes
    /// on doing.
    fn settings(&mut self) {
        let Some(text) = self.package.text("word/settings.xml") else { return };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return };
        let tracking = tree.root_element().children().find(|node| package::is(*node, "trackRevisions"));
        self.document.meta.track_changes =
            tracking.is_some_and(|node| !matches!(package::attr(node, "val"), Some("0" | "false" | "off")));
    }

    /// Says which tracked changes came without their author or their date: the list of changes shows
    /// them without, and the person would take that for a fault of the import. Word leaves both out
    /// of a file "without personal information".
    fn unsigned_changes(&mut self) {
        let changes = decker_doc::review(&self.document).changes;
        let without = |empty: fn(&Revision) -> bool| changes.iter().filter(|change| empty(&change.revision)).count();
        let (authors, dates) = (without(|one| one.author.trim().is_empty()), without(|one| one.date.is_empty()));
        let message = match (changes.len(), authors, dates) {
            (_, 0, 0) => return,
            (1, 1, 1) => String::from("The tracked change in the Word file has no author and no date."),
            (1, 1, _) => String::from("The tracked change in the Word file has no author."),
            (1, ..) => String::from("The tracked change in the Word file has no date."),
            (all, 0, _) => format!("Tracked changes without a date in the Word file: {dates} of {all}."),
            (all, _, 0) => format!("Tracked changes without an author in the Word file: {authors} of {all}."),
            (all, ..) => format!(
                "Tracked changes without an author in the Word file: {authors} of {all}. Without a date: {dates}."
            ),
        };
        self.warn(UNSIGNED, message);
    }

    /// Says what LibreOffice does to the formulas of a file that decker wrote: nobody would look for it.
    fn saved_by_libreoffice(&mut self) {
        let has_formulas = self.package.text("word/document.xml").is_some_and(|text| text.contains("<m:oMath"));
        if self.kept.original.is_some() && has_formulas && self.package.is_from_libreoffice() {
            let message = "LibreOffice saved this file. It may have changed the formulas: bold and script letters, \
                           binomials and lines aligned at a sign. Compare them with your document.";
            self.warn(LIBREOFFICE, message.to_string());
        }
    }

    /// The title from the properties of the file, for a document whose text has none.
    fn title_from_properties(&mut self) {
        let Some(text) = self.package.text("docProps/core.xml") else { return };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return };
        let title = tree.descendants().find(|node| node.tag_name().name() == "title").and_then(|node| node.text());
        if let Some(title) = title.map(str::trim).filter(|title| !title.is_empty()) {
            self.document.meta.title = Text::plain(title);
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_back;
#[cfg(test)]
mod tests_graphics;
#[cfg(test)]
mod tests_languages;
#[cfg(test)]
mod tests_round_trip;
#[cfg(test)]
mod tests_shapes;
#[cfg(test)]
mod tests_word;
