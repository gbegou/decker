//! Pieces of syntax shared by the block kinds: attributes at the end of a line, the
//! attributes any block may carry.
//!
//! They are here once so that each kind writes them in the same way and reads what it wrote: each
//! `write_…` or `join_…` has beside it the `read_…` or `split_…` that undoes it.

use decker_layout::FloatPlace;
use decker_text::markdown::{self, Attrs};
use decker_text::{Change, Revision, Text};

use crate::block::BlockAttrs;

/// Cuts a line into its text and the attributes written at its end, `text {#label .class}`.
/// Attributes are the last `{…}` of the line, at its start or after a space; a line
/// without them gives `None`.
pub(super) fn split_attrs(line: &str) -> (&str, Option<Attrs>) {
    let trimmed = line.trim_end();
    if !trimmed.ends_with('}') {
        return (trimmed, None);
    }
    // The brace that opens the last group: the last `{` at the start or after a space.
    let mut opens = trimmed.char_indices().filter(|(at, c)| *c == '{' && (*at == 0 || trimmed[..*at].ends_with(' ')));
    match opens.next_back() {
        Some((at, _)) => (trimmed[..at].trim_end(), Some(Attrs::parse(&trimmed[at + 1..trimmed.len() - 1]))),
        None => (trimmed, None),
    }
}

/// Joins a text and attributes on one line. Empty attributes are left out, unless the text
/// itself ends with a brace, which would be read as attributes: an empty `{}` then follows
/// it.
pub(super) fn join_attrs(text: &str, attrs: &Attrs) -> String {
    if !attrs.is_empty() {
        format!("{text} {}", attrs.write()).trim_start().to_string()
    } else if text.ends_with('}') {
        format!("{text} {{}}")
    } else {
        text.to_string()
    }
}

/// Adds to attributes what any block may carry: its label, its placement, its language,
/// its tracked change.
pub(super) fn write_common(block: &BlockAttrs, attrs: &mut Attrs) {
    attrs.id = block.label.clone();
    for (on, class) in [(block.landscape, "landscape"), (block.wide, "wide")] {
        if on {
            attrs.class(class);
        }
    }
    if let Some(place) = block.place {
        attrs.pair("place", place.word());
    }
    if let Some(tag) = &block.language {
        attrs.pair("lang", tag);
    }
    if !block.only.is_empty() {
        attrs.pair(ONLY, &block.only.join(" "));
    }
    if let Some(revision) = &block.revision {
        attrs.class(match revision.change {
            Change::Inserted => "insertion",
            Change::Deleted => "deletion",
        });
        if !revision.author.is_empty() {
            attrs.pair("author", &revision.author);
        }
        if !revision.date.is_empty() {
            attrs.pair("date", &revision.date);
        }
    }
    if let Some(unread) = &block.unread {
        attrs.add(unread);
    }
}

/// Reads from attributes what any block may carry, into the attributes of a block. What
/// the block already has stays unless the attributes say otherwise, so that a block inside
/// a wrapper keeps its own.
///
/// `own` are the other classes and names this kind of block reads: what is in neither is kept as it is written.
pub(super) fn read_common(attrs: &Attrs, own: &[&str], block: &mut BlockAttrs) {
    read_unread(attrs, own, block);
    if attrs.id.is_some() {
        block.label = attrs.id.clone();
    }
    block.landscape |= attrs.has("landscape");
    block.wide |= attrs.has("wide");
    if let Some(place) = attrs.get("place").and_then(FloatPlace::of_word) {
        block.place = Some(place);
    }
    if let Some(tag) = attrs.get("lang") {
        block.language = Some(tag.to_string());
    }
    only_in(&only_of(attrs), block);
    let change = if attrs.has("insertion") {
        Some(Change::Inserted)
    } else if attrs.has("deletion") {
        Some(Change::Deleted)
    } else {
        None
    };
    if let Some(change) = change {
        let value = |name: &str| attrs.get(name).unwrap_or_default().to_string();
        block.revision = Some(Revision { change, author: value("author"), date: value("date") });
    }
}

/// Keeps the attributes that nothing here reads.
pub(super) fn read_unread(attrs: &Attrs, own: &[&str], block: &mut BlockAttrs) {
    let known = [own, &COMMON_CLASSES, &COMMON_NAMES].concat();
    let mut attrs = attrs.clone();
    // A class with a brace in it is a slip, and could not be written back.
    attrs.classes.retain(|class| !class.contains(['{', '}']));
    // A place decker does not know is kept as it is written.
    let is_place = |word: &str| FloatPlace::of_word(word).is_some();
    let known: Vec<&str> =
        known.into_iter().filter(|name| *name != "place" || attrs.get("place").is_none_or(is_place)).collect();
    if let Some(others) = attrs.others(&known) {
        let mut all = Attrs::parse(block.unread.as_deref().unwrap_or_default());
        all.add(&others);
        block.unread = Some(all.inside());
    }
}

/// The names [`write_common`] writes.
const COMMON_NAMES: [&str; 5] = ["place", "lang", ONLY, "author", "date"];

/// The attribute with the tags of the editions a block is in.
pub(super) const ONLY: &str = "only";

/// The tags that attributes give, each once.
pub(super) fn only_of(attrs: &Attrs) -> Vec<String> {
    crate::tags_in([attrs.get(ONLY).unwrap_or_default()])
}

/// Gives a block the tags of what it is in. One with tags of its own is where both are: when no edition can have both,
/// it takes a tag that none shows, since it must not be printed where the outer ones forbid it.
pub(super) fn only_in(outer: &[String], block: &mut BlockAttrs) {
    if outer.is_empty() {
        return;
    }
    if block.only.is_empty() {
        block.only = outer.to_vec();
    } else if !block.only.iter().any(|tag| outer.contains(tag)) {
        block.only = vec![format!("{}+{}", outer.join("+"), block.only.join("+"))];
    } else {
        block.only.retain(|tag| outer.contains(tag));
    }
}

/// The classes [`write_common`] writes: a `:::` block with only these is a wrapper that
/// gives attributes to the block inside it.
pub(super) const COMMON_CLASSES: [&str; 4] = ["landscape", "wide", "insertion", "deletion"];

/// Whether a block has none of the common attributes (whether it continues the block
/// before is not one of them: it is written by where the block stands).
pub(super) fn is_plain(block: &BlockAttrs) -> bool {
    // Compared whole, so that a field added to `BlockAttrs` is not forgotten here.
    *block == BlockAttrs { continues: block.continues, deeper: block.deeper, ..BlockAttrs::default() }
}

/// Puts spaces before each line that is not empty.
pub(super) fn indent(lines: Vec<String>, spaces: usize) -> Vec<String> {
    let pad = " ".repeat(spaces);
    lines.into_iter().map(|line| if line.is_empty() { line } else { format!("{pad}{line}") }).collect()
}

/// A share of the width of the text as a percentage, `60%`, with what is needed of
/// decimals and no more.
pub(super) fn write_percent(share: f64) -> String {
    // Rounded to a hundredth of a percent, then printed without trailing zeros.
    let percent = (share * 10000.0).round() / 100.0;
    format!("{percent}%")
}

/// Reads a percentage, `60%`, as a share from 0 to 1.
pub(super) fn read_percent(text: &str) -> Option<f64> {
    let percent: f64 = text.trim().strip_suffix('%')?.trim().parse().ok()?;
    Some(percent / 100.0)
}

/// The caption other kinds write under a block, with the block's attributes at its end:
/// `: Caption {#tab:name}`. `None` when there is neither caption nor attribute.
pub(super) fn caption_line(caption: &Text, attrs: &Attrs) -> Option<String> {
    if caption.is_empty() && attrs.is_empty() {
        return None;
    }
    let text = format!(": {}", markdown::write_on_one_line(caption));
    Some(join_attrs(text.trim_end(), attrs))
}

/// Reads the caption line that follows a block, after empty lines: gives the caption, the
/// attributes and the line after it. `None` when what follows is not a caption.
pub(super) fn read_caption<'a>(lines: &[&'a str], at: usize) -> Option<(&'a str, Attrs, usize)> {
    let at = at.min(lines.len());
    let line_at = at + lines[at..].iter().take_while(|line| line.trim().is_empty()).count();
    let line = lines.get(line_at)?.trim();
    // A caption starts with a colon; three of them start another block.
    let rest = line.strip_prefix(':').filter(|rest| !rest.starts_with(':'))?;
    let (caption, attrs) = split_attrs(rest);
    Some((caption.trim(), attrs.unwrap_or_default(), line_at + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_are_the_last_braces_after_a_space() {
        let (text, attrs) = split_attrs("Title {a} {#sec:x .appendix}  ");
        assert_eq!(text, "Title {a}");
        assert_eq!(attrs.unwrap().id.as_deref(), Some("sec:x"));
        assert_eq!(split_attrs("f{x}").1, None, "braces inside a word are text");
        assert_eq!(split_attrs("Title"), ("Title", None));
        assert!(split_attrs("{.contents}").1.unwrap().has("contents"));
    }

    #[test]
    fn a_text_that_ends_with_a_brace_is_kept_apart_from_attributes() {
        let none = Attrs::default();
        assert_eq!(join_attrs("Set {a}", &none), "Set {a} {}");
        let (text, attrs) = split_attrs("Set {a} {}");
        assert_eq!((text, attrs.unwrap().is_empty()), ("Set {a}", true));
        assert_eq!(join_attrs("Title", &none), "Title");
    }

    #[test]
    fn common_attributes_are_written_and_read() {
        let block = BlockAttrs {
            label: Some("tab:runs".into()),
            landscape: true,
            revision: Some(Revision { change: Change::Deleted, author: "Ana".into(), date: String::new() }),
            ..BlockAttrs::default()
        };
        let mut attrs = Attrs::default();
        write_common(&block, &mut attrs);
        assert_eq!(attrs.write(), r#"{#tab:runs .landscape .deletion author="Ana"}"#);
        let mut read = BlockAttrs::default();
        read_common(&attrs, &[], &mut read);
        assert_eq!(read, block);
    }

    #[test]
    fn what_is_not_known_is_kept_with_what_is() {
        let mut read = BlockAttrs::default();
        let attrs = Attrs::parse(r#"#tab:runs .wide .boxed .appendix lang="fr" level="3""#);
        read_common(&attrs, &["appendix"], &mut read);
        assert_eq!(read.unread.as_deref(), Some(r#".boxed level="3""#));
        let mut written = Attrs::default();
        write_common(&read, &mut written);
        assert_eq!(written.write(), r#"{#tab:runs .wide .boxed lang="fr" level="3"}"#);
    }

    #[test]
    fn percentages() {
        assert_eq!(write_percent(0.6), "60%");
        assert_eq!(write_percent(1.0 / 3.0), "33.33%");
        assert_eq!(read_percent("60%"), Some(0.6));
        assert_eq!(read_percent("wide"), None);
    }
}
