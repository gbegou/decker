//! The header of the file: the title block and the comments, in TOML between two `+++`
//! lines.
//!
//! ```text
//! +++
//! title = "Waves in a *shallow* tank"
//! language = "en"
//! affiliations = ["University of Brest"]
//!
//! [[authors]]
//! name = "Ana Le Gall"
//! affiliations = [1]
//! corresponding = true
//!
//! [layout]
//! base = "JFM"
//!
//! [layout.text]
//! size = "11pt"
//!
//! [[comments]]
//! id = 3
//! text = "Is this the right depth?"
//! author = "Ben"
//! +++
//! ```
//!
//! The structures here are the header as it is written: they mirror
//! [`crate::Metadata`] and [`crate::Comment`] with what the file wants different (texts as
//! Markdown, affiliations counted from 1, nothing written for what is empty). `serde`
//! turns them into TOML and back; the `#[serde(...)]` lines say how.
//!
//! The layout is written as what differs from its base (see
//! [`decker_layout::Layout::to_table`]), and not at all when it is the usual one.

use decker_layout::{unread, Layout, Refused};
use decker_text::markdown::{self, Names};
use serde::{Deserialize, Serialize};

use super::FormatError;
use crate::comment::{Comment, CommentId, Message};
use crate::difference::Difference;
use crate::document::Document;
use crate::layout_proposal::LayoutProposal;
use crate::meta::{Author, Metadata};
use crate::picture_info::PictureEntry;
use crate::properties::FileMetadataEntry;

/// The line before and after the header.
pub(super) const FENCE: &str = "+++";

/// Whether a value is the default of its type: used to leave out of the file what is
/// empty or false.
///
/// `T: Default + PartialEq` reads "for any type `T` that has a default value and can be
/// compared".
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// The header as written.
///
/// `default` lets every field be absent from the file. One decker does not know, which may be a slip or come from a newer
/// decker, is kept in `unread`, and told in the Problems panel.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Header {
    /// The title, as Markdown.
    #[serde(skip_serializing_if = "is_default")]
    title: String,
    /// The date to print, in the words of the author: it is not read as a date.
    #[serde(skip_serializing_if = "is_default")]
    date: String,
    /// The language of the text, as a code (`en`, `fr`).
    #[serde(skip_serializing_if = "is_default")]
    language: String,
    /// The keywords, one per entry, as plain text.
    #[serde(skip_serializing_if = "is_default")]
    keywords: Vec<String>,
    /// The files of the bibliography.
    #[serde(skip_serializing_if = "is_default")]
    bibliography: Vec<String>,
    /// Whether edits are tracked.
    #[serde(skip_serializing_if = "is_default")]
    track_changes: bool,
    /// Whether the numbers wait to be updated until somebody asks.
    #[serde(skip_serializing_if = "is_default")]
    numbers_on_demand: bool,
    /// Whether the pages leave the authors out.
    #[serde(skip_serializing_if = "is_default")]
    hide_authors: bool,
    /// The institutions.
    #[serde(skip_serializing_if = "is_default")]
    affiliations: Vec<String>,
    /// The abstract, as Markdown, one sentence per line.
    #[serde(rename = "abstract", skip_serializing_if = "is_default")]
    summary: String,
    /// One `[[authors]]` table for each, in the order they sign.
    #[serde(skip_serializing_if = "is_default")]
    authors: Vec<AuthorEntry>,
    /// The metadata of the files made of the document.
    #[serde(skip_serializing_if = "is_default")]
    file: FileMetadataEntry,
    /// One `[editions.key]` table for each edition, the one used by itself first.
    #[serde(skip_serializing_if = "is_default")]
    editions: toml::Table,
    /// One `[tags.teacher]` table for each tag that says how it is numbered.
    #[serde(skip_serializing_if = "is_default")]
    tags: toml::Table,
    /// What is known of the pictures.
    #[serde(skip_serializing_if = "is_default")]
    pub pictures: Vec<PictureEntry>,
    /// The layout: its base and what differs from it. `toml::Table` is TOML that is not
    /// read into a structure yet; `decker-layout` does that.
    #[serde(skip_serializing_if = "is_default")]
    layout: toml::Table,
    /// One `[[comments]]` table for each; the passages they are about are marked in the text.
    #[serde(skip_serializing_if = "is_default")]
    comments: Vec<CommentEntry>,
    /// The changes of the layout that wait for a decision.
    #[serde(skip_serializing_if = "is_default")]
    proposals: Vec<LayoutProposal>,
    /// What a co-author changed otherwise than we did, and waits for a choice.
    #[serde(skip_serializing_if = "is_default")]
    differences: Vec<Difference>,
    /// The fields decker does not know. `flatten` tells `serde` that they stand among the others: what has no field
    /// above goes here.
    #[serde(flatten)]
    unread: toml::Table,
}

/// An author as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct AuthorEntry {
    /// The name to print; the only field that is always written.
    name: String,
    /// The author's institutions, counted from 1.
    #[serde(skip_serializing_if = "is_default")]
    affiliations: Vec<usize>,
    /// The e-mail address.
    #[serde(skip_serializing_if = "is_default")]
    email: String,
    /// The ORCID identifier.
    #[serde(skip_serializing_if = "is_default")]
    orcid: String,
    /// Whether this is the author to write to.
    #[serde(skip_serializing_if = "is_default")]
    corresponding: bool,
    /// The fields decker does not know. `flatten` tells `serde` that they stand among the others: what has no field
    /// above goes here.
    #[serde(flatten)]
    unread: toml::Table,
}

/// A comment as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct CommentEntry {
    /// Its id, which the text refers to.
    id: u64,
    /// What it says.
    text: String,
    /// Who wrote it.
    #[serde(skip_serializing_if = "is_default")]
    author: String,
    /// When.
    #[serde(skip_serializing_if = "is_default")]
    date: String,
    /// Whether it is dealt with.
    #[serde(skip_serializing_if = "is_default")]
    resolved: bool,
    /// The answers to it, the oldest first.
    #[serde(skip_serializing_if = "is_default")]
    replies: Vec<ReplyEntry>,
    /// The fields decker does not know. `flatten` tells `serde` that they stand among the others: what has no field
    /// above goes here.
    #[serde(flatten)]
    unread: toml::Table,
}

/// A reply as written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct ReplyEntry {
    /// What it says.
    text: String,
    /// Who wrote it.
    #[serde(skip_serializing_if = "is_default")]
    author: String,
    /// When.
    #[serde(skip_serializing_if = "is_default")]
    date: String,
    /// The fields decker does not know. `flatten` tells `serde` that they stand among the others: what has no field
    /// above goes here.
    #[serde(flatten)]
    unread: toml::Table,
}

/// The header of the file of a chapter. The title block and the layout have one place, the
/// file of the document: a field that is not here is refused, not dropped.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ChapterHeader {
    /// The file of the document, from the folder of this one.
    main: String,
    /// The comments on the chapter, numbered from 1.
    #[serde(skip_serializing_if = "is_default")]
    comments: Vec<CommentEntry>,
}

/// Writes the header of the file of a chapter, with its `+++` lines.
pub(super) fn write_chapter(main: String, comments: &[Comment]) -> Result<String, FormatError> {
    let header = ChapterHeader { main, comments: comments.iter().map(comment_entry).collect() };
    Ok(format!("{FENCE}\n{}{FENCE}\n", toml::to_string(&header)?))
}

/// Reads the comments of the header of the file of a chapter.
pub(super) fn read_chapter(source: &str) -> Result<Vec<Comment>, FormatError> {
    let header: ChapterHeader = toml::from_str(source)?;
    Ok(header.comments.into_iter().map(comment).collect())
}

/// Where the header of the file of a chapter says the text of the document is; `None` when it is not
/// such a header.
pub(super) fn main_of_chapter(source: &str) -> Option<String> {
    let header: ChapterHeader = toml::from_str(source).ok()?;
    (!header.main.is_empty()).then_some(header.main)
}

/// The comments in a header, given as TOML. Empty when it cannot be read: who reads the
/// document is told then.
pub(super) fn comments(source: &str) -> Vec<Comment> {
    let header: Header = toml::from_str(source).unwrap_or_default();
    header.comments.into_iter().map(comment).collect()
}

/// A header, given as TOML, with these comments in the place of its own, and its `+++` lines. The
/// rest is as it was written; a header that cannot be read is left alone, and so is one whose
/// comments are these.
pub(super) fn with_comments(source: &str, comments: &[Comment]) -> Result<String, FormatError> {
    let as_it_is = || if source.is_empty() { String::new() } else { format!("{FENCE}\n{source}{FENCE}\n") };
    let Ok(mut header) = toml::from_str::<Header>(source) else { return Ok(as_it_is()) };
    let entries: Vec<CommentEntry> = comments.iter().map(comment_entry).collect();
    if header.comments == entries {
        return Ok(as_it_is());
    }
    header.comments = entries;
    Ok(format!("{FENCE}\n{}{FENCE}\n", toml::to_string(&header)?))
}

/// Writes the header, with its `+++` lines and these comments; nothing when there is nothing
/// to say.
pub(super) fn write(document: &Document, comments: &[Comment]) -> Result<String, FormatError> {
    // The usual layout is not written: a plain document has no header at all.
    let layout = if document.layout == Layout::default() { toml::Table::new() } else { document.layout.to_table()? };
    let header = Header {
        layout,
        comments: comments.iter().map(comment_entry).collect(),
        proposals: document.proposals.clone(),
        differences: document.differences.clone(),
        ..title_block(&document.meta)
    };
    if header == Header::default() {
        return Ok(String::new());
    }
    Ok(format!("{FENCE}\n{}{FENCE}\n", toml::to_string(&header)?))
}

/// The header of a title block alone.
pub(super) fn title_block(meta: &Metadata) -> Header {
    Header {
        title: markdown::write_on_one_line(&meta.title),
        date: meta.date.clone(),
        language: meta.language.clone(),
        keywords: meta.keywords.clone(),
        bibliography: meta.bibliography.clone(),
        track_changes: meta.track_changes,
        numbers_on_demand: meta.numbers_on_demand,
        hide_authors: meta.hide_authors,
        affiliations: meta.affiliations.clone(),
        summary: markdown::write(&meta.summary),
        authors: meta.authors.iter().map(author_entry).collect(),
        file: (&meta.file).into(),
        editions: super::editions::written_with_exam(&meta.editions),
        tags: super::editions::written_tags(&meta.tags),
        pictures: meta.pictures.iter().map(PictureEntry::from).collect(),
        unread: unread::table(&meta.unread),
        ..Header::default()
    }
}

/// An author as it is written.
fn author_entry(author: &Author) -> AuthorEntry {
    AuthorEntry {
        name: author.name.clone(),
        affiliations: author.affiliations.iter().map(|rank| rank + 1).collect(),
        email: author.email.clone(),
        orcid: author.orcid.clone(),
        corresponding: author.corresponding,
        unread: unread::table(&author.unread),
    }
}

/// A comment as it is written.
fn comment_entry(comment: &Comment) -> CommentEntry {
    let reply = |note: &Message| ReplyEntry {
        text: note.text.clone(),
        author: note.author.clone(),
        date: note.date.clone(),
        unread: unread::table(&note.unread),
    };
    CommentEntry {
        id: comment.id.0,
        text: comment.note.text.clone(),
        author: comment.note.author.clone(),
        date: comment.note.date.clone(),
        resolved: comment.resolved,
        replies: comment.replies.iter().map(reply).collect(),
        unread: unread::table(&comment.note.unread),
    }
}

/// What a header says of a document.
pub(super) struct Read {
    /// The title block.
    pub meta: Metadata,
    /// The layout, with what the header leaves out taken from its base.
    pub layout: Layout,
    /// What the header said of the layout and could not be used.
    pub refused: Vec<Refused>,
    /// The comments; where each one points is in the text that follows the header.
    pub comments: Vec<Comment>,
    /// The changes proposed for the layout.
    pub proposals: Vec<LayoutProposal>,
    /// What waits for a choice between ours and a co-author's.
    pub differences: Vec<Difference>,
}

/// Reads a header from the TOML between the `+++` lines.
pub(super) fn read(source: &str, names: &Names) -> Result<Read, FormatError> {
    let mut header: Header = toml::from_str(source)?;
    let (layout, refused) = Layout::from_table_checked(&header.layout)?;
    let comments = std::mem::take(&mut header.comments).into_iter().map(comment).collect();
    let (proposals, differences) = (std::mem::take(&mut header.proposals), std::mem::take(&mut header.differences));
    Ok(Read { meta: metadata(header, names)?, layout, refused, comments, proposals, differences })
}

/// The title block a header says.
pub(super) fn metadata(header: Header, names: &Names) -> Result<Metadata, FormatError> {
    let author = |entry: AuthorEntry| Author {
        name: entry.name,
        // Counted from 1 in the file, from 0 in the model.
        affiliations: entry.affiliations.iter().map(|number| number.saturating_sub(1)).collect(),
        email: entry.email,
        orcid: entry.orcid,
        corresponding: entry.corresponding,
        unread: unread::kept(&entry.unread),
    };
    Ok(Metadata {
        title: markdown::read(header.title.trim(), names),
        authors: header.authors.into_iter().map(author).collect(),
        affiliations: header.affiliations,
        summary: markdown::read(header.summary.trim(), names),
        keywords: header.keywords,
        date: header.date,
        language: header.language,
        bibliography: header.bibliography,
        track_changes: header.track_changes,
        numbers_on_demand: header.numbers_on_demand,
        hide_authors: header.hide_authors,
        editions: super::editions::read_with_exam(header.editions)?,
        tags: super::editions::read_tags(header.tags)?,
        file: header.file.into(),
        pictures: header.pictures.into_iter().map(|entry| entry.read(names)).collect(),
        unread: unread::kept(&header.unread),
    })
}

/// A comment from what is written.
fn comment(entry: CommentEntry) -> Comment {
    let message = |text, author, date, unread| Message { text, author, date, unread: unread::kept(&unread) };
    let reply = |entry: ReplyEntry| message(entry.text, entry.author, entry.date, entry.unread);
    Comment {
        id: CommentId(entry.id),
        note: message(entry.text, entry.author, entry.date, entry.unread),
        replies: entry.replies.into_iter().map(reply).collect(),
        resolved: entry.resolved,
    }
}
