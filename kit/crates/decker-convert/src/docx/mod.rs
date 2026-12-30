//! A document as a Word file (`.docx`): for co-authors who work in Word, a document to
//! go on writing there, not a picture of the pages.
//!
//! # What a `.docx` is
//!
//! A `.docx` file is a zip archive of XML files, called *parts*, tied together by
//! *relationships*:
//!
//! ```text
//! [Content_Types].xml           the type of each part
//! _rels/.rels                   where the document is (and its properties)
//! customXml/item1.xml         what Word cannot say, kept for the way back (`kept.rs`), with
//! customXml/itemProps1.xml    its properties
//! docProps/core.xml             title and authors, as the file manager shows them
//! word/document.xml             the text
//! word/_rels/document.xml.rels  what the text refers to by an id: styles, pictures…
//! word/styles.xml               the named styles: Normal, Title, Heading 1, Caption…
//! word/numbering.xml            how headings and lists are numbered
//! word/settings.xml             options of the whole file (tracked changes, notes)
//! word/footnotes.xml            the notes, and word/endnotes.xml
//! word/comments.xml             the comments, when there are some
//! word/header1.xml …            the running head and foot (header2.xml: on the left)
//! word/media/image1.png …       the pictures
//! ```
//!
//! The text, in `word/document.xml`, is a `<w:body>` of paragraphs (`<w:p>`) and tables
//! (`<w:tbl>`). A paragraph is a list of *runs* (`<w:r>`), each a stretch of text with
//! one set of properties:
//!
//! ```xml
//! <w:p>
//!   <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
//!   <w:r><w:t>Deep </w:t></w:r>
//!   <w:r><w:rPr><w:i/></w:rPr><w:t>water</w:t></w:r>
//! </w:p>
//! ```
//!
//! Around runs come the other things Word knows: `<w:ins>` and `<w:del>` (tracked
//! changes, with author and date), `<w:commentRangeStart>` and `End` (the passage of a
//! comment), `<w:bookmarkStart>` (a place a reference goes to), `<w:hyperlink>`, and
//! *fields*: an instruction to Word (`SEQ Figure`, `REF _Ref1`, `TOC`) with the result it
//! shows until Word computes it again. Formulas are Office Math (`<m:oMath>`), written by
//! [`crate::math::omml`].
//!
//! # What is written
//!
//! - The text keeps its structure: named styles for the title block, the headings, the
//!   lists, the captions, code and quotations; real footnotes; tracked changes that a
//!   co-author can accept or reject; real comments with their replies.
//! - Figures, tables, equations, listings and theorems are numbered with `SEQ` fields, and
//!   a cross-reference is a `REF` field to a bookmark, so that Word renumbers them. The
//!   text they show is worked out by [`decker_doc::numbers`], the way the pages number them.
//! - Citations and the list of entries are written as text, by number or by author and
//!   year (`bibliography`): Word has no citation styles to hand them to.
//! - The page, its margins and columns, the fonts and sizes come from the resolved
//!   layout, as for the other outputs.
//!
//! What Word cannot be given is not dropped silently: each such place is a
//! [`Diagnostic`] in what [`write()`] gives.
//!
//! # The files of this module
//!
//! | file | holds |
//! |------|-------|
//! | `markup.rs` | small pieces of XML and Word's units |
//! | `inline.rs` | a text as runs: styles, tracked changes, notes, fields |
//! | `references.rs` | cross-references, acronyms, index marks |
//! | `bibliography.rs` | citations and the list of entries |
//! | `formula.rs` | formulas as Office Math |
//! | `blocks.rs` | the body: paragraphs, headings, lists, theorems |
//! | `title.rs` | the title block: title, authors, abstract, keywords |
//! | `floats.rs` | equations, figures, code, captions |
//! | `tables.rs` | tables |
//! | `pictures.rs` | pictures: their size, their drawing |
//! | `listings.rs` | the lists a document prints: contents, index, notations |
//! | `sections.rs` | page setup (`w:sectPr`), running heads and feet |
//! | `styles.rs` | `word/styles.xml` |
//! | `numbering.rs` | `word/numbering.xml`: heading numbers and lists |
//! | `comments.rs` | the passages of comments and `word/comments.xml` |
//! | `package.rs` | the other parts, and the zip |

mod answers;
mod bibliography;
mod blocks;
mod column_widths;
mod comments;
mod floats;
pub(crate) mod formula;
mod inline;
pub(crate) mod kept;
pub(crate) mod listings;
pub(crate) mod markup;
mod numbering;
pub(crate) mod package;
pub(crate) mod pictures;
mod references;
mod sections;
mod styles;
mod tables;
mod title;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use decker_doc::{BlockId, Diagnostic, Document, Numbers, Place};
use decker_layout::{resolve, ResolvedLayout};
use decker_science::notations::NotationSet;
use decker_text::Revision;

use crate::anonymous::Cleaner;
use crate::ConvertError;
pub(crate) use blocks::NOTES_BOOKMARK;

/// A document written as a Word file.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The `.docx` file: a zip archive, ready to be saved.
    pub bytes: Vec<u8>,
    /// What could not be written as the document has it, and what was done instead.
    pub diagnostics: Vec<Diagnostic>,
}

/// What the functions of this module share while a document is written.
struct Writer<'a> {
    /// The document.
    document: &'a Document,
    /// Its folder, where its pictures and bibliography are read from.
    folder: &'a Path,
    /// Its layout, worked out.
    layout: ResolvedLayout,
    /// Its notations, if it has some.
    notations: Option<&'a NotationSet>,
    /// What the names of its notations stand for in a formula, by language.
    symbols: formula::Symbols<'a>,
    /// The language of the passage the formula or acronym being written stands in
    /// (`Text::languages`); `None` outside one.
    atom_language: Option<String>,
    /// The numbers of its blocks and what its labels stand for.
    numbers: Numbers,
    /// What the headings of each level count from, when only a chapter is written.
    starts: Option<[usize; 6]>,
    /// The counters of Word used so far (`Figure`): in a chapter alone, each starts from the number it has there.
    sequences: BTreeSet<String>,
    /// The name of the bookmark of each label.
    bookmarks: HashMap<String, String>,
    /// The bibliography and how citations are printed.
    bibliography: crate::cited::Bibliography,
    /// The name of the bookmark of each entry cited, in the list.
    cite_bookmarks: HashMap<String, String>,
    /// The list of entries is written: a document that does not say where gets it at its end.
    listed: bool,
    /// The styles of the document's own, by name.
    own: styles::OwnStyles,
    /// The notes written so far: the mark of one that is not counted by Word, and the content of its paragraph.
    notes: Vec<(Option<String>, String)>,
    /// How many of them are counted apart, S1, S2…, by the letter before their numbers.
    notes_apart: BTreeMap<String, usize>,
    /// The letter of the part counted apart that the block being written is in; `None` outside one.
    letter: Option<String>,
    /// The section being ended prints the notes kept for the end; the others hold them back.
    notes_due: bool,
    /// The title over these notes is written.
    notes_titled: bool,
    /// The pictures put in the package so far.
    media: Vec<pictures::Media>,
    /// What paints the pictures Word does not take, made for the first of them.
    engine: Option<decker_typeset::Engine>,
    /// The pictures still to paint, once the text says how large each is printed.
    unpainted: Vec<crate::painted::Unpainted>,
    /// What takes the metadata out of the pictures of an anonymous file.
    cleaner: &'a mut Cleaner,
    /// For each numbered list, the number each of its levels starts at: one instance of
    /// Word's numbering each (see `numbering.rs`).
    lists: Vec<[u32; numbering::LEVELS]>,
    /// The last id given to a tracked change or a bookmark: Word wants them unique.
    ids: usize,
    /// The last id given to a picture.
    drawings: usize,
    /// The passages of the comments being written.
    marks: comments::Marks,
    /// The tracked change the runs being written are part of.
    revision: Option<Revision>,
    /// The tracked change the whole block being written is part of.
    block_revision: Option<Revision>,
    /// The language of the block being written, when it has one: Word has no language
    /// for a paragraph, so each run of the block is given it.
    block_language: Option<String>,
    /// The paragraphs of the block being written stay on the page of what follows.
    keep_next: bool,
    /// The text being written is the content of a note: no comment is marked there.
    in_note: bool,
    /// The acronyms already written in full.
    expanded: BTreeSet<String>,
    /// The document prints its contents, or lists its figures, tables or code.
    has_lists: bool,
    /// Word is to update the fields when it opens the file (a table of contents, pages).
    update_fields: bool,
    /// The block being written, for diagnostics.
    block: BlockId,
    /// What could not be written as it is.
    diagnostics: Vec<Diagnostic>,
}

/// Writes a document as a Word file. `folder` is the document's folder, where its
/// pictures and bibliography are read.
///
/// ```
/// use std::collections::BTreeSet;
///
/// let document = decker_doc::format::read("# Waves\n\nDeep *water*.\n", &BTreeSet::new())?;
/// let written = decker_convert::docx::write(&document, None, std::path::Path::new("."))?;
/// assert!(written.bytes.starts_with(b"PK"), "a zip archive");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`ConvertError::Zip`] if the archive cannot be made, which no document is known to
/// cause. A picture or a bibliography that is not there is not an error: it is a
/// diagnostic, and the rest is written.
pub fn write(document: &Document, notations: Option<&NotationSet>, folder: &Path) -> Result<Written, ConvertError> {
    write_part(document, None, notations, folder)
}

/// Writes a document as [`write()`] does or, with the file of a chapter, that chapter alone: its numbers are those
/// it has in the whole, and a reference to another chapter is plain words.
fn write_part(
    document: &Document,
    chapter: Option<&str>,
    notations: Option<&NotationSet>,
    folder: &Path,
) -> Result<Written, ConvertError> {
    let mut cleaner = Cleaner::of(document);
    let in_paper = notations.map(|set| document.notations_as_printed(set));
    let notations = in_paper.as_deref();
    let shown = crate::anonymous::document(document);
    let only = chapter.map(|file| crate::chapter_only::cut(shown.as_ref(), file)).transpose()?;
    let document = only.as_ref().map_or(shown.as_ref(), |only| &only.document);
    // Word takes no drawing of decker, nor a vector picture: each drawing is a PNG.
    let pictured = crate::drawings::as_pictures(document, folder, crate::drawings::Kind::Word, "word.drawing");
    let mut writer = Writer::new(&pictured.document, only.as_ref(), notations, folder, &mut cleaner);
    for (source, bytes) in pictured.pictures {
        let name = format!("image{}.png", writer.media.len() + 1);
        writer.media.push(pictures::Media { source, name, bytes, svg: None });
    }
    writer.diagnostics.extend(pictured.diagnostics);
    let body = writer.body();
    let parts = writer.parts(body);
    let mut diagnostics = writer.diagnostics;
    diagnostics.extend(cleaner.finish());
    Ok(Written { bytes: package::zip(&parts)?, diagnostics })
}

/// Writes `document`, whose folder is `from`, as the Word file `to`, making the folders
/// it is in. With the file of a chapter (`chapters/tank.md`), only that chapter is written, with the numbers it has
/// in the document. Gives the diagnostics of [`write()`].
///
/// # Errors
///
/// [`ConvertError::NoChapter`] when no chapter is in that file,
/// [`ConvertError::Io`] when the file cannot be written, [`ConvertError::Zip`] as for
/// [`write()`].
pub fn export(
    document: &Document,
    chapter: Option<&str>,
    notations: Option<&NotationSet>,
    from: &Path,
    to: &Path,
) -> Result<Vec<Diagnostic>, ConvertError> {
    let written = write_part(document, chapter, notations, from)?;
    let io = |source| ConvertError::Io { path: to.display().to_string(), source };
    if let Some(parent) = to.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    std::fs::write(to, &written.bytes).map_err(io)?;
    log::info!("Word file written, {} bytes: {}", written.bytes.len(), to.display());
    let mut problems = written.diagnostics;
    problems.extend(crate::files::definitions_problem(from, "docx.definitions"));
    Ok(problems)
}

/// The bookmark of each label. They are named in the order of the labels, so that a document gives the same file every
/// time.
fn label_bookmarks(numbers: &decker_doc::Numbers) -> HashMap<String, String> {
    let labels: BTreeSet<&String> = numbers.labels.keys().collect();
    let named = labels.iter().enumerate();
    named.map(|(rank, label)| (label.to_string(), markup::bookmark_name("_Ref", label, rank + 1))).collect()
}

impl<'a> Writer<'a> {
    /// A writer for a document, with its numbers worked out and its bibliography read.
    fn new(
        document: &'a Document,
        only: Option<&crate::chapter_only::ChapterOnly>,
        notations: Option<&'a NotationSet>,
        folder: &'a Path,
        cleaner: &'a mut Cleaner,
    ) -> Writer<'a> {
        let layout = resolve(&document.layout, &document.meta.language);
        let numbers = only.map_or_else(|| decker_doc::numbers(document, &layout), |only| only.numbers.clone());
        let sources = crate::cited::Sources {
            files: &document.meta.bibliography,
            folder,
            style: &layout.citation_style,
            and: &layout.words.and,
            language: &document.meta.language,
            code: "docx.bibliography",
        };
        let (bibliography, mut diagnostics) =
            crate::cited::Bibliography::read(&sources, &decker_doc::citations_of(document));
        let bookmarks = label_bookmarks(&numbers);
        let marks = comments::Marks::new(document, &mut diagnostics);
        diagnostics.extend(only.iter().flat_map(|only| only.diagnostics.clone()));
        Writer {
            document,
            folder,
            own: styles::OwnStyles::of(document),
            layout,
            notations,
            symbols: formula::Symbols::new(notations, &document.meta.language),
            atom_language: None,
            cite_bookmarks: bibliography::bookmarks(bibliography.keys()),
            numbers,
            starts: only.map(|only| only.starts),
            sequences: BTreeSet::new(),
            bookmarks,
            bibliography,
            listed: false,
            notes: Vec::new(),
            notes_apart: BTreeMap::new(),
            letter: None,
            notes_due: false,
            notes_titled: false,
            media: Vec::new(),
            engine: None,
            unpainted: Vec::new(),
            cleaner,
            lists: Vec::new(),
            ids: marks.count(),
            drawings: 0,
            marks,
            revision: None,
            block_revision: None,
            block_language: None,
            keep_next: false,
            in_note: false,
            expanded: BTreeSet::new(),
            has_lists: document.blocks().iter().any(|block| {
                use decker_doc::Listing::{Codes, Contents, Figures, Tables};
                matches!(block.kind, decker_doc::BlockKind::Listing(Contents | Figures | Tables | Codes))
            }),
            update_fields: false,
            block: BlockId(0),
            diagnostics,
        }
    }

    /// A new id for a tracked change or a bookmark.
    fn next_id(&mut self) -> usize {
        self.ids += 1;
        self.ids
    }

    /// Reports something about the block being written.
    fn warn(&mut self, code: &'static str, message: String) {
        let place = if self.block == BlockId(0) { Place::Document } else { Place::Block(self.block) };
        self.diagnostics.push(Diagnostic::warning(code, place, message));
    }
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_blocks;
#[cfg(test)]
mod tests_lists;
#[cfg(test)]
mod tests_review;
