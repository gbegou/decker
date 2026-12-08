//! Typesetting with Typst: from a document or a presentation to pages.
//!
//! The crate builds Typst source as a tree ([`source`], no string pasting), compiles it
//! ([`Engine`]), and returns pages, the place of every block and caret position on them,
//! and PDF. It is the only crate that uses Typst's internals.
//!
//! The path of a document, module by module:
//!
//! 1. `write`: the document as Typst source, which says what it holds;
//! 2. `template/decker.typ`: how it looks, in Typst;
//! 3. `engine`: the compiler, in a closed world;
//! 4. `typeset`: a block Typst refuses is set aside and the rest is typeset;
//! 5. `geometry`: where every character is on the pages;
//! 6. `output`: pages as pictures, the document as PDF.

mod engine;
mod files;
mod geometry;
mod mend;
mod output;
pub mod source;
mod typeset;
mod write;

pub use engine::{template, CompileError, Compiled, Diagnostic, Engine, MAIN_FILE, TEMPLATE_FILE};
pub use files::Files;
pub use geometry::{BlockGeometry, Caret, Geometry, Spot, TextGeometry};
pub use mend::{readable_bib, Mended};
pub use output::{Moment, PdfError};
pub use typeset::{typeset, Typeset};
pub use write::{write, Changes, Options, Written, WrittenText, TITLE_BLOCK};
