//! Typesetting with Typst: from a document or a presentation to pages.
//!
//! The crate builds Typst source as a tree ([`source`], no string pasting), compiles it
//! ([`Engine`]), and returns pages, the place of every block and caret position on them,
//! and PDF. It is the only crate that uses Typst's internals.
//!
//! *Being built (stage 3 of the rebuild, see `docs/dev/progress.md`): the source builder
//! and the engine are here; the document writer, the pages and the caret geometry
//! follow.*

mod engine;
mod files;
mod geometry;
mod output;
pub mod source;
mod typeset;
mod write;

pub use engine::{CompileError, Compiled, Diagnostic, Engine};
pub use files::Files;
pub use geometry::{BlockGeometry, Caret, Geometry, Spot, TextGeometry};
pub use output::{Moment, PdfError};
pub use typeset::{typeset, Typeset};
pub use write::{write, Changes, Options, Written, WrittenText, TITLE_BLOCK};
