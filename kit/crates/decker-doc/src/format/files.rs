//! A document in several files: `document.md` and one file for each chapter that has one.
//!
//! In `document.md` such a chapter is a division with nothing in it:
//!
//! ```text
//! ::: {.chapter file="chapters/tank.md"}
//! :::
//! ```
//!
//! and `chapters/tank.md` holds the chapter, after a header that says where the document is
//! and has the comments on the chapter:
//!
//! ```text
//! +++
//! main = "../document.md"
//! +++
//!
//! # The tank {#sec:tank}
//!
//! The tank is 30 m long.
//! ```
//!
//! [`write_files`] cuts a document into these texts and [`join`] puts them together again. The
//! joined text has each chapter inside its division. It is also what [`write`](super::write())
//! gives and [`read`](super::read) reads, so that whatever works on the text of a document
//! (its source, its recovery copy, the comparison of two versions) works on one text.
//!
//! # Comments
//!
//! In each chapter file the comments are numbered from 1: two people can both add the first
//! comment of their chapter, and their files do not depend on each other. Joining gives them
//! the numbers that follow those of `document.md`.
//!
//! A comment on passages of two files is written in both, and is one comment again once they are
//! joined: who said it, what and when tell it ([`Comment::is_the_same_as`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use decker_text::markdown::Names;
use decker_text::Text;

use super::blocks::{read_blocks, write_blocks, write_blocks_placed, Placed, Reader};
use super::containers::{chapter_file, write_chapter};
use super::scan::{closing_colons, Fences};
use super::{assembled, assembled_placed, header, labels_of, split_header, FormatError, Place};
use crate::block::{Block, BlockKind};
use crate::chapter_files::{is_chapter_file_name, same_file_key};
use crate::comment::{Comment, CommentId};
use crate::comment_ids::{ids_in, renumbered};
use crate::document::Document;

/// The name of the file of the text of a document, when nobody chose another.
const MAIN: &str = "document.md";

/// How deep in the divisions the text of the file of a chapter is read: as in the joined text, where
/// the chapter is in its own. A chapter named inside a chapter is what it holds, since files do not
/// nest.
const IN_A_CHAPTER: usize = 1;

/// The texts of the files of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texts {
    /// The text of `document.md`.
    pub main: String,
    /// The file of each chapter that has one, with its text, in their order. A chapter that
    /// could not be read is not among them: its file is not to be written.
    pub chapters: Vec<(String, String)>,
}

/// A text put together by [`join`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    /// The text of the whole document, as [`read`](super::read) takes it.
    pub text: String,
    /// The chapters that are not in it, or not from their file: the name of the file as it is
    /// written in `document.md`, and why.
    pub faults: Vec<(String, ChapterFault)>,
}

/// Why the file of a chapter was not read. Each is the end of a sentence that starts with its
/// name: "chapters/tank.md is not found". The first three are for the one who reads the files to
/// say; decker finds the others.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChapterFault {
    /// There is no such file.
    #[error("is not found")]
    NotFound,
    /// A link takes it out of the folder of the document. A document may come from anybody: it
    /// must not have decker read or write elsewhere.
    #[error("is a link out of the folder of the document")]
    Outside,
    /// The system does not let it be read, or it is not text.
    #[error("cannot be read: {0}")]
    Unreadable(String),
    /// Its name is not that of a file decker may read.
    #[error("is not the name of a file in the folder of the document that ends in .md")]
    Name,
    /// A chapter before it has the same file.
    #[error("is the file of another chapter too")]
    Twice,
    /// `document.md` has the chapter itself. That one is taken, and the file is left alone.
    #[error("is not used: the chapter is in document.md")]
    InPlace,
    /// Its header has something else than the place of the document and comments.
    #[error("has a header that cannot be read: {0}")]
    Header(String),
    /// Something it opens is never closed, and would take in the chapters after it.
    #[error("has a block that is never closed")]
    Unclosed,
}

/// Whether the text of a document has its chapters in it, or only the names of their files.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Chapters<'a> {
    /// Inside their divisions: the joined text.
    Inside,
    /// Left out: the text of `document.md`.
    Apart,
    /// Inside, but for those in these files.
    InsideBut(&'a BTreeSet<String>),
}

/// The lines of the blocks of a document, each chapter that has a file in its division.
pub(super) fn body(document: &Document, chapters: Chapters<'_>) -> Vec<String> {
    body_placed(document, chapters).0
}

/// As [`body`], with the lines of each block. A block of a chapter whose text is left out has
/// the lines of the division that names its file.
pub(super) fn body_placed(document: &Document, chapters: Chapters<'_>) -> (Vec<String>, Vec<Placed>) {
    let blocks = document.blocks();
    let (mut lines, mut places) = (Vec::new(), Vec::new());
    // An empty line between what is there and what comes.
    let mut add = |more: Vec<String>, placed: Vec<Placed>| {
        if !lines.is_empty() && !more.is_empty() {
            lines.push(String::new());
        }
        let start = lines.len();
        places.extend(placed.into_iter().map(|(block, at)| (block, start + at.start..start + at.end)));
        lines.extend(more);
    };
    let mut at = 0;
    for chapter in document.chapter_files() {
        let (before, placed) = write_blocks_placed(&blocks[at..chapter.blocks.start], true);
        add(before, placed);
        let left_out = match chapters {
            Chapters::Inside => false,
            Chapters::Apart => true,
            Chapters::InsideBut(files) => files.contains(chapter.file),
        };
        let inside = &blocks[chapter.blocks.clone()];
        if chapter.unread || left_out {
            let division = write_chapter(chapter.file, Vec::new());
            let whole = 0..division.len();
            add(division, inside.iter().map(|block| (block.id, whole.clone())).collect());
        } else {
            let (written, placed) = write_blocks_placed(inside, true);
            // The line that opens the division comes before them.
            let placed = placed.into_iter().map(|(block, at)| (block, at.start + 1..at.end + 1)).collect();
            add(write_chapter(chapter.file, written), placed);
        }
        at = chapter.blocks.end;
    }
    let (rest, placed) = write_blocks_placed(&blocks[at..], true);
    add(rest, placed);
    (lines, places)
}

/// Writes a document as the texts of its files.
///
/// A comment goes with the chapter its passage is in. One with passages in two files is
/// written in both, and [`join`] makes one of the two; one without a passage stays in
/// `document.md`.
///
/// # Errors
///
/// As [`write`](super::write()).
///
/// ```
/// use std::collections::BTreeSet;
///
/// let source = "::: {.chapter file=\"chapters/tank.md\"}\n# The tank\n:::\n";
/// let document = decker_doc::format::read(source, &BTreeSet::new())?;
/// let texts = decker_doc::format::write_files(&document)?;
/// assert_eq!(texts.main, "::: {.chapter file=\"chapters/tank.md\"}\n:::\n");
/// assert_eq!(texts.chapters[0].0, "chapters/tank.md");
/// assert_eq!(texts.chapters[0].1, "+++\nmain = \"../document.md\"\n+++\n\n# The tank\n");
///
/// // Joined, they are the text there was.
/// let joined = decker_doc::format::join(&texts.main, |_| Ok(texts.chapters[0].1.clone()));
/// assert_eq!(joined.text, source);
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn write_files(document: &Document) -> Result<Texts, FormatError> {
    write_files_beside(document, MAIN)
}

/// As [`write_files`], for a document whose own text is in a file of another name than
/// `document.md`: the chapters say where it is.
///
/// # Errors
///
/// As [`write_files`].
pub fn write_files_beside(document: &Document, name: &str) -> Result<Texts, FormatError> {
    let blocks = document.blocks();
    let mut chapters = Vec::new();
    for chapter in document.chapter_files().into_iter().filter(|chapter| !chapter.unread) {
        let marked = ids_of(document, chapter.blocks.clone());
        let text = chapter_text(document, (chapter.file, name), &blocks[chapter.blocks.clone()], &marked)?;
        chapters.push((chapter.file.to_string(), text));
    }
    let comments = comments_without(document, |_| true);
    let main = assembled(header::write(document, &comments)?, body(document, Chapters::Apart));
    Ok(Texts { main, chapters })
}

/// The text of the file of a chapter that is open alone ([`Document::cut_out`]): `document` holds its
/// blocks and nothing else. All of them are written, whatever became of its heading, so that nothing
/// typed is lost: when it is read again, a second chapter goes to the text of the whole document, and
/// one without a title gets an empty one.
///
/// `file` is the name of the file and `name` that of the text of the whole document, `document.md`.
///
/// # Errors
///
/// As [`write`](super::write()).
pub fn write_chapter_alone(document: &Document, file: &str, name: &str) -> Result<String, FormatError> {
    write_chapter_alone_placed(document, file, name).map(|(text, _)| text)
}

/// As [`write_chapter_alone`], with the place of each block, as [`write_placed`](super::write_placed)
/// gives them.
///
/// # Errors
///
/// As [`write`](super::write()).
pub fn write_chapter_alone_placed(
    document: &Document,
    file: &str,
    name: &str,
) -> Result<(String, Vec<Place>), FormatError> {
    // Also a comment whose passage is gone: this file is the only place it can be in.
    let mut marked = ids_of(document, 0..document.blocks().len());
    marked.extend(document.comments.iter().map(|comment| comment.id.0));
    chapter_text_placed(document, (file, name), document.blocks(), &marked)
}

/// Where the text of a chapter says the text of its document is, from the folder of the chapter:
/// `../document.md`. `None` when the text is not that of a chapter.
///
/// ```
/// use decker_doc::format::main_of_chapter;
///
/// let chapter = "+++\nmain = \"../document.md\"\n+++\n\n# The tank\n";
/// assert_eq!(main_of_chapter(chapter).as_deref(), Some("../document.md"));
/// assert_eq!(main_of_chapter("# A paper\n"), None);
/// ```
pub fn main_of_chapter(text: &str) -> Option<String> {
    let text = text.replace("\r\n", "\n");
    header::main_of_chapter(split_header(&text).0)
}

/// How many blocks the file of a chapter holds, the title it gets when it has none included. More
/// than the chapter has once it is in its document ([`crate::ChapterFile::blocks`]) means that the
/// last ones are no part of it: a second title of level 1 was written there, or the list of
/// references that closes the document.
pub fn blocks_of_chapter(text: &str) -> usize {
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = split_header(&text).1.lines().collect();
    let blocks = read_blocks(&Reader::new(&Names::default(), IN_A_CHAPTER, &RefCell::default()), &lines, false);
    let has_title = blocks.first().is_some_and(|(_, kind)| matches!(kind, BlockKind::Heading(one) if one.level == 1));
    blocks.len() + usize::from(!has_title)
}

/// The comments in the header of the file of a chapter, those without a passage included. Once the
/// chapter is in its document, those belong to `document.md`.
pub fn comments_of_chapter(text: &str) -> Vec<Comment> {
    let text = text.replace("\r\n", "\n");
    header::read_chapter(split_header(&text).0).unwrap_or_default()
}

/// The comments of the text that has not the chapters `apart` says of a file: those with a passage
/// in what stays, and those without any.
fn comments_without(document: &Document, apart: impl Fn(&str) -> bool) -> Vec<Comment> {
    let title_block = [&document.meta.title, &document.meta.summary];
    let mut staying: BTreeSet<u64> = title_block.into_iter().flat_map(Text::comment_ids).collect();
    let mut leaving: BTreeSet<u64> = BTreeSet::new();
    let mut at = 0;
    for chapter in document.chapter_files() {
        staying.extend(ids_of(document, at..chapter.blocks.start));
        at = chapter.blocks.end;
        // A chapter that was not read is written in no file: a comment on its title stays.
        if chapter.unread {
            continue;
        }
        let marked = ids_of(document, chapter.blocks.clone());
        if apart(chapter.file) { &mut leaving } else { &mut staying }.extend(marked);
    }
    staying.extend(ids_of(document, at..document.blocks().len()));
    let stays = |id: u64| staying.contains(&id) || !leaving.contains(&id);
    document.comments.iter().filter(|one| stays(one.id.0)).cloned().collect()
}

/// The ids of the comments whose passages are in these blocks.
fn ids_of(document: &Document, blocks: Range<usize>) -> BTreeSet<u64> {
    document.blocks()[blocks].iter().flat_map(|block| ids_in(&block.kind)).collect()
}

/// The text of the file of a chapter, given its name and that of the text of the document. `marked`
/// are the ids of the comments on it.
fn chapter_text(
    document: &Document,
    (file, name): (&str, &str),
    blocks: &[Block],
    marked: &BTreeSet<u64>,
) -> Result<String, FormatError> {
    chapter_text_placed(document, (file, name), blocks, marked).map(|(text, _)| text)
}

/// As [`chapter_text`], with the place of each block.
fn chapter_text_placed(
    document: &Document,
    (file, name): (&str, &str),
    blocks: &[Block],
    marked: &BTreeSet<u64>,
) -> Result<(String, Vec<Place>), FormatError> {
    // From 1 on, in the order they have.
    let ids: BTreeMap<u64, u64> = marked.iter().copied().zip(1..).collect();
    let comments: Vec<Comment> = document
        .comments
        .iter()
        .filter_map(|comment| Some(Comment { id: CommentId(*ids.get(&comment.id.0)?), ..comment.clone() }))
        .collect();
    // One folder up for each folder the file is in.
    let main = format!("{}{name}", "../".repeat(file.matches('/').count()));
    let (lines, places) = if ids.is_empty() {
        write_blocks_placed(blocks, true)
    } else {
        write_blocks_placed(&renumbered(blocks, &|id| ids.get(&id).copied().unwrap_or(id)), true)
    };
    Ok(assembled_placed(header::write_chapter(main, &comments)?, lines, places))
}

/// Puts the files of a document together, as one text. `main` is the text of `document.md`;
/// `read` gives the text of a file, from its name, or why it cannot be read.
///
/// Reading never fails on a chapter: one that is not there or cannot be read is left empty and
/// told in [`Joined::faults`], so that the rest of a thesis opens. In the document it is then a
/// title that says so ([`crate::ChapterFile::unread`]).
///
/// `read` is only asked for names that stay in the folder ([`is_chapter_file_name`]), each
/// once.
pub fn join(main: &str, read: impl FnMut(&str) -> Result<String, ChapterFault>) -> Joined {
    put_together(main, false, read)
}

/// The text of a document with some of its chapters, those of `files`, read again from their
/// files, and the rest as it is in the document. When someone else wrote a chapter, that is how
/// their version comes in beside the work that is not saved in the others.
///
/// `read` is as for [`join`]; it is asked for the chapters that could not be read before too.
///
/// # Errors
///
/// As [`write`](super::write).
pub fn read_again(
    document: &Document,
    files: &BTreeSet<String>,
    read: impl FnMut(&str) -> Result<String, ChapterFault>,
) -> Result<Joined, FormatError> {
    let comments = comments_without(document, |file| files.contains(file));
    let rest = assembled(header::write(document, &comments)?, body(document, Chapters::InsideBut(files)));
    Ok(put_together(&rest, true, read))
}

/// Does the work of [`join`] and [`read_again`]. A chapter that is in its division already is
/// expected with `filled`, and a fault without.
fn put_together(main: &str, filled: bool, mut read: impl FnMut(&str) -> Result<String, ChapterFault>) -> Joined {
    let main = main.replace("\r\n", "\n");
    let (head, body) = split_header(&main);
    let lines: Vec<&str> = body.lines().collect();
    let comments = header::comments(head);
    let highest = comments.iter().map(|comment| comment.id.0).chain(marked_in(body)).max().unwrap_or(0);
    let mut joiner = Joiner { next_id: highest + 1, comments, taken: BTreeSet::new(), faults: Vec::new() };
    let mut out: Vec<String> = Vec::new();
    let mut fences = Fences::default();
    let mut at = 0;
    while at < lines.len() {
        let chapter = if fences.is_open() { None } else { chapter_file(lines[at]) };
        let Some(file) = chapter else {
            fences.is_inside(lines[at]);
            out.push(lines[at].to_string());
            at += 1;
            continue;
        };
        let close = closing_colons(&lines, at).unwrap_or(lines.len());
        let inside = &lines[at + 1..close];
        let is_here = inside.iter().any(|line| !line.trim().is_empty());
        if is_here && filled {
            joiner.taken.insert(same_file_key(&file));
            out.extend(lines[at..=close.min(lines.len() - 1)].iter().map(ToString::to_string));
        } else if is_here {
            // The chapter is here: it stays here, and its file as it is.
            out.extend(inside.iter().map(ToString::to_string));
            joiner.faults.push((file, ChapterFault::InPlace));
        } else {
            let text = joiner.chapter(&file, &mut read).unwrap_or_else(|fault| {
                joiner.faults.push((file.clone(), fault));
                Vec::new()
            });
            out.extend(write_chapter(&file, text));
        }
        at = close + 1;
    }
    // The header can only fail to be written if it could not be read, and is then left alone.
    let head = header::with_comments(head, &joiner.comments).unwrap_or_default();
    let mut text = head;
    for line in out {
        text.push_str(&line);
        text.push('\n');
    }
    Joined { text, faults: joiner.faults }
}

/// What joining keeps from one chapter to the next.
struct Joiner {
    /// The next id for a comment of a chapter.
    next_id: u64,
    /// The comments of `document.md`, then those of the chapters, with their new ids.
    comments: Vec<Comment>,
    /// The files asked for, to read none twice.
    taken: BTreeSet<String>,
    /// What went wrong.
    faults: Vec<(String, ChapterFault)>,
}

impl Joiner {
    /// The lines of a chapter from its file, ready to be put in a division.
    fn chapter(
        &mut self,
        file: &str,
        read: &mut impl FnMut(&str) -> Result<String, ChapterFault>,
    ) -> Result<Vec<String>, ChapterFault> {
        if !is_chapter_file_name(file) {
            return Err(ChapterFault::Name);
        }
        if !self.taken.insert(same_file_key(file)) {
            return Err(ChapterFault::Twice);
        }
        let text = read(file)?.replace("\r\n", "\n");
        let (head, body) = split_header(&text);
        let comments = header::read_chapter(head).map_err(|error| ChapterFault::Header(error.to_string()))?;
        let lines: Vec<String> = body.trim_matches('\n').lines().map(str::to_string).collect();
        // Most chapters go in as they are written.
        if comments.is_empty() && marked_in(body).next().is_none() && is_closed(&lines) {
            return Ok(or_a_title(lines));
        }
        let lines = or_a_title(self.rewritten(body, comments));
        if is_closed(&lines) {
            Ok(lines)
        } else {
            Err(ChapterFault::Unclosed)
        }
    }

    /// A chapter read by itself and written again: its comments with new ids, and whatever it
    /// opens closed.
    fn rewritten(&mut self, body: &str, comments: Vec<Comment>) -> Vec<String> {
        let lines: Vec<&str> = body.lines().collect();
        // Only its own labels are known here. A name of another chapter is read as a citation,
        // and written as it was.
        let first = Names::default();
        let labels = labels_of(&read_blocks(&Reader::new(&first, IN_A_CHAPTER, &RefCell::default()), &lines, false));
        let names = Names { labels, ..Names::default() };
        let mut chapter = Document::new();
        for (attrs, kind) in read_blocks(&Reader::new(&names, IN_A_CHAPTER, &RefCell::default()), &lines, false) {
            chapter.insert(usize::MAX, attrs, kind);
        }
        // Also for a mark whose comment is not in the header: it must not become the mark of
        // a comment of another chapter.
        let mut old = ids_of(&chapter, 0..chapter.blocks().len());
        old.extend(comments.iter().map(|comment| comment.id.0));
        let ids = self.taken_in(comments, old);
        write_blocks(&renumbered(chapter.blocks(), &|id| ids.get(&id).copied().unwrap_or(id)), true)
    }

    /// Takes the comments of a chapter among those of the document, and gives the new id of each of
    /// its `old` ones.
    fn taken_in(&mut self, comments: Vec<Comment>, old: BTreeSet<u64>) -> BTreeMap<u64, u64> {
        let mut ids: BTreeMap<u64, u64> = BTreeMap::new();
        let mut left = Vec::new();
        for comment in comments {
            // Another file has it too. Two in this file that say the same are two.
            let same = self
                .comments
                .iter_mut()
                .find(|known| known.is_the_same_as(&comment) && ids.values().all(|taken| *taken != known.id.0));
            match same {
                Some(known) if !ids.contains_key(&comment.id.0) => {
                    ids.insert(comment.id.0, known.id.0);
                    known.join(comment);
                }
                _ => left.push(comment),
            }
        }
        for id in old {
            ids.entry(id).or_insert_with(|| {
                self.next_id += 1;
                self.next_id - 1
            });
        }
        let mut given: BTreeSet<u64> = self.comments.iter().map(|known| known.id.0).collect();
        for comment in left {
            let mut id = ids.get(&comment.id.0).copied().unwrap_or(self.next_id);
            // Somebody wrote two comments with one number: the passages are of the first, and the
            // second is kept without one.
            if !given.insert(id) {
                id = self.next_id;
                self.next_id += 1;
                given.insert(id);
            }
            self.comments.push(Comment { id: CommentId(id), ..comment });
        }
        ids
    }
}

/// The ids in what looks like the mark of a comment, `{.comment id="3"}`. A formula or code may
/// say the same: this only tells which numbers to stay away from.
fn marked_in(text: &str) -> impl Iterator<Item = u64> + '_ {
    text.split(".comment").skip(1).map(|after| {
        let digits = after.trim_start().trim_start_matches("id=").trim_start_matches('"');
        let end = digits.find(|letter: char| !letter.is_ascii_digit()).unwrap_or(digits.len());
        digits[..end].parse().unwrap_or(0)
    })
}

/// The lines of a chapter, or an empty title for a file with nothing in it: a chapter that somebody is
/// about to write. An empty division would say that the file could not be read.
fn or_a_title(lines: Vec<String>) -> Vec<String> {
    if lines.iter().all(|line| line.trim().is_empty()) {
        vec!["#".to_string()]
    } else {
        lines
    }
}

/// Whether lines close what they open, and nothing else: put in a division, they end where it
/// ends.
fn is_closed(lines: &[String]) -> bool {
    let mut all = vec!["::: {.chapter}"];
    all.extend(lines.iter().map(String::as_str));
    all.push(":::");
    closing_colons(&all, 0) == Some(all.len() - 1)
}

#[cfg(test)]
mod tests;
