//! A written document (`deck_core::paper`) typeset by Typst: its markup,
//! its pages for the screen, its PDF.

pub mod layout;

use deck_core::paper::Paper;

/// The document as Typst markup: the layout's setup, the title block,
/// then the blocks.
pub fn source(paper: &Paper) -> String {
    let mut out = layout::setup(&paper.layout);
    out.push_str(&format!("// {} blocks: typesetting is not written yet\n", paper.blocks.len()));
    out
}
