//! A written document (a paper, a report): structure, not markup. Blocks
//! (headings, paragraphs and list items, display equations) hold styled
//! text like a slide's text boxes; Typst typesets them into pages for the
//! screen and the PDF, and other writers (LaTeX with a journal class) read
//! the same structure. See the roadmap for what comes next: figures,
//! tables, cross-references, the title block.

use serde::{Deserialize, Serialize};

use crate::model::{Paragraph, Run};

/// Version of the `paper.json` schema.
pub const PAPER_VERSION: u32 = 1;

/// The page and the default text of a document, in points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageSetup {
    pub width: f64,
    pub height: f64,
    pub margin: f64,
    /// The text font; the engine's default when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// The text size.
    pub size: f64,
    /// One or two columns.
    #[serde(default = "one")]
    pub columns: u8,
}

fn one() -> u8 {
    1
}

impl Default for PageSetup {
    /// A4, 25 mm margins, 11 pt.
    fn default() -> Self {
        Self { width: 595.28, height: 841.89, margin: 70.87, font: None, size: 11.0, columns: 1 }
    }
}

/// What a block is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKind {
    /// A section title: level 1 is a section, 2 a subsection…
    Heading { level: u8, runs: Vec<Run> },
    /// A paragraph, or a list item when it has a bullet level.
    Paragraph(Paragraph),
    /// A display equation, in Typst math syntax.
    Equation {
        source: String,
        #[serde(default = "yes")]
        numbered: bool,
        /// What cross-references name it by; empty for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        label: String,
    },
}

fn yes() -> bool {
    true
}

/// One block, with an identity that survives edits around it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: u64,
    #[serde(flatten)]
    pub kind: BlockKind,
}

impl Block {
    /// The text a caret moves in: the runs' text for headings and
    /// paragraphs, the source for an equation.
    pub fn text(&self) -> String {
        match &self.kind {
            BlockKind::Heading { runs, .. } => runs.iter().map(|r| r.text.as_str()).collect(),
            BlockKind::Paragraph(p) => p.text(),
            BlockKind::Equation { source, .. } => source.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Paper {
    #[serde(default = "version")]
    pub version: u32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub page: PageSetup,
    /// Typst code every formula starts with (the document's notations).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub math_preamble: String,
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// The next block's id.
    #[serde(default)]
    pub next_id: u64,
}

fn version() -> u32 {
    PAPER_VERSION
}

impl Default for Paper {
    fn default() -> Self {
        Self { version: PAPER_VERSION, title: String::new(), page: PageSetup::default(), math_preamble: String::new(), blocks: vec![], next_id: 1 }
    }
}

impl Paper {
    /// Adds a block at the end; returns its id.
    pub fn push(&mut self, kind: BlockKind) -> u64 {
        let id = self.next_id.max(self.blocks.iter().map(|b| b.id + 1).max().unwrap_or(1));
        self.next_id = id + 1;
        self.blocks.push(Block { id, kind });
        id
    }

    pub fn heading(&mut self, level: u8, text: &str) -> u64 {
        self.push(BlockKind::Heading { level, runs: vec![Run::plain(text)] })
    }

    pub fn paragraph(&mut self, text: &str) -> u64 {
        self.push(BlockKind::Paragraph(Paragraph::plain(text)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paper_round_trips_as_json() {
        let mut paper = Paper { title: "On waves".into(), ..Default::default() };
        paper.heading(1, "Introduction");
        let p = paper.paragraph("Waves travel at $c = sqrt(g h)$.");
        paper.push(BlockKind::Equation { source: "omega^2 = g k".into(), numbered: true, label: "dispersion".into() });
        assert_eq!(p, 2);
        let json = serde_json::to_string_pretty(&paper).unwrap();
        assert!(json.contains(r#""type": "heading""#) && json.contains(r#""type": "equation""#), "{json}");
        assert_eq!(serde_json::from_str::<Paper>(&json).unwrap(), paper);
        assert_eq!(paper.blocks[2].text(), "omega^2 = g k");
    }
}
