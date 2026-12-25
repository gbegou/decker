//! Typst source, built as a tree and written once.
//!
//! Nothing in decker pastes Typst source together with `format!`. A piece of a document
//! is described as a tree of [`Content`] and [`Value`]s, and [`Content::render`] writes
//! the tree as source. Each kind of place in Typst (markup, code, a string) has its own
//! rules for what must be escaped, and the writer knows them, so a title with a `#` or a
//! `"` in it cannot break the document.
//!
//! ```
//! use decker_typeset::source::{Call, Content, Value};
//!
//! let mut title = Content::new();
//! title.text("Costs in $ and #tags");
//! let mut body = Content::new();
//! body.value(Call::new("heading").named("level", 2).arg(title));
//! assert_eq!(body.render().text, "#heading(level: 2, [Costs in \\$ and \\#tags]);");
//! ```
//!
//! The writer also notes where the characters of the document's texts went in the source
//! ([`Placed`]). Typst says for every glyph on a page which place in the source it came
//! from; with these notes, a glyph leads back to a character of a block, which is how a
//! click finds the caret.
//!
//! That is what decker typesets. An export is written from the same tree by
//! [`Content::readable`], for a person to go on with: `*bold*`, `@fig:tank`, and nothing that is
//! only there for decker.

mod content;
mod escape;
mod places;
mod plain;
mod readable;
mod value;

pub use content::{Content, Origin, Piece, Placed, Rendered};
pub use places::Part;
pub use value::{Arg, Call, Value};

/// A text as a string of Typst code, with its quotes.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::new();
    escape::string(text, &mut out);
    out
}
