//! HTML for the clipboard: a selection written for other programs, and what other
//! programs put on the clipboard read as blocks.
//!
//! Copying from decker also puts HTML on the clipboard, so that Word, a mail program or a
//! browser keeps the headings, the styles, the lists and the tables. Pasting reads the HTML
//! of those programs back into blocks. Neither goes through a browser: the window hands
//! over a string, and everything here is plain Rust, which is why it can be tested.
//!
//! | module | does |
//! |--------|------|
//! | [`write`](mod@write) | blocks or a text as an HTML fragment |
//! | [`read`](mod@read) | an HTML page or fragment as blocks, dropping what decker has no use for |
//!
//! **Formulas.** A formula is written as its LaTeX between dollar signs (`$x^{2}$`, and
//! `$$…$$` for a displayed one), which is what a person reads, and what Word, a mail or a
//! note-taking program can show or convert; the element also carries the decker source as
//! `data-typst`, so that HTML copied from decker and pasted into decker gives the same
//! formula back. When the formula cannot be said in LaTeX its Typst source is written.
//! HTML from elsewhere gives formulas only where it says its LaTeX (`annotation` of MathML,
//! as KaTeX and MathJax write it).
//!
//! **What is dropped.** Colours, fonts, sizes, margins, classes: only what the model has
//! (headings, bold, italic, underline, strike, code, sub and superscripts, links, lists,
//! tables, quotes, code blocks) is kept. Scripts, styles, comments, pictures, and Word's
//! `mso-` markup never reach the document.

pub mod read;
mod read_inline;
mod read_table;
mod read_word;
#[cfg(test)]
mod tests_read;
#[cfg(test)]
mod tests_write;
pub mod write;
mod write_inline;

pub use read::read_blocks;
pub use write::{write_blocks, write_document_blocks, write_text, write_words, Context};
