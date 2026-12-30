//! The file of a document, `document.md`: written and read.
//!
//! The file is Markdown in pandoc's dialect, so that other tools can read it and so that
//! two versions of it compare line by line. A header in TOML holds the title block and
//! the comments (see `header.rs`); the blocks follow, an empty line between them. The text
//! inside blocks is the inline Markdown of [`decker_text::markdown`].
//!
//! | Block | Written |
//! |---|---|
//! | heading | `## Title {#sec:name}`; `{.unnumbered}`, `{.appendix}`, `{section-lang="fr"}` for all that is under it |
//! | paragraph | its sentences, one per line |
//! | list item | `- text` or `1. text`, four spaces deeper per level |
//! | formula | `$$ a = b $$ {#eq:name}`, or on several lines between two `$$` |
//! | figure | `![Caption](file.png){#fig:name width=60%}` |
//! | drawing | a figure whose file is a drawing's folder: `![Caption](figures/pump.drawing)` |
//! | table | a pipe table, then `: Caption {#tab:name}` |
//! | code | between two lines of backticks, then `: Caption {#lst:name}` |
//! | raw markup | code whose language is `{=typst}`, then `{=latex}` |
//! | theorem, proof… | `::: {#thm:name .theorem name="Stokes"}` … `:::` |
//! | quotation | each line after `>` |
//! | styled paragraph | `::: {custom-style="Key point"}` … `:::` |
//! | page break | `\newpage` |
//! | language of a block | `::: {lang="fr"}` … `:::`, or `lang="fr"` among the braces of a heading, figure… |
//! | language of some words | `[la vie]{lang="fr"}`; the document's: `language = "en-GB"` in the header |
//! | contents, index… | `::: {.contents}` and `:::`; the bibliography `::: {#refs}` |
//! | chapter in a file of its own | `::: {.chapter file="chapters/tank.md"}` … `:::` (see `files.rs`) |
//!
//! A block that continues another ([`crate::BlockAttrs::continues`]) is written inside
//! it: within the `:::` of a theorem, after the `>` of a quotation, indented under a list
//! item.
//!
//! A **drawing** made with decker's canvas is not in `document.md`: it is a folder of
//! the document's folder whose name ends in `.drawing`, holding a presentation of one
//! slide in the presentation's own file (`figures/pump.drawing/presentation.toml`, see
//! `decker_slides::format`). The slide has the size of the drawing, not of a screen.
//! The pictures placed in a drawing are kept in its folder. A figure names the
//! drawing's folder as it names an image ([`crate::Picture::is_drawing`]).
//!
//! Each kind of block has its file in this folder, with its writing and its reading side
//! by side: to change how a kind is saved, that file is the only place.
//!
//! # What comes back different
//!
//! Reading what was written gives the same document, apart from the ids of blocks (they
//! are not saved: they live as long as the document is open) and from these cases:
//!
//! - what [`decker_text::markdown`] lists for texts, and the spaces at both ends of a
//!   text;
//! - a block that says it continues the one before, when that one cannot be continued,
//!   comes back without saying so;
//! - a list item that continues a list item comes back as an item nested in it;
//! - what a person wrote under an item, after a list nested in it, continues the last item of
//!   that list;
//! - a numbered item whose `start` is the number it would have anyway comes back without
//!   it;
//! - widths are kept to a hundredth of a percent.
//!
//! Reading never fails on the blocks: what is not understood is a paragraph. Only a header
//! that is not valid TOML is an error.

mod answer;
mod blocks;
mod code;
mod containers;
pub mod editions;
mod equation;
pub(crate) mod field;
mod figure;
mod files;
mod header;
mod heading;
mod limits;
mod lists;
mod scan;
mod syntax;
mod table;
mod two_versions;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::Range;

use decker_text::markdown::Names;

use crate::block::{Block, BlockId, BlockKind};
use crate::document::Document;
use crate::operation::Operation;

use blocks::{read_blocks, write_blocks, Draft, Placed, Reader};
pub use files::{
    blocks_of_chapter, comments_of_chapter, join, main_of_chapter, read_again, write_chapter_alone,
    write_chapter_alone_placed, write_files, write_files_beside, ChapterFault, Joined, Texts,
};
pub(crate) use lists::Numbers as ItemNumbers;
pub use two_versions::two_versions;

/// Why a file could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// The header is not valid, with where and why.
    #[error("the header of the document cannot be read: {0}")]
    Header(#[from] toml::de::Error),
    /// The header could not be written.
    #[error("the header of the document cannot be written: {0}")]
    WriteHeader(#[from] toml::ser::Error),
    /// The layout in the header names a base decker does not have, or an option that
    /// cannot be read.
    #[error("the header of the document cannot be read: {0}")]
    Layout(#[from] decker_layout::LayoutError),
}

/// Writes a document as the text of its file.
///
/// # Errors
///
/// [`FormatError::WriteHeader`] if the header cannot be put in TOML, which no value of
/// [`crate::Metadata`] is known to cause.
pub fn write(document: &Document) -> Result<String, FormatError> {
    Ok(write_placed(document)?.0)
}

/// A block, and its place in the text of the file, in bytes.
pub type Place = (BlockId, Range<usize>);

/// Writes a document as [`write()`] does, and gives the place of each block in the text, in
/// bytes: what a view of the source needs to show where the cursor of the pages is. The place
/// of a block inside another (a paragraph of a theorem) is inside that of the other.
///
/// # Errors
///
/// As [`write()`].
///
/// ```
/// use std::collections::BTreeSet;
///
/// let document = decker_doc::format::read("# Tides\n\nHigh *water*.\n", &BTreeSet::new())?;
/// let (text, places) = decker_doc::format::write_placed(&document)?;
/// assert_eq!(&text[places[1].1.clone()], "High *water*.");
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn write_placed(document: &Document) -> Result<(String, Vec<Place>), FormatError> {
    let header = header::write(document, &document.comments)?;
    let (lines, places) = files::body_placed(document, files::Chapters::Inside);
    Ok(assembled_placed(header, lines, places))
}

/// The text of a file: its header, then its lines after an empty one.
fn assembled(header: String, lines: Vec<String>) -> String {
    assembled_placed(header, lines, Vec::new()).0
}

/// As [`assembled`], with the lines of the blocks made places in the text.
fn assembled_placed(header: String, lines: Vec<String>, places: Vec<Placed>) -> (String, Vec<Place>) {
    let mut out = header;
    if !out.is_empty() && !lines.is_empty() {
        out.push('\n');
    }
    let mut starts = Vec::with_capacity(lines.len());
    for line in lines {
        starts.push(out.len());
        out.push_str(&line);
        out.push('\n');
    }
    // The line end after the last line of a block is not of it.
    let at = |line: usize| starts.get(line).copied().unwrap_or(out.len());
    let in_bytes = |lines: Range<usize>| at(lines.start)..at(lines.end).saturating_sub(1).max(at(lines.start));
    let places = places.into_iter().map(|(block, lines)| (block, in_bytes(lines)));
    let mut places: Vec<_> = places.collect();
    for (_, place) in &mut places {
        place.end = place.start + out[place.clone()].trim_end().len();
    }
    (out, places)
}

/// Writes one block as it is in the file, without what surrounds it: what a program that
/// reads a document piece by piece shows of it. A block that belongs to another
/// ([`crate::BlockAttrs::continues`]) is written as if it stood alone. The text ends
/// without a line end.
///
/// ```
/// use std::collections::BTreeSet;
///
/// let document = decker_doc::format::read("# Tides\n\nHigh *water*.\n", &BTreeSet::new())?;
/// assert_eq!(decker_doc::format::write_block(&document.blocks()[1]), "High *water*.");
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn write_block(block: &Block) -> String {
    let mut alone = block.clone();
    alone.attrs = alone.attrs.at_depth(0);
    write_blocks(&[alone]).join("\n").trim_end().to_string()
}

/// Reads a document from the text of its file.
///
/// `acronyms` are the keys of the document's acronyms, which are kept in a file of their
/// own: they tell `@dns` the acronym from `@dns` the work cited.
///
/// # Errors
///
/// [`FormatError::Header`] if the header is not valid TOML or has a field decker does not
/// know; [`FormatError::Layout`] if its layout cannot be read.
///
/// ```
/// use std::collections::BTreeSet;
///
/// let source = "# Tides {#sec:tides}\n\nSee @sec:tides.\n";
/// let document = decker_doc::format::read(source, &BTreeSet::new())?;
/// assert_eq!(document.blocks().len(), 2);
/// assert_eq!(decker_doc::format::write(&document)?, source);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn read(source: &str, acronyms: &BTreeSet<String>) -> Result<Document, FormatError> {
    two_versions::read(source, acronyms)
}

/// Reads text that is to be put into a document that already has blocks: like [`read`], but
/// `@name` is a cross-reference also when `labels` (those of the document it goes into)
/// has that name.
///
/// # Errors
///
/// As [`read`].
pub fn read_among(
    source: &str,
    acronyms: &BTreeSet<String>,
    labels_among: &BTreeSet<String>,
) -> Result<Document, FormatError> {
    read_marked(source, acronyms, labels_among)
}

/// Reads a text as it is, the marks of git in it included.
fn read_marked(
    source: &str,
    acronyms: &BTreeSet<String>,
    labels_among: &BTreeSet<String>,
) -> Result<Document, FormatError> {
    // Files from Windows end their lines with two characters.
    let source = source.replace("\r\n", "\n");
    let (header, body) = split_header(&source);
    let lines: Vec<&str> = body.lines().collect();
    // `@name` is a cross-reference when a block has that label, so the labels must be
    // known before any text is read: the blocks are read once to find them, then again.
    let no_names = Names::default();
    let mut labels = labels_of(&read_blocks(&Reader::new(&no_names, 0, &RefCell::default()), &lines, false));
    labels.extend(labels_among.iter().cloned());
    let names = Names { labels, acronyms: acronyms.clone() };
    let mut document = Document::new();
    // Only the second reading is told of: a `RefCell` lets the readers, which are shared, add to it.
    let swallowed = RefCell::default();
    for (attrs, kind) in read_blocks(&Reader::new(&names, 0, &swallowed), &lines, false) {
        document.insert(usize::MAX, attrs, kind);
    }
    let read = header::read(header, &names)?;
    document.meta = read.meta;
    document.layout = read.layout;
    document.put_right = limits::layout(read.refused);
    limits::blocks(&mut document);
    limits::items(&mut document, swallowed.into_inner());
    document.proposals = read.proposals;
    document.differences = read.differences;
    for comment in read.comments {
        // Putting a comment cannot fail.
        let _ = document.apply(Operation::PutComment { comment });
    }
    Ok(document)
}

/// Cuts a file into the TOML of its header and its body. A file without a header is all
/// body.
fn split_header(source: &str) -> (&str, &str) {
    let Some(after) = source.strip_prefix(header::FENCE).and_then(|rest| rest.strip_prefix('\n')) else {
        return ("", source);
    };
    // The closing line: `+++` at the start of a line.
    let mut start = 0;
    for line in after.split_inclusive('\n') {
        if line.trim_end() == header::FENCE {
            return (&after[..start], &after[start + line.len()..]);
        }
        start += line.len();
    }
    ("", source)
}

/// The labels of blocks just read: those of the blocks and of the panels of figures.
fn labels_of(drafts: &[Draft]) -> BTreeSet<String> {
    let mut labels = BTreeSet::new();
    for (attrs, kind) in drafts {
        labels.extend(attrs.label.clone());
        if let BlockKind::Figure(figure) = kind {
            labels.extend(figure.pictures.iter().filter_map(|picture| picture.label.clone()));
        }
    }
    labels
}
