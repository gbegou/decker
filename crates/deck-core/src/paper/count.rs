//! The word count of a written document, as journals ask for it: the
//! words of the text apart from those of the abstract, the footnotes and
//! the captions and tables, which some count and some do not.

use serde::Serialize;

use super::{links, notes, BlockKind, Linked, Paper};
use crate::model::{RevisionKind, Run};

/// The text of runs as it reads: without what a tracked change deleted.
fn runs_text(runs: &[Run]) -> String {
    runs.iter()
        .filter(|r| !r.revision.as_ref().is_some_and(|c| c.kind == RevisionKind::Deletion))
        .map(|r| r.text.as_str())
        .collect()
}

/// The words and characters of some text.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub words: usize,
    /// Spaces included.
    pub characters: usize,
    pub characters_no_spaces: usize,
}

impl std::ops::AddAssign for Tally {
    fn add_assign(&mut self, other: Self) {
        self.words += other.words;
        self.characters += other.characters;
        self.characters_no_spaces += other.characters_no_spaces;
    }
}

/// The count of a document.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Count {
    /// The headings, paragraphs and lists.
    pub text: Tally,
    pub abstract_text: Tally,
    pub footnotes: Tally,
    /// The captions of figures and tables, and the cells of tables.
    pub captions_and_tables: Tally,
    /// Paragraphs and list items.
    pub paragraphs: usize,
    pub headings: usize,
    pub equations: usize,
    pub figures: usize,
    pub tables: usize,
    /// Listings of code (their code is not counted, their captions are).
    pub listings: usize,
    /// `@key` citations of works of the bibliography, each counted once
    /// for each time it is cited.
    pub citations: usize,
}

/// What a formula counts as: one word of one character.
const FORMULA: char = '\u{25A0}';

/// Counts a text (the text of runs: inline formulas, footnotes, links and
/// references in it): its words, and those of its footnotes.
pub fn tally(text: &str) -> (Tally, Tally) {
    let (mut main, mut footnotes) = (Tally::default(), Tally::default());
    for (note, part) in notes(text) {
        if note {
            let inner = &part[2..part.len() - 1];
            let (t, f) = tally(inner);
            footnotes += t;
            footnotes += f;
        } else {
            main += plain_tally(&plain(part));
        }
    }
    (main, footnotes)
}

/// A text without its markup: a formula as one sign, a link as its label.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for piece in links(text) {
        match piece {
            Linked::Text(t) => {
                let mut math = false;
                for c in t.chars() {
                    if c == '$' {
                        if !math {
                            out.push(FORMULA);
                        }
                        math = !math;
                    } else if !math {
                        out.push(c);
                    }
                }
            }
            Linked::Link { label, url, .. } => out.push_str(label.unwrap_or(url)),
        }
    }
    out
}

fn plain_tally(text: &str) -> Tally {
    let text = text.trim();
    Tally {
        // A word has a letter, a digit or a formula: a dash alone is not one.
        words: text.split_whitespace().filter(|w| w.chars().any(|c| c.is_alphanumeric() || c == FORMULA)).count(),
        characters: text.chars().count(),
        characters_no_spaces: text.chars().filter(|c| !c.is_whitespace()).count(),
    }
}

/// The `@key` citations of a text: the `@` names that are not labels of
/// the document.
fn citations(text: &str, labels: &[&str]) -> usize {
    let mut n = 0;
    let mut math = false;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (k, &(i, c)) in chars.iter().enumerate() {
        if c == '$' {
            math = !math;
        }
        let after_word = k > 0 && chars[k - 1].1.is_alphanumeric();
        if c != '@' || math || after_word {
            continue;
        }
        let name: String =
            text[i + 1..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')).collect();
        let name = name.trim_end_matches(['.', ':', '-']);
        if !name.is_empty() && !labels.contains(&name) {
            n += 1;
        }
    }
    n
}

impl Paper {
    /// The words of the document, counted the way of a word processor:
    /// a formula in the text is one word, a display equation none, a
    /// reference or a citation one, a link its label.
    pub fn count(&self) -> Count {
        let labels: Vec<&str> = self.labels();
        let mut count = Count::default();
        let (t, f) = tally(&self.meta.abstract_text);
        count.abstract_text = t;
        count.footnotes += f;
        count.citations += citations(&self.meta.abstract_text, &labels);
        for block in &self.blocks {
            let texts: Vec<String> = match &block.kind {
                BlockKind::Heading { runs, .. } => {
                    count.headings += 1;
                    vec![runs_text(runs)]
                }
                BlockKind::Paragraph(p) => {
                    count.paragraphs += 1;
                    vec![runs_text(&p.runs)]
                }
                BlockKind::ListItem { runs, .. }
                | BlockKind::Theorem { runs, .. }
                | BlockKind::Quote { runs }
                | BlockKind::Styled { runs, .. } => {
                    count.paragraphs += 1;
                    vec![runs_text(runs)]
                }
                BlockKind::Equation { .. } => {
                    count.equations += 1;
                    vec![]
                }
                BlockKind::Figure { caption, panels, .. } => {
                    count.figures += 1;
                    let mut texts = vec![runs_text(caption)];
                    texts.extend(panels.iter().map(|p| runs_text(&p.caption)));
                    texts
                }
                BlockKind::Table { rows, caption, .. } => {
                    count.tables += 1;
                    let mut texts = vec![runs_text(caption)];
                    texts.extend(rows.iter().flatten().map(|cell| runs_text(cell)));
                    texts
                }
                BlockKind::Code { caption, .. } => {
                    count.listings += 1;
                    vec![runs_text(caption)]
                }
                BlockKind::Raw { .. } => vec![],
            };
            let caption =
                matches!(block.kind, BlockKind::Figure { .. } | BlockKind::Table { .. } | BlockKind::Code { .. });
            for text in texts {
                let (t, f) = tally(&text);
                if caption {
                    count.captions_and_tables += t;
                } else {
                    count.text += t;
                }
                count.footnotes += f;
                count.citations += citations(&text, &labels);
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_counted_as_what_it_prints() {
        let (t, f) =
            tally("Waves of height $h = a + b$ — see @fig:one and [the site](https://example.org).^[A note, two.]");
        assert_eq!(t.words, 9, "Waves of height ■ see @fig:one and the site");
        assert_eq!(f.words, 3);
        let (t, _) = tally("  two  words ");
        assert_eq!((t.words, t.characters, t.characters_no_spaces), (2, 10, 8));
        assert_eq!(tally("www.example.org rocks").0.words, 2);
    }

    #[test]
    fn a_document_is_counted_by_parts() {
        let mut paper = Paper::default();
        paper.meta.abstract_text = "A short abstract [@smith].".into();
        paper.heading(1, "Introduction");
        paper.paragraph("As @smith and @jones showed, see @eq:one.^[Or not.]");
        paper.blocks.push(super::super::Block {
            id: 99,
            kind: BlockKind::Equation { source: "x = 1".into(), numbered: true, label: "eq:one".into() },
        });
        let count = paper.count();
        assert_eq!(count.text.words, 1 + 7);
        assert_eq!(count.abstract_text.words, 4);
        assert_eq!(count.footnotes.words, 2);
        assert_eq!((count.headings, count.paragraphs, count.equations), (1, 1, 1));
        assert_eq!(count.citations, 3, "@eq:one is a reference, not a citation");
    }
}
