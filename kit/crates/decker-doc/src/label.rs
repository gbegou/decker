//! Labels: what one may be made of, and where each is referred to.
//!
//! A label names what a cross-reference points at. It is the person's word, seen in the
//! file and in every export, so it is kept to what Typst, LaTeX and Pandoc all read as it
//! is: letters, digits and `: . _ -`, with a letter or a digit at both ends.

use decker_text::{Inline, InlineKind, Text};
use unicode_normalization::UnicodeNormalization;

use crate::block::{BlockId, BlockKind, Part};
use crate::document::{Document, Position};

/// Whether a character may be in a label.
fn is_kept(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, ':' | '.' | '_' | '-')
}

/// What keeps a word from being a label, to say in a message after "it has" ("a space",
/// `a "/"`, `":" at its end`); `None` for a good label.
///
/// ```
/// use decker_doc::label_fault;
///
/// assert_eq!(label_fault("eq:energy"), None);
/// assert_eq!(label_fault("eq a").as_deref(), Some("a space"));
/// assert_eq!(label_fault("eq/a").as_deref(), Some("a \"/\""));
/// assert_eq!(label_fault("eq:").as_deref(), Some("\":\" at its end"));
/// ```
pub fn label_fault(label: &str) -> Option<String> {
    if let Some(letter) = label.chars().find(|letter| !is_kept(*letter)) {
        return Some(if letter.is_whitespace() { "a space".to_string() } else { format!("a \"{letter}\"") });
    }
    let (first, last) = (label.chars().next()?, label.chars().next_back()?);
    if !first.is_alphanumeric() {
        return Some(format!("\"{first}\" at its start"));
    }
    (!last.is_alphanumeric()).then(|| format!("\"{last}\" at its end"))
}

/// A label with what cannot be in one taken out, for what comes from elsewhere: LaTeX
/// takes any character in a label. A character that cannot be used becomes `-`, once for
/// several, and none is left beside another sign or at an end. Empty when nothing is left.
///
/// ```
/// use decker_doc::usable_label;
///
/// assert_eq!(usable_label("eq:energy"), "eq:energy");
/// assert_eq!(usable_label("fig: a, b"), "fig:a-b");
/// assert_eq!(usable_label("results/tank."), "results-tank");
/// ```
pub fn usable_label(label: &str) -> String {
    if label_fault(label).is_none() {
        return label.to_string();
    }
    let mut out = String::new();
    for letter in label.chars() {
        if is_kept(letter) {
            // A `-` put for something else says nothing before another sign.
            if !letter.is_alphanumeric() && out.ends_with('-') {
                out.pop();
            }
            out.push(letter);
        } else if out.ends_with(char::is_alphanumeric) {
            out.push('-');
        }
    }
    out.trim_matches(|letter: char| !letter.is_alphanumeric()).to_string()
}

/// A text in lower case, its Latin letters without their accents: old LaTeX takes none in a
/// label, and a person who looks for "été" may type "ete". Other scripts stay as they are.
///
/// ```
/// assert_eq!(decker_doc::folded("L'Été à Brest"), "l'ete a brest");
/// ```
pub fn folded(text: &str) -> String {
    let mut out = String::new();
    for letter in text.nfc().flat_map(char::to_lowercase) {
        match letter {
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'ø' => out.push('o'),
            'ł' => out.push('l'),
            'đ' => out.push('d'),
            'ı' => out.push('i'),
            _ => {
                // "é" is taken apart into "e" and its accent. Only for a plain Latin letter:
                // a syllable of Korean would come apart too.
                let first = std::iter::once(letter).nfd().next().filter(char::is_ascii);
                out.push(first.unwrap_or(letter));
            }
        }
    }
    out
}

/// The first words of a text as they are written in a label or in the name of a file:
/// `the-wave-tank`. Empty when the text has no letter and no digit.
pub fn slug(text: &str) -> String {
    /// Words beyond these make a label long and tell nothing more.
    const WORDS: usize = 3;
    let mut words = words_of_label(text);
    words.truncate(WORDS);
    words.join("-")
}

/// All the words of a text as they are written in a label: in lower case, without accents.
pub fn words_of_label(text: &str) -> Vec<String> {
    // The name being typed after an `@` in this very text is left out: the label offered must
    // be the same at each letter of it, up to the moment it is chosen.
    let said: Vec<&str> = text.split_whitespace().filter(|word| !word.starts_with('@')).collect();
    let folded = folded(&said.join(" "));
    let words = folded.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
    words.map(str::to_string).collect()
}

/// A cross-reference found in a text.
#[derive(Debug, Clone)]
pub(crate) struct FoundReference {
    /// Where it stands.
    pub at: Position,
    /// The element, a reference.
    pub inline: Inline,
}

/// Adds the cross-references of one text, and of the notes whose marks stand in it.
fn find_in(block: BlockId, part: &Part, text: &Text, found: &mut Vec<FoundReference>) {
    let mut offset = 0;
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Reference(_) => {
                let at = Position { block, part: part.clone(), offset };
                found.push(FoundReference { at, inline: inline.clone() });
            }
            // A note holds a text of its own, named by where its mark stands.
            InlineKind::Note(note) => {
                let inner = Part::Note { of: Box::new(part.clone()), at: offset };
                find_in(block, &inner, &note.content, found);
            }
            _ => {}
        }
        offset += inline.len();
    }
}

/// What a block is, for a message: "another figure is labeled…".
pub(crate) fn word_for(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading(_) => "section",
        BlockKind::Figure(_) => "figure",
        BlockKind::Table(_) => "table",
        BlockKind::Equation(_) => "equation",
        BlockKind::Code(_) => "listing",
        BlockKind::Theorem(_) => "theorem",
        BlockKind::ListItem(_) => "list item",
        _ => "paragraph",
    }
}

impl Document {
    /// Every cross-reference of the blocks, notes included, in reading order.
    pub(crate) fn references_found(&self) -> Vec<FoundReference> {
        let mut found = Vec::new();
        for block in self.blocks() {
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text(&part) {
                    find_in(block.id, &part, text, &mut found);
                }
            }
        }
        found
    }

    /// The block that has a label, or that has a panel with it, and the rank of that panel.
    /// The first one when several have it, as a cross-reference does; one that a tracked change removes only when no
    /// other has it. (A figure replaced is there twice until somebody decides, both with its label.)
    pub fn labeled(&self, label: &str) -> Option<(BlockId, Option<usize>)> {
        let kept = self.blocks().iter().filter(|block| !block.is_struck());
        kept.chain(self.blocks().iter().filter(|block| block.is_struck())).find_map(|block| {
            if block.attrs.label.as_deref() == Some(label) {
                return Some((block.id, None));
            }
            let BlockKind::Figure(figure) = &block.kind else { return None };
            let rank = figure.pictures.iter().position(|picture| picture.label.as_deref() == Some(label))?;
            Some((block.id, Some(rank)))
        })
    }
}

/// A text with the cross-references to `from` made to point to `to`; `None` when it has
/// none. For the texts that are not in a block: the title and the abstract.
pub(crate) fn renamed(text: &Text, from: &str, to: &str) -> Option<Text> {
    let mut changed = false;
    let inlines = text.inlines().iter().cloned().map(|mut inline| {
        match &mut inline.kind {
            InlineKind::Reference(reference) if reference.labels().any(|label| label == from) => {
                reference.labels_mut().filter(|label| *label == from).for_each(|label| *label = to.to_string());
                changed = true;
            }
            InlineKind::Note(note) => {
                if let Some(content) = renamed(&note.content, from, to) {
                    note.content = content;
                    changed = true;
                }
            }
            _ => {}
        }
        inline
    });
    let text = Text::from_inlines(inlines.collect());
    changed.then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_other_scripts_stay_whole() {
        assert_eq!(folded("Água 한국 が Ωμέγα"), "agua 한국 が ωμέγα");
    }
}
