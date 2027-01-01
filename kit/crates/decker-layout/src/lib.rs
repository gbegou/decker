//! Layouts: how a document looks on the page.
//!
//! A [`Layout`] is a set of grouped options (page, text, headings, numbering, running
//! heads…). It starts from a named base ([`bases()`]: "A4 article", "JFM"…) and a document
//! saves only what differs from that base ([`Layout::to_table`]).
//!
//! [`resolve()`] works out, once, everything the outputs need (the block of text, the
//! numbering patterns, the running heads, the words of the language); Typst, LaTeX and
//! Word then only print the [`ResolvedLayout`].
//!
//! This crate knows nothing of documents: what resolving needs of one, its language, is
//! passed in.
//!
//! ```
//! use decker_layout::{newest_base, resolve, Layout, Length};
//!
//! // Start from a base, change an option.
//! let mut layout: Layout = newest_base("Two-column article").expect("decker has this base").clone();
//! layout.text.size = Length::points_of(9.0);
//!
//! // What is saved is the change.
//! let saved = layout.to_table()?;
//! assert_eq!(saved["text"]["size"].as_str(), Some("9pt"));
//!
//! // What is printed is worked out from it.
//! let resolved = resolve(&layout, "en");
//! assert_eq!(resolved.page.columns, 2);
//! assert_eq!(resolved.caption("figure").word, "Figure");
//! # Ok::<(), decker_layout::LayoutError>(())
//! ```
//!
//! A journal is a record ([`Journal`], one file under `journals/`): its LaTeX class, the
//! base layout of its page, how its title block is written and read, its bibliography
//! style. [`journal()`] finds the record of a class; the LaTeX importer and export both
//! read it.

mod bases;
mod captions;
mod journal;
mod length;
mod limits;
mod locale;
mod math_fonts;
mod model;
mod numbering;
mod resolve;
mod store;
pub mod unread;
mod words;

pub use bases::{base, bases, newest_base, offered};
pub use captions::{
    Capitals, CaptionAlign, CaptionHas, CaptionLabel, CaptionLook, CaptionOptions, CaptionPosition, Captions, Choice,
    Counted, CrossReferences, Kind, NameStyle, ReferenceLook, ReferenceOptions, ReferenceStyle, Separator,
};
pub use journal::{
    default_journal, fill, journal, journal_of_package, journals, AuthorsForm, Bibliography, Journal, JournalClass,
    Reading, TitleBlock,
};
pub use length::{Length, LengthError};
pub use limits::Refused;
pub use locale::{starting_for, Starting};
pub use math_fonts::math_fonts_beside;
pub use model::{
    Citations, FloatPlace, Headings, Heads, IndentFirst, LatexClass, Layout, ListOrder, Lists, Margins, Notes,
    Numbering, Output, Page, Running, Tables, TextOptions, DEFAULT_BASE,
};
pub use numbering::{roman, Numeral, Pattern};
pub use resolve::{
    head_fields, resolve, unknown_head_fields, HeadPiece, ResolvedHeadings, ResolvedHeads, ResolvedLayout,
    ResolvedNotes, ResolvedPage, ResolvedText, HEADING_LEVELS, USUAL_CITATION_STYLE,
};
pub use store::LayoutError;
pub use words::{date, has_words, words, LetterWords, Sentence, Words};
