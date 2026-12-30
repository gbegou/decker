//! The file of a presentation, `presentation.toml`: written and read.
//!
//! A presentation is a folder, as a document is: `presentation.toml`, its pictures and
//! videos, its bibliography (`.bib`), its notations (`notations.toml`). A drawing inside a
//! document is such a folder with one slide.
//!
//! The file is TOML, which a person can read and which compares line by line between two
//! versions. Texts are inline Markdown, as in `document.md` (see
//! [`decker_text::markdown`]); colors are `#rrggbb`, or the name of a
//! color of the theme (`accent`, see [`decker_text::Role`]); rectangles are
//! `[x, y, width, height]` in points (in fractions of the group, inside a group). What is
//! empty, false or usual is not written.
//!
//! ```toml
//! title = "Why the sea rises"
//! width = 960.0
//! height = 540.0
//!
//! [[themes]]
//! name = "Ocean"
//! background = "#f4f8fb"
//!
//! [[themes.placeholders]]
//! name = "title"
//! rect = [57.6, 27.0, 844.8, 81.0]
//! size = 40.0
//! bold = true
//!
//! [[layouts]]
//! name = "Title and content"
//! theme = "Ocean"
//!
//! [[slides]]
//! layout = "Title and content"
//! section = "Tides"
//! notes = "Start with the photograph.\nAsk who has seen a bore."
//!
//! [[slides.elements]]
//! type = "text"
//! rect = [57.6, 27.0, 844.8, 81.0]
//! placeholder = "title"
//!
//! [[slides.elements.paragraphs]]
//! text = "The moon *pulls*"
//! ```
//!
//! | Table | Holds |
//! |---|---|
//! | `format`, the first line | the number of the format, when the first decker cannot read the file |
//! | the top | the title block (as in `document.md`), `width`, `height`, `preamble`, `citation_style`, `slide_numbers` |
//! | `[editions.short]` | an edition of its own, as in `document.md` |
//! | `[[authors]]` | the authors |
//! | `[[themes]]`, `[[layouts]]` | the themes and layouts, with their `placeholders` and `elements` |
//! | `[[slides]]` | the slides: `layout`, `section`, `subsection`, `background`, `transition`, `only`, `notes` |
//! | `[[comments]]`, `[[proposals]]` | what there is to review (see `review.rs`) |
//! | `[[….elements]]` | an element: its `type`, `rect`, `rotation`, `name`, `steps`, `reveal`, and the fields of its kind |
//!
//! The fields of each kind of element are listed in `records.rs` (`ElementRecord`); the
//! `type` is `text`, `picture`, `video`, `shape`, `table`, `formula`, `typst`, `outline`,
//! `references`, `credits`, `symbols` or `group`.
//!
//! # What comes back different
//!
//! Reading what was written gives the same presentation, apart from the ids of slides and
//! elements (they are not saved: they live as long as the presentation is open) and from
//! these cases:
//!
//! - what [`decker_text::markdown`] lists for texts, and the spaces at both ends of a
//!   text;
//! - the label of a picture ([`decker_doc::Picture::label`]), which slides do not use;
//! - a row of a table with fewer cells than the table has columns is filled with empty
//!   cells, and a table has a column for each cell of its longest row, said or not;
//! - two themes or two layouts of one name: the last one is kept.
//!
//! # What cannot be used
//!
//! A number no slide can be made with (`width = 0`, letters of size 0, `nan`) does not stop the file from being
//! read: decker uses another and says so, in [`Presentation::put_right`] (see `limits.rs`). A file that says no
//! `width` or `height` has 16:9 slides, and an element with no `rect` is where its placeholder is, else where a
//! new one is put.
//!
//! # What is not known
//!
//! A field decker does not know, misspelled or of another program, is kept where it is (the `unread` of a slide, of an
//! element, of a paragraph…) and written again (see `unread.rs`); Problems names it. The fields an assistant or a
//! script gives one by one are refused instead: who gives them can give others.
//!
//! # Old files
//!
//! The files of earlier months are read: a key that was replaced (`hidden`) keeps a field in
//! `records.rs` that is read and never written. The `deck.json` files of the first decker, whose
//! model was another, are not.

mod fields;
mod limits;
mod places;
mod read;
mod records;
mod review;
mod unread;
mod write;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_unread;

use std::collections::BTreeSet;
use std::ops::Range;

use decker_text::markdown::Names;

use crate::element::ElementId;
use crate::presentation::Presentation;
use crate::slide::SlideId;

pub use fields::{
    changed_design, changed_element, changed_head, changed_slide, design_fields, element_fields, element_schema,
    file_schema, head_fields, new_element, new_slide, slide_fields, slide_schema, Design,
};
pub(crate) use fields::{design_of, head_of};
pub(crate) use limits::SIDE;

/// The name of the file of a presentation, in its folder.
pub const FILE_NAME: &str = "presentation.toml";

/// The highest number of the format this version reads: that of a presentation with editions, or with a slide that is
/// not in all of them (`format = 7`, the first line). One without says 6 when it has a list of its symbols, 5 when it has a dashed line, a paragraph with a spacing of its own, or a handout
/// with its own numbers, 4 when it has a gradient, a numbered list or a list whose levels have their own look, 3 when it has colors of its
/// theme, else no number, so that every decker that can reads it. A `.dks` file says the same number (see `decker-container`); a folder has only this line.
pub const FORMAT: u32 = 7;

/// Why a file could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// The file is not valid TOML, or has a value that is not what its field takes, with where and
    /// why.
    #[error("the presentation cannot be read: {0}")]
    Read(#[from] toml::de::Error),
    /// The file was written by a newer decker than this one.
    #[error(
        "the presentation was saved by a newer version of decker (format {0}). Update decker, then open it again."
    )]
    TooNew(u32),
    /// The file could not be written.
    #[error("the presentation cannot be written: {0}")]
    Write(#[from] toml::ser::Error),
    /// A color is neither `#rrggbb` nor the name of a color of the theme.
    #[error(
        "the color {0:?} cannot be read: write #rrggbb, or text, background, accent, quiet, color1 to color5 for a \
         color of the theme (accent+40 is 40 % lighter, accent-25 is 25 % darker), or two of them for a gradient (accent to #ffffff \
         at 90 goes down)"
    )]
    Color(String),
    /// A color a theme or a layout gives is not `#rrggbb`: it cannot be another of the theme's.
    #[error(
        "the color {0:?} of a theme or a layout cannot be read: it is written #rrggbb (a background also as a \
         gradient: #1f4e8c to #ffffff at 90)"
    )]
    ThemeColor(String),
    /// An element has a `type` decker does not know.
    #[error("an element has the type {0:?}, which decker does not know")]
    Kind(String),
    /// A picture has a `mask` decker does not know.
    #[error("a picture has the mask {0:?}; it can be \"ellipse\", \"rounded\" or \"path\"")]
    Mask(String),
    /// Fields given one by one (see `fields.rs`) hold one decker does not know, or a value
    /// of the wrong sort.
    #[error("{0}")]
    Fields(String),
}

/// Writes a presentation as the text of its file.
///
/// # Errors
///
/// [`FormatError::Write`] if TOML cannot hold a value, which happens only for a number
/// that is not a number (`NaN`) or an infinite one.
pub fn write(presentation: &Presentation) -> Result<String, FormatError> {
    Ok(toml::to_string(&write::file(presentation))?)
}

/// A slide, or an element of it, and its place in the text of the file, in bytes.
pub type Place = (SlideId, Option<ElementId>, Range<usize>);

/// Writes a presentation as [`write()`] does, and gives the place of each slide, followed by those
/// of its elements: what a view of the source needs to show what is selected on the canvas.
///
/// # Errors
///
/// As [`write()`].
pub fn write_placed(presentation: &Presentation) -> Result<(String, Vec<Place>), FormatError> {
    let text = write(presentation)?;
    let places = places::places(presentation, &text);
    Ok((text, places))
}

/// Whether the comments and proposals of two presentations would be written the same.
pub(crate) fn same_review(one: &Presentation, other: &Presentation) -> bool {
    review::comments(one) == review::comments(other) && review::proposals(one) == review::proposals(other)
}

/// Reads a presentation from the text of its file.
///
/// `acronyms` are the keys of the acronyms of the presentation's `notations.toml`: they
/// tell `@dns` the acronym from `@dns` the work cited.
///
/// ```
/// use std::collections::BTreeSet;
/// use decker_slides::{format, Container, ElementAttrs, ElementKind, Presentation, SlideAttrs, TextBody, TextBox};
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs { section: Some("Tides".into()), ..SlideAttrs::default() });
/// let text = ElementKind::Text(TextBox { body: TextBody::plain(&["The moon pulls"]), ..TextBox::default() });
/// presentation.push_element(&Container::Slide(slide), ElementAttrs::default(), text);
///
/// let written = format::write(&presentation)?;
/// assert!(written.contains("section = \"Tides\""));
/// assert_eq!(format::read(&written, &BTreeSet::new())?, presentation);
/// # Ok::<(), decker_slides::format::FormatError>(())
/// ```
///
/// # Errors
///
/// A [`FormatError`] when the file is not valid TOML, or has a value that cannot be read (a color, the type of an element).
pub fn read(source: &str, acronyms: &BTreeSet<String>) -> Result<Presentation, FormatError> {
    let read = toml::Deserializer::parse(source).and_then(unread::read::<records::FileRecord, _>);
    let (mut record, ways) = read.map_err(|error| {
        // A newer file may have values this version cannot read: say that, not which.
        too_new(source).map_or(FormatError::Read(error), FormatError::TooNew)
    })?;
    if let Some(number) = record.format.filter(|number| *number > FORMAT) {
        return Err(FormatError::TooNew(number));
    }
    if !ways.is_empty() {
        let all = toml::Value::Table(source.parse()?);
        for way in ways {
            let value = way.iter().try_fold(&all, |value, name| match value {
                toml::Value::Array(list) => list.get(name.parse::<usize>().ok()?),
                value => value.get(name),
            });
            if let Some(value) = value.cloned() {
                unread::keep(&mut record, &way, value);
            }
        }
    }
    // Slides have no labels to refer to: `@name` is an acronym or a citation.
    let names = Names { labels: BTreeSet::new(), acronyms: acronyms.clone() };
    let reader = read::Reader::new(&names, Presentation::new());
    reader.file(record)
}

/// The number of the format a file says, when it is higher than the one this version reads.
fn too_new(source: &str) -> Option<u32> {
    let table: toml::Table = source.parse().ok()?;
    let number = u32::try_from(table.get("format")?.as_integer()?).ok()?;
    (number > FORMAT).then_some(number)
}
