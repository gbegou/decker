//! Blocks that hold others, written and read: theorems, quotations, paragraphs in a named
//! style; and the small blocks that are a line or a pair of `:::` lines.
//!
//! ```text
//! ::: {#thm:stokes .theorem name="Stokes"}
//! The first paragraph of the theorem.
//!
//! What continues it.
//! :::
//!
//! > A quotation.
//!
//! ::: {custom-style="Key point"}
//! A paragraph in a style of the layout.
//! :::
//!
//! ::: {.contents}
//! :::
//!
//! ::: {.chapter file="chapters/tank.md"}
//! :::
//! ```
//!
//! A `:::` block with nothing but a label, a placement or a tracked change gives these to
//! the block inside it, when that block has no place of its own to write them. One with `only=` gives its tags to all
//! the blocks inside it.

use decker_text::markdown::Attrs;
use decker_text::Text;

use crate::block::{BlockAttrs, BlockKind, Heading, Listing, Paragraph, Quote, Styled, Theorem};
use crate::chapter_files::unread_heading;

use super::blocks::{read_blocks, read_blocks_numbered, text_lines, Draft, Reader};
use super::lists::Numbers;
use super::scan::closing_colons;
use super::syntax::{only_in, only_of, read_common, read_unread, write_common, COMMON_CLASSES};
use super::{answer, figure};

/// The line that ends a page.
pub(super) const PAGE_BREAK: &str = "\\newpage";
/// The attribute that names the style of a paragraph, as pandoc does for Word.
const STYLE: &str = "custom-style";
/// The class of a theorem, and the attribute that says its kind when it is the author's own.
const THEOREM: &str = "theorem";
/// See [`THEOREM`].
const KIND: &str = "kind";
/// The identifier pandoc gives the block where the bibliography is printed.
const REFS: &str = "refs";
/// The class of a chapter kept in a file of its own.
const CHAPTER: &str = "chapter";
/// The attribute that names the file of a chapter.
const FILE: &str = "file";
/// An empty text, written so that it is still a paragraph.
pub(super) const NOTHING: &str = "[]{}";

/// The class of each list a document builds from itself.
const LISTINGS: [(Listing, &str); 9] = [
    (Listing::Contents, "contents"),
    (Listing::Figures, "figures"),
    (Listing::Tables, "tables"),
    (Listing::Codes, "listings"),
    (Listing::Index, "index"),
    (Listing::Symbols, "symbols"),
    (Listing::Acronyms, "acronyms"),
    (Listing::Bibliography, "bibliography"),
    (Listing::Credits, "credits"),
];

/// Lines between `::: {attributes}` and `:::`.
pub(super) fn fenced(attrs: &Attrs, lines: Vec<String>) -> Vec<String> {
    let mut all = vec![format!("::: {}", attrs.write())];
    all.extend(lines);
    all.push(String::from(":::"));
    all
}

/// The first paragraph of a block that holds others, then the lines of those others. An empty first
/// paragraph is still written when blocks follow, so that the first of them is not taken
/// for it.
fn body(text: &Text, inner: Vec<String>) -> Vec<String> {
    let mut lines = text_lines(text);
    if inner.is_empty() {
        return lines;
    }
    if lines.is_empty() {
        lines.push(NOTHING.to_string());
    }
    lines.push(String::new());
    lines.extend(inner);
    lines
}

/// Writes a theorem.
pub(super) fn write_theorem(theorem: &Theorem, block: &BlockAttrs, inner: Vec<String>) -> Vec<String> {
    let mut attrs = Attrs::default();
    // A kind of the author's own says that it is one: a class alone would be taken for a slip.
    let is_class = theorem.undeclared || Theorem::KINDS.contains(&theorem.kind.as_str());
    attrs.class(if is_class { &theorem.kind } else { THEOREM });
    write_common(block, &mut attrs);
    if !is_class {
        attrs.pair(KIND, &theorem.kind);
    }
    if !theorem.name.is_empty() {
        attrs.pair("name", &theorem.name);
    }
    fenced(&attrs, body(&theorem.text, inner))
}

/// Writes a paragraph in a named style.
pub(super) fn write_styled(styled: &Styled, block: &BlockAttrs, inner: Vec<String>) -> Vec<String> {
    let mut attrs = Attrs::default();
    write_common(block, &mut attrs);
    attrs.pair(STYLE, &styled.style);
    fenced(&attrs, body(&styled.text, inner))
}

/// Writes a quotation: each line after `>`.
pub(super) fn write_quote(quote: &Quote, inner: Vec<String>) -> Vec<String> {
    let mut lines = body(&quote.text, inner);
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines.iter().map(|line| format!("> {line}").trim_end().to_string()).collect()
}

/// Writes a list the document builds from itself: an empty `:::` block of its class. The
/// bibliography with no label is `::: {#refs}`, as pandoc has it.
pub(super) fn write_listing(listing: Listing, block: &BlockAttrs) -> Vec<String> {
    let mut attrs = Attrs::default();
    write_common(block, &mut attrs);
    if listing == Listing::Bibliography && attrs.is_empty() {
        attrs.id = Some(REFS.to_string());
    } else if let Some((_, class)) = LISTINGS.iter().find(|(own, _)| *own == listing) {
        attrs.classes.insert(0, (*class).to_string());
    }
    fenced(&attrs, Vec::new())
}

/// Reads the quotation that starts at line `at`, and gives the line after it.
pub(super) fn read_quote(reader: &Reader, lines: &[&str], at: usize, drafts: &mut Vec<Draft>) -> usize {
    let count = lines[at..].iter().take_while(|line| line.starts_with('>')).count();
    // Each line without its `>` and the space after it.
    let inside: Vec<&str> =
        lines[at..at + count].iter().map(|line| line[1..].strip_prefix(' ').unwrap_or(&line[1..])).collect();
    let (text, inner) = read_body(reader, &inside);
    drafts.push((BlockAttrs::default(), BlockKind::Quote(Quote { text })));
    drafts.extend(inner);
    at + count
}

/// Reads the inside of a block that holds others: its first paragraph is the block's own
/// text, the rest continues it.
fn read_body(reader: &Reader, inside: &[&str]) -> (Text, Vec<Draft>) {
    let mut inner = read_blocks(&reader.inside(), inside, true);
    let plain = BlockAttrs { continues: true, ..BlockAttrs::default() };
    match inner.first() {
        Some((attrs, BlockKind::Paragraph(_))) if *attrs == plain => {
            let (_, kind) = inner.remove(0);
            // The pattern above has checked that this is a paragraph.
            let BlockKind::Paragraph(Paragraph { text }) = kind else { return (Text::new(), inner) };
            (text, inner)
        }
        _ => (Text::new(), inner),
    }
}

/// Writes a chapter kept in a file of its own: what it holds, or nothing where only the
/// name of its file is wanted.
pub(super) fn write_chapter(file: &str, lines: Vec<String>) -> Vec<String> {
    let mut attrs = Attrs::default();
    attrs.class(CHAPTER);
    attrs.pair(FILE, file);
    fenced(&attrs, lines)
}

/// The file of the chapter a line opens, when it opens one: `::: {.chapter file="tank.md"}`.
pub(super) fn chapter_file(line: &str) -> Option<String> {
    let inside = line.trim_end().strip_prefix(":::")?.trim_start_matches(':').trim();
    let attrs = Attrs::parse(inside.strip_prefix('{')?.strip_suffix('}')?);
    file_of(&attrs).map(str::to_string)
}

/// The file attributes give to a chapter, when they are those of one.
fn file_of(attrs: &Attrs) -> Option<&str> {
    attrs.get(FILE).filter(|_| attrs.has(CHAPTER))
}

/// Reads a chapter kept in a file: the file goes to its heading. One without a title gets an
/// empty one, so that what it holds stays in its file. One that is empty was not read.
fn read_chapter(reader: &Reader, inside: &[&str], file: &str, drafts: &mut Vec<Draft>) {
    let mut chapter = read_blocks(&reader.inside(), inside, false);
    if chapter.is_empty() {
        drafts.push((BlockAttrs::default(), BlockKind::Heading(unread_heading(file))));
        return;
    }
    if !matches!(chapter.first(), Some((_, BlockKind::Heading(heading))) if heading.level == 1) {
        chapter.insert(0, (BlockAttrs::default(), BlockKind::Heading(Heading::default())));
    }
    if let Some((_, BlockKind::Heading(heading))) = chapter.first_mut() {
        heading.file = Some(file.to_string());
    }
    drafts.extend(chapter);
}

/// Reads the `:::` block that starts at line `at`, and gives the line after it.
pub(super) fn read_fenced(
    reader: &Reader,
    lines: &[&str],
    at: usize,
    numbers: &mut Numbers,
    drafts: &mut Vec<Draft>,
) -> usize {
    let attrs = Attrs::parse(lines[at].trim().trim_matches(':').trim().trim_start_matches('{').trim_end_matches('}'));
    // Without its closing line, the block goes to the end.
    let close = closing_colons(lines, at).unwrap_or(lines.len());
    let inside = &lines[(at + 1).min(close)..close];
    let next = (close + 1).min(lines.len());
    let mut block = BlockAttrs::default();
    // A class with a brace in it (`:::} a`) is a slip: it could not be written back.
    let named = |class: &&String| !COMMON_CLASSES.contains(&class.as_str()) && !class.contains(['{', '}']);
    let kind_class = attrs.classes.iter().find(named);
    let kind = kind_class.map(String::as_str).unwrap_or_default();
    // `kind=` says something of a theorem only: on another block, decker does not know it.
    let of_theorem = if kind == THEOREM { KIND } else { STYLE };
    read_common(&attrs, &[kind, STYLE, "name", of_theorem], &mut block);
    if let Some(file) = file_of(&attrs) {
        if reader.depth == 0 {
            let start = drafts.len();
            read_chapter(reader, inside, file, drafts);
            let only = only_of(&attrs);
            drafts[start..].iter_mut().filter(|(own, _)| own.depth() == 0).for_each(|(own, _)| only_in(&only, own));
            // What the line says and decker does not know goes on the title.
            if let Some((title, _)) = drafts.get_mut(start) {
                read_unread(&attrs, &[CHAPTER, FILE], title);
            }
        } else {
            // A chapter in a chapter, or in a theorem, is what it holds: files do not nest.
            read_wrapper(reader, inside, &Attrs::default(), numbers, drafts);
        }
    } else if let Some(style) = attrs.get(STYLE) {
        let (text, inner) = read_body(reader, inside);
        drafts.push((block, BlockKind::Styled(Styled { style: style.to_string(), text })));
        drafts.extend(inner);
    } else if let Some(listing) = listing_of(&attrs, kind_class) {
        if attrs.id.as_deref() == Some(REFS) {
            block.label = None;
        }
        drafts.push((block, BlockKind::Listing(listing)));
    } else if let Some(space) = answer::read(&attrs, kind_class, inside) {
        drafts.push(space);
    } else if kind_class.is_some_and(|class| class == figure::PANELS) {
        drafts.push(figure::read_panels(reader, &attrs, inside));
    } else if let Some(kind) = kind_class {
        let (text, inner) = read_body(reader, inside);
        let name = attrs.get("name").unwrap_or_default().to_string();
        let own = attrs.get(KIND).filter(|own| kind == THEOREM && !own.is_empty());
        let undeclared = own.is_none() && !Theorem::KINDS.contains(&kind.as_str());
        let kind = own.map_or_else(|| kind.clone(), String::from);
        drafts.push((block, BlockKind::Theorem(Theorem { kind, undeclared, name, text })));
        drafts.extend(inner);
    } else {
        read_wrapper(reader, inside, &attrs, numbers, drafts);
    }
    next
}

/// The list a `:::` block stands for, if it is one.
fn listing_of(attrs: &Attrs, kind_class: Option<&String>) -> Option<Listing> {
    let by_class =
        LISTINGS.iter().find(|(_, class)| kind_class.is_some_and(|own| own == class)).map(|(listing, _)| *listing);
    by_class.or((attrs.id.as_deref() == Some(REFS) && kind_class.is_none()).then_some(Listing::Bibliography))
}

/// Reads a `:::` block that only carries attributes: they go to the first block inside.
fn read_wrapper(reader: &Reader, inside: &[&str], attrs: &Attrs, numbers: &mut Numbers, drafts: &mut Vec<Draft>) {
    // The numbering of a list goes on through the wrapper of one of its items.
    let mut inner = read_blocks_numbered(&reader.inside(), inside, false, numbers);
    // The tags are for all there is inside, the rest for the first block.
    let (only, depth) = (only_of(attrs), inner.iter().map(|(own, _)| own.depth()).min());
    let others = inner.iter_mut().skip(1).filter(|(own, _)| Some(own.depth()) == depth);
    others.for_each(|(own, _)| only_in(&only, own));
    if let Some((block, _)) = inner.first_mut() {
        read_common(attrs, &[], block);
    }
    drafts.extend(inner);
}
