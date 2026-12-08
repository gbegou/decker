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
//! assert_eq!(resolved.captions.figure, "Figure");
//! # Ok::<(), decker_layout::LayoutError>(())
//! ```
//!
//! *Being built (stage 3 of the rebuild): journals as records with their title block and
//! bibliography style come with the exports, in stage 7.*

mod bases;
mod length;
mod model;
mod numbering;
mod resolve;
mod store;
mod words;

pub use bases::{base, bases, newest_base};
pub use length::{Length, LengthError};
pub use model::{
    Captions, Citations, Headings, Heads, LatexClass, Layout, Lists, Margins, Notes, Numbering, Output, Page, Running,
    Tables, TextOptions, DEFAULT_BASE,
};
pub use numbering::{roman, Numeral, Pattern};
pub use resolve::{
    resolve, HeadPiece, ResolvedCaptions, ResolvedHeadings, ResolvedHeads, ResolvedLayout, ResolvedNotes, ResolvedPage,
    ResolvedText, HEADING_LEVELS, USUAL_CITATION_STYLE,
};
pub use store::LayoutError;
pub use words::{words, Words};
