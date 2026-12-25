//! Chapters kept in files of their own: which there are, and what each holds.
//!
//! In memory a document is one list of blocks, whole. The heading of a chapter says in which
//! file the chapter is kept ([`crate::Heading::file`]), and nothing else has to: a paragraph
//! typed or pasted is in the file of the chapter it is in. Reading joins the files and saving
//! splits them (`format/files.rs`); everything between works on the whole document.
//!
//! A file holds **one chapter**: from its heading of level 1 to the next heading of level 1.
//! The lists that close the document (its bibliography, its index) belong to no chapter and
//! stay in the file of the document. See `docs/dev/architecture/chapters.md`.

use std::collections::BTreeSet;
use std::ops::Range;

use decker_text::Text;
use serde::Serialize;
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;

use crate::block::{Block, BlockAttrs, BlockKind, Heading};
use crate::comment_ids::ids_in;
use crate::document::Document;
use crate::label::{folded, slug};

/// The folder decker puts the files of chapters in.
const FOLDER: &str = "chapters";
/// How the name of the file of a chapter ends.
const ENDING: &str = ".md";
/// What the title of a chapter whose file could not be read starts with.
const UNREAD: &str = "Chapter not read: ";

/// A chapter kept in a file of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterFile<'a> {
    /// The file, from the folder of the document: `chapters/tank.md`.
    pub file: &'a str,
    /// The ranks of its blocks, its heading first.
    pub blocks: Range<usize>,
    /// Whether the file could not be read: the document only has a title that says so.
    /// Such a file must not be written, or what it holds would be lost.
    pub unread: bool,
}

/// Whether a name can be that of the file of a chapter: a file of the folder of the
/// document, or of a folder in it, that ends in `.md`.
///
/// A document may come from anybody. A name with `..` or one that starts at the root of the
/// disk would let it read and write elsewhere, so those are refused, with what some system
/// does not take in a name, hidden files, and the file of the document itself.
///
/// ```
/// use decker_doc::is_chapter_file_name;
///
/// assert!(is_chapter_file_name("chapters/tank.md"));
/// assert!(!is_chapter_file_name("../tank.md"));
/// assert!(!is_chapter_file_name("/etc/tank.md"));
/// assert!(!is_chapter_file_name("document.md"));
/// ```
pub fn is_chapter_file_name(name: &str) -> bool {
    /// Letters Windows takes in no name of file; `\` would also cut the name there.
    const REFUSED: &str = "\\:*?\"<>|";
    let fits = |part: &str| {
        !part.is_empty()
            // `..`, `.` and hidden files.
            && !part.starts_with('.')
            // Windows drops a dot or a space at the end: two names would be one file.
            && !part.ends_with(['.', ' '])
            && !part.starts_with(' ')
            && !part.chars().any(|letter| letter.is_control() || REFUSED.contains(letter))
    };
    name.split('/').all(fits) && name.ends_with(ENDING) && name.to_lowercase() != "document.md"
}

/// The key two names share when they are one file on a disk that does not tell capitals
/// apart, as those of Windows and macOS. macOS also takes an accent written apart from its letter for
/// the letter with it.
///
/// ```
/// use decker_doc::same_file_key;
///
/// assert_eq!(same_file_key("chapters/Tank.md"), same_file_key("chapters/tank.md"));
/// assert_eq!(same_file_key("the\u{301}orie.md"), same_file_key("Th\u{e9}orie.md"));
/// ```
pub fn same_file_key(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase().nfc().collect()
}

/// Added to the ids of the blocks that are around a chapter open alone ([`Document::cut_out`]): the
/// chapter goes on giving ids of its own, and none may be that of another block.
const AROUND: u64 = 1 << 40;

/// A chapter open alone, and what is around it in the document.
#[derive(Debug, Clone, Default)]
pub struct CutOut {
    /// The chapter: the title block and the layout of the document, the blocks of the chapter, and
    /// the comments on them.
    pub chapter: Document,
    /// The blocks before it, to be counted and referred to. Their ids are not those they have in the
    /// document.
    pub before: Vec<Block>,
    /// Those after it.
    pub after: Vec<Block>,
}

/// The title that stands for a chapter whose file could not be read. It is known again by its
/// words, so that the document is written back as it was read and the file is left alone.
pub(crate) fn unread_heading(file: &str) -> Heading {
    Heading { text: Text::plain(&format!("{UNREAD}{file}")), file: Some(file.to_string()), ..Heading::default() }
}

/// Whether blocks are only the title that stands for a chapter that could not be read. A title
/// marked as removed, when changes are tracked, still is that title: nothing of the chapter was
/// here to be removed.
fn is_unread(blocks: &[Block], file: &str) -> bool {
    let [Block { attrs, kind: BlockKind::Heading(heading), .. }] = blocks else { return false };
    let title = unread_heading(file);
    let unmarked = BlockAttrs { revision: None, ..attrs.clone() };
    unmarked == BlockAttrs::default()
        && heading.text.to_plain() == title.text.to_plain()
        && *heading == Heading { text: heading.text.clone(), ..title }
}

/// The ranks of the blocks that are inside no other, as they are written in the file.
fn outer_blocks(blocks: &[Block]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < blocks.len() {
        found.push(at);
        let inside = blocks[at + 1..].iter().take_while(|block| block.attrs.continues).count();
        at += 1 + if blocks[at].kind.holds_blocks() { inside } else { 0 };
    }
    found
}

/// Where the lists that close a document start: the rank after its last block when there are
/// none.
fn closing_lists(blocks: &[Block], outer: &[usize]) -> usize {
    let lists = outer.iter().rev().take_while(|rank| matches!(blocks[**rank].kind, BlockKind::Listing(_)));
    lists.last().copied().unwrap_or(blocks.len())
}

/// The heading that starts a chapter, when a block is one.
fn chapter_heading(block: &Block) -> Option<&Heading> {
    match &block.kind {
        BlockKind::Heading(heading) if heading.level == 1 => Some(heading),
        _ => None,
    }
}

/// Where the chapters of a document are kept, for a command that puts them all in files or back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, TS, schemars::JsonSchema)]
pub struct ChaptersKept {
    /// The chapters that are in a file of their own, or can be.
    pub all: usize,
    /// Those that are.
    pub in_files: usize,
}

impl Document {
    /// The chapters of the document: the ranks of the blocks of each, its heading of level 1
    /// first. What comes before the first heading, and the lists that close the document, are
    /// in none.
    pub fn chapters(&self) -> Vec<Range<usize>> {
        let blocks = self.blocks();
        let outer = outer_blocks(blocks);
        let end = closing_lists(blocks, &outer);
        let starts: Vec<usize> =
            outer.into_iter().filter(|rank| *rank < end && chapter_heading(&blocks[*rank]).is_some()).collect();
        let ends = starts.iter().skip(1).copied().chain([end]);
        starts.iter().copied().zip(ends).map(|(start, end)| start..end).collect()
    }

    /// The chapters that go to files when all are asked to: every one, but for a title that only
    /// announces the lists that close the document. That one says nothing by itself, and its
    /// lists stay in the file of the document.
    pub fn chapters_with_text(&self) -> Vec<Range<usize>> {
        let (blocks, mut chapters) = (self.blocks(), self.chapters());
        let announces = |last: &Range<usize>| last.len() == 1 && last.end < blocks.len();
        if chapters.last().is_some_and(announces) {
            chapters.pop();
        }
        chapters
    }

    /// The chapter kept in a file, by itself. `held` is how many blocks its file holds
    /// ([`blocks_of_chapter`](crate::format::blocks_of_chapter)): a second title written in it makes
    /// them more than the chapter has, and text of `document.md` after the chapter makes them fewer.
    /// `None` takes the chapter as it is. Gives `None` when no chapter is kept in the file, or when it
    /// could not be read.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    ///
    /// let source = "# Tides\n\n::: {.chapter file=\"chapters/tank.md\"}\n# The tank\n\nLong.\n:::\n";
    /// let document = decker_doc::format::read(source, &BTreeSet::new())?;
    /// let cut = document.cut_out("chapters/tank.md", None).expect("it is there");
    /// assert_eq!((cut.before.len(), cut.chapter.blocks().len(), cut.after.len()), (1, 2, 0));
    /// assert!(document.cut_out("chapters/tides.md", None).is_none());
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn cut_out(&self, file: &str, held: Option<usize>) -> Option<CutOut> {
        let key = same_file_key(file);
        let found = self.chapter_files().into_iter().find(|one| !one.unread && same_file_key(one.file) == key)?;
        let blocks = self.blocks();
        let start = found.blocks.start;
        let end = held.map_or(found.blocks.end, |held| (start + held.max(1)).min(blocks.len()));
        let mut chapter = self.excerpt(&blocks[start..end]);
        let marked: BTreeSet<u64> = chapter.blocks().iter().flat_map(|block| ids_in(&block.kind)).collect();
        chapter.comments = self.comments.iter().filter(|one| marked.contains(&one.id.0)).cloned().collect();
        let around = |blocks: &[Block]| {
            let mut blocks = blocks.to_vec();
            blocks.iter_mut().for_each(|block| block.id.0 += AROUND);
            blocks
        };
        let (before, after) = (around(&blocks[..start]), around(&blocks[end..]));
        Some(CutOut { chapter, before, after })
    }

    /// How many chapters can be kept in files, and how many are.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    ///
    /// let source = "::: {.chapter file=\"chapters/tank.md\"}\n# The tank\n:::\n\n# Tides\n";
    /// let document = decker_doc::format::read(source, &BTreeSet::new())?;
    /// let kept = document.chapters_kept();
    /// assert_eq!((kept.all, kept.in_files), (2, 1));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn chapters_kept(&self) -> ChaptersKept {
        let in_files = self.chapter_files();
        let has_file = |chapter: &Range<usize>| in_files.iter().any(|kept| kept.blocks.start == chapter.start);
        let without = self.chapters_with_text().iter().filter(|chapter| !has_file(chapter)).count();
        ChaptersKept { all: in_files.len() + without, in_files: in_files.len() }
    }

    /// The chapters kept in a file of their own, in their order.
    ///
    /// A chapter whose file has a name that cannot be used, or the name of a chapter before it,
    /// is left out: it is kept in the file of the document, so that no chapter is ever written
    /// over another.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    ///
    /// let source = "Before.\n\n::: {.chapter file=\"chapters/tank.md\"}\n# The tank\n\nLong.\n:::\n\n# The end\n";
    /// let document = decker_doc::format::read(source, &BTreeSet::new())?;
    /// let files = document.chapter_files();
    /// assert_eq!(files.len(), 1);
    /// assert_eq!((files[0].file, files[0].blocks.clone()), ("chapters/tank.md", 1..3));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn chapter_files(&self) -> Vec<ChapterFile<'_>> {
        let blocks = self.blocks();
        let mut taken = BTreeSet::new();
        let mut found = Vec::new();
        for chapter in self.chapters() {
            let Some(file) = chapter_heading(&blocks[chapter.start]).and_then(|heading| heading.file.as_deref()) else {
                continue;
            };
            let unread = is_unread(&blocks[chapter.clone()], file);
            let free = taken.insert(same_file_key(file));
            // A chapter that was not read is written as it was found, whatever its name: it
            // is never a file to write.
            if unread || free && is_chapter_file_name(file) {
                found.push(ChapterFile { file, blocks: chapter, unread });
            }
        }
        found
    }

    /// The file of the chapter a person names: by its file (`chapters/tank.md`), by the name of the file
    /// alone (`tank`), or by the label of its heading (`ch:tank`). `None` when no chapter in a file, or
    /// more than one, is named so.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    ///
    /// let source = "::: {.chapter file=\"chapters/tank.md\"}\n# The tank {#ch:one}\n\nLong.\n:::\n";
    /// let document = decker_doc::format::read(source, &BTreeSet::new())?;
    /// for name in ["chapters/tank.md", "tank", "Tank.md", "ch:one"] {
    ///     assert_eq!(document.chapter_file_named(name), Some("chapters/tank.md"));
    /// }
    /// assert_eq!(document.chapter_file_named("theory"), None);
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn chapter_file_named(&self, name: &str) -> Option<&str> {
        let named = |file: &str| same_file_key(file.trim_start_matches("./").trim_end_matches(ENDING));
        let wanted = named(&name.replace('\\', "/"));
        let files = self.chapter_files();
        let whole = files.iter().find(|one| named(one.file) == wanted);
        let label = || files.iter().find(|one| self.blocks()[one.blocks.start].attrs.label.as_deref() == Some(name));
        if let Some(found) = whole.or_else(label) {
            return Some(found.file);
        }
        let mut last = files.iter().filter(|one| named(one.file).rsplit('/').next() == Some(wanted.as_str()));
        last.next().filter(|_| last.next().is_none()).map(|one| one.file)
    }

    /// The chapters an export puts in files of their own, each with its name there, without an ending:
    /// `chapters/tank`. The names are those of the document, with a hyphen for what LaTeX reads as a
    /// command or cuts a name at, and a number when `taken` or another chapter has it. A chapter that
    /// was not read has nothing to export.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    ///
    /// let source = "::: {.chapter file=\"chapters/le 50%.md\"}\n# Half\n\nLong.\n:::\n";
    /// let document = decker_doc::format::read(source, &BTreeSet::new())?;
    /// assert_eq!(document.exported_chapters(&["main"]), [("chapters/le-50-".to_string(), 0..2)]);
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn exported_chapters(&self, taken: &[&str]) -> Vec<(String, Range<usize>)> {
        let mut taken: BTreeSet<String> = taken.iter().map(|name| same_file_key(name)).collect();
        let mut found = Vec::new();
        for chapter in self.chapter_files().into_iter().filter(|chapter| !chapter.unread) {
            let kept = |letter: char| if letter.is_alphanumeric() || "/._-".contains(letter) { letter } else { '-' };
            let plain: String = chapter.file.trim_end_matches(ENDING).nfc().map(kept).collect();
            let mut names =
                std::iter::once(plain.clone()).chain((2..).map(|number: usize| format!("{plain}-{number}")));
            let name = names.find(|name| taken.insert(same_file_key(name))).unwrap_or(plain);
            found.push((name, chapter.blocks));
        }
        found
    }

    /// The document with every chapter in the one file: for a format that has one file, and
    /// for blocks taken out of the document.
    #[must_use]
    pub fn in_one_file(&self) -> Document {
        let mut whole = self.clone();
        for kind in whole.kinds_mut() {
            if let BlockKind::Heading(heading) = kind {
                heading.file = None;
            }
        }
        whole
    }

    /// A name for the file of a chapter, from the label of its heading or else its title, that
    /// none of the names `taken` is: `chapters/tank.md`, else `chapters/tank-2.md`.
    pub(crate) fn chapter_file_name(&self, heading: &Block, taken: &BTreeSet<String>) -> String {
        let label = heading.attrs.label.as_deref().map(|label| label.split_once(':').map_or(label, |(_, own)| own));
        // `:` is in no name of file on Windows.
        let from_label = label.map(|label| folded(label).replace(':', "-"));
        let title = || heading.kind.text(&crate::Part::Body).map(|text| slug(&text.to_plain())).unwrap_or_default();
        let words = from_label.unwrap_or_else(title);
        let words = if words.is_empty() { "chapter" } else { &words };
        let plain = format!("{FOLDER}/{words}{ENDING}");
        let numbered = (2..).map(|number: usize| format!("{FOLDER}/{words}-{number}{ENDING}"));
        let mut names = std::iter::once(plain.clone()).chain(numbered);
        names.find(|name| !taken.contains(&same_file_key(name))).unwrap_or(plain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format;

    /// A document from its text.
    fn read(source: &str) -> Document {
        format::read(source, &BTreeSet::new()).expect("a document")
    }

    /// A division that keeps a chapter with this title in a file.
    fn kept(file: &str, title: &str) -> String {
        format!("::: {{.chapter file=\"{file}\"}}\n# {title}\n\nWords.\n:::\n\n")
    }

    /// The files of a document with the blocks of each.
    fn files(document: &Document) -> Vec<(&str, Range<usize>)> {
        document.chapter_files().into_iter().map(|one| (one.file, one.blocks)).collect()
    }

    #[test]
    fn names_that_leave_the_folder_or_fail_on_a_system_are_refused() {
        for good in ["tank.md", "chapters/tank.md", "a/b/c.md", "chapters/été 2.md"] {
            assert!(is_chapter_file_name(good), "{good}");
        }
        for bad in [
            "",
            ".md",
            "tank",
            "tank.txt",
            "../a.md",
            "a/../b.md",
            "a/./b.md",
            "/a.md",
            "a//b.md",
            "C:/a.md",
            "a\\b.md",
            "a\n.md",
            ".git/a.md",
            "a./b.md",
            "a /b.md",
            "a?.md",
            "document.md",
            "Document.MD",
            "Document.md",
        ] {
            assert!(!is_chapter_file_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn a_chapter_goes_to_the_next_one_and_leaves_the_closing_lists() {
        let source = format!(
            "Before.\n\n{}# In place\n\n{}Typed after.\n\n::: {{#refs}}\n:::\n\n::: {{.index}}\n:::\n",
            kept("chapters/a.md", "A"),
            kept("chapters/b.md", "B")
        );
        let document = read(&source);
        assert_eq!(files(&document), [("chapters/a.md", 1..3), ("chapters/b.md", 4..7)]);
        assert_eq!(document.chapters(), [1..3, 3..4, 4..7]);
        assert_eq!(document.blocks().len(), 9);
    }

    #[test]
    fn a_title_inside_a_quotation_starts_no_chapter() {
        let document = read(&format!("{}> Said.\n>\n> # Not a chapter\n\nAfter.\n", kept("a.md", "A")));
        assert_eq!(files(&document), [("a.md", 0..5)]);
    }

    #[test]
    fn two_chapters_never_have_one_file() {
        let document = read(&(kept("tank.md", "A") + &kept("Tank.md", "B") + &kept("../c.md", "C")));
        assert_eq!(files(&document), [("tank.md", 0..2)]);
    }

    #[test]
    fn a_name_comes_from_the_label_or_the_title_and_is_new() {
        let document = read("# The Énergie of a tank {#sec:energy:deep}\n\n# The Énergie of a tank\n\n# …\n");
        let taken = BTreeSet::from(["chapters/the-energie-of.md".to_string()]);
        let names: Vec<_> =
            document.blocks().iter().map(|heading| document.chapter_file_name(heading, &taken)).collect();
        assert_eq!(names, ["chapters/energy-deep.md", "chapters/the-energie-of-2.md", "chapters/chapter.md"]);
    }
}
