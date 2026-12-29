//! Rich text: what a paragraph, a caption, a table cell or a text box holds.
//!
//! A [`Text`] is a sequence of [`Inline`] elements: runs of characters with a
//! [`CharStyle`], and atoms such as formulas, notes, citations, cross-references, index
//! marks, acronyms and line breaks. An element can carry a [`Revision`] (who inserted or
//! deleted it, and when), which is how tracked changes are stored.
//!
//! It knows nothing of documents or slides: both are built on it.
//!
//! # Where to start reading
//!
//! - [`Text`]: places and offsets, and the single way a text changes.
//! - [`InlineKind`]: what a text can hold.
//! - `revise.rs`: tracked changes.

mod blend;
mod inline;
mod label_kinds;
pub mod language;
pub mod markdown;
mod marks;
pub mod nesting;
mod paint;
mod revise;
mod style;
mod text;

pub use blend::{Blend, Clear, Shade, Stop, Way};
pub use inline::{
    Acronym, AcronymForm, Change, Citation, CitationForm, CitationItem, IndexMark, Inline, InlineKind, Math, Note,
    Reference, ReferenceForm, Revision, Run,
};
pub use label_kinds::kind_of_label;
pub use paint::{Paint, Role, Tone};
pub use style::{CharStyle, Color, Script, StyleChange};
pub use text::{from_the_right, Text, TextError, ATOM};
