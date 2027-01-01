//! A text as inline Markdown: the form it has in `document.md`.
//!
//! The dialect is pandoc's, so that other tools read the file, with the conventions of
//! pandoc-crossref for cross-references.
//!
//! | In the text | Written |
//! |---|---|
//! | bold, italic, both | `**bold**`, `*italic*`, `***both***` |
//! | struck, raised, lowered | `~~struck~~`, `x^2^`, `H~2~O` |
//! | code | `` `code` `` |
//! | underlined, small capitals | `[text]{.underline}`, `[text]{.smallcaps}` |
//! | color, highlight | `[text]{color="#c00000"}`, `[text]{highlight="#ffff00"}` |
//! | a named character style | `[text]{style="Keyword"}` |
//! | a language | `[text]{lang=fr}` (`zxx` for no language) |
//! | a link | `[text](https://typst.app)` |
//! | a formula | `$a^2 + b^2$` (Typst's math syntax) |
//! | a note | `^[The text of the note.]` |
//! | a citation | `[@knuth1984]`, `[see @knuth1984, p. 3; @lamport1994]` |
//! | a citation in the sentence | `@knuth1984`, `@knuth1984 [p. 3]` |
//! | a citation without its author | `[-@knuth1984]` |
//! | a citation whose key looks like a label | `[[@eq:0]]{.cite}`, `[@eq:0]{.cite}` in the sentence |
//! | a cross-reference | `@fig:tank`; the number alone `-@fig:tank`; between parentheses `[@eq:a]{.parens}`; the page `[@fig:tank]{.page}` |
//! | an acronym | `@dns`; a given form `[@dns]{.short}`, `{.long}`, `{.plural}` |
//! | an index mark | `[]{.index entry="tide!spring"}` |
//! | a tracked change | `[text]{.insertion author="Ana" date="…"}`, `{.deletion …}` |
//! | the passage of a comment | `[text]{.comment id="3"}` |
//! | a line break | a backslash at the end of the line; `<br>` where all is on one line |
//!
//! A character that would be read as markup takes a backslash: `\*`, `\[`, `\$`, `\@`.
//!
//! # `@name` has three meanings
//!
//! A cross-reference, an acronym and a citation in the sentence are all written `@name`,
//! as pandoc and its filters do. The reader tells them apart with the [`Names`] of the
//! document: a label is a cross-reference, an acronym key is an acronym, anything else is
//! an entry of the bibliography. A name that starts as labels do (`fig:`, `eq:`…) is a cross-reference
//! even before the document has the label; an entry with such a key is cited in a span `{.cite}`.
//!
//! # Lines
//!
//! [`write()`] puts one sentence per line: versions of the file then differ sentence by
//! sentence, and two people who change different sentences of a paragraph do not conflict.
//! A line end reads back as a space. [`write_on_one_line`] is for headings, captions and
//! table cells.
//!
//! # What comes back different
//!
//! Reading what was written gives the same text, with these exceptions, none visible on
//! the page:
//!
//! - a space at the edge of bold, italic, struck, raised or lowered text is written
//!   outside the mark and comes back without it (Markdown does not read `**a **b`);
//! - a citation "in the sentence" of several entries, or with words before, comes back
//!   aside from the sentence (Markdown has no form for it);
//! - a formula loses the spaces at its ends, and an empty one becomes `""`.
//!
//! ```
//! use decker_text::markdown::{self, Names};
//! use decker_text::Text;
//!
//! let source = "Waves carry **energy**. They also carry *momentum*.";
//! let text = markdown::read(source, &Names::default());
//! assert_eq!(text.to_plain(), "Waves carry energy. They also carry momentum.");
//! // Written back, each sentence has its line.
//! assert_eq!(markdown::write(&text), "Waves carry **energy**.\nThey also carry *momentum*.");
//! assert_eq!(markdown::write_on_one_line(&text), source);
//! ```

mod atoms;
mod attrs;
mod brackets;
mod keys;
mod read;
mod write;

use std::collections::BTreeSet;

use crate::text::Text;

pub use attrs::Attrs;

/// The names of a document that `@name` can stand for, besides the entries of the
/// bibliography.
///
/// A `BTreeSet` is a set kept in order; it is used here, rather than the faster `HashSet`,
/// because its order is always the same, which keeps everything built from it stable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Names {
    /// The labels of the document: `@fig:tank` is a cross-reference when `fig:tank` is
    /// here.
    pub labels: BTreeSet<String>,
    /// The keys of the acronyms: `@dns` is an acronym when `dns` is here.
    pub acronyms: BTreeSet<String>,
}

/// Reads inline Markdown. Nothing is refused: what is not markup is kept as characters.
pub fn read(source: &str, names: &Names) -> Text {
    read::Reader::read(source, names)
}

/// Writes a text as inline Markdown, one sentence per line.
pub fn write(text: &Text) -> String {
    write::Writer::new(false).write(text)
}

/// Reads a text of several paragraphs, the notes of a slide: an empty line is between two of them, as in
/// [`write_paragraphs`].
///
/// ```
/// use decker_text::markdown::{self, Names};
///
/// let notes = markdown::read_paragraphs("Start with\nthe tank.\n\n*Pause.*\n", &Names::default());
/// assert_eq!(notes.to_plain(), "Start with the tank.\n\nPause.");
/// assert_eq!(markdown::write_paragraphs(&notes), "Start with the tank.\n\n*Pause.*");
/// ```
pub fn read_paragraphs(source: &str, names: &Names) -> Text {
    let mut text = Text::new();
    let mut paragraph: Vec<&str> = Vec::new();
    // An empty line more at the end, for the last paragraph.
    for line in source.lines().chain([""]) {
        if !line.trim().is_empty() {
            paragraph.push(line);
        } else if !paragraph.is_empty() {
            if !text.is_empty() {
                text.append(Text::plain("\n\n"));
            }
            text.append(read(&paragraph.join("\n"), names));
            paragraph.clear();
        }
    }
    text
}

/// Writes a text of several paragraphs, one sentence per line and an empty line between two paragraphs.
pub fn write_paragraphs(text: &Text) -> String {
    text.paragraphs().iter().map(write).collect::<Vec<_>>().join("\n\n")
}

/// Writes a text as inline Markdown on a single line, for the places where the file needs
/// one: headings, captions, table cells.
pub fn write_on_one_line(text: &Text) -> String {
    write::Writer::new(true).write(text)
}

/// A citation of `key` that another format was read into, `markdown`, so that it stays one when its key looks like
/// a label: see "`@name` has three meanings".
///
/// ```
/// use decker_text::markdown::surely_cited;
///
/// assert_eq!(surely_cited("[@knuth1984]".into(), "knuth1984"), "[@knuth1984]");
/// assert_eq!(surely_cited("[@eq:0]".into(), "eq:0"), "[[@eq:0]]{.cite}");
/// ```
pub fn surely_cited(markdown: String, key: &str) -> String {
    if crate::kind_of_label(key).is_some() {
        format!("[{markdown}]{{.cite}}")
    } else {
        markdown
    }
}

/// Where the bracket that closes a bracketed text is: `source` starts with `[`, and the
/// answer is the place, in bytes, of the `]` that matches it. Brackets in between count
/// in pairs, and those that are not markup are stepped over: after a backslash, in code,
/// in a formula, in a name in braces.
///
/// It is for the formats that put inline Markdown between brackets, such as the caption
/// of a picture, `![caption](file)`: it sees brackets exactly as [`read()`] does.
///
/// ```
/// use decker_text::markdown::closing_bracket;
///
/// assert_eq!(closing_bracket("[see [@knuth] and $]0,1[$](file.png)"), Some(25));
/// assert_eq!(closing_bracket("[never closed"), None);
/// ```
pub fn closing_bracket(source: &str) -> Option<usize> {
    let names = Names::default();
    let reader = read::Reader::new(source, &names);
    let close = reader.matching(0, reader.chars.len())?;
    // The reader counts in characters; the caller cuts a `str`, which counts in bytes.
    source.char_indices().nth(close).map(|(byte, _)| byte)
}

#[cfg(test)]
mod tests;
