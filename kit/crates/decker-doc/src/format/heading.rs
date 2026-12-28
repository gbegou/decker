//! Headings, written and read: `## Title {#sec:name}`.
//!
//! A heading is always one line, with its attributes at the end. The file a chapter is kept in is
//! not said here but around the chapter (see `containers.rs`).

use decker_text::markdown::{self, Attrs};

use crate::block::{BlockAttrs, BlockKind, Heading};

use super::blocks::{Draft, Reader};
use super::syntax::{join_attrs, read_common, split_attrs, write_common};

/// The deepest level Markdown has a sign for.
const DEEPEST: u8 = 6;

/// Writes a heading: `## Title {#sec:name .unnumbered .appendix section-lang="fr"}`.
pub(super) fn write_heading(heading: &Heading, block: &BlockAttrs) -> Vec<String> {
    let mut attrs = Attrs::default();
    write_common(block, &mut attrs);
    if !heading.numbered {
        attrs.class("unnumbered");
    }
    if heading.appendix {
        attrs.class("appendix");
    }
    if let Some(tag) = &heading.section_language {
        attrs.pair("section-lang", tag);
    }
    let signs = "#".repeat(usize::from(heading.level.clamp(1, DEEPEST)));
    let title = markdown::write_on_one_line(&heading.text);
    vec![join_attrs(&format!("{signs} {title}"), &attrs).trim_end().to_string()]
}

/// Whether a line is a heading: one to six `#`, then a space or the end.
pub(super) fn starts_heading(line: &str) -> bool {
    let signs = line.chars().take_while(|c| *c == '#').count();
    (1..=usize::from(DEEPEST)).contains(&signs) && matches!(line[signs..].chars().next(), Some(' ') | None)
}

/// Reads a heading from its line.
pub(super) fn read_heading(reader: &Reader, line: &str) -> Draft {
    let signs = line.chars().take_while(|c| *c == '#').count();
    let (title, attrs) = split_attrs(&line[signs..]);
    let attrs = attrs.unwrap_or_default();
    let mut block = BlockAttrs::default();
    read_common(&attrs, &["unnumbered", "-", "appendix", "section-lang"], &mut block);
    let heading = Heading {
        // At most six signs were counted, so the number fits.
        level: u8::try_from(signs).unwrap_or(DEEPEST),
        text: reader.text(title),
        // `{-}` is pandoc's short form of `{.unnumbered}`.
        numbered: !(attrs.has("unnumbered") || attrs.has("-")),
        appendix: attrs.has("appendix"),
        // It is said by what is around the chapter: see `containers.rs`.
        file: None,
        section_language: attrs.get("section-lang").map(str::to_string),
    };
    (block, BlockKind::Heading(heading))
}
