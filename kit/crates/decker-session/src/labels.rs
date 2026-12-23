//! The labels of a document: those it has, and the ones it could have.
//!
//! A cross-reference names what it refers to by a label. A person who writes "see @fig" thinks
//! of the figure, not of its label: what has none is offered too, with a label made from its
//! words, and gets it when it is chosen (`OpenDocument`, `complete`).

use std::collections::BTreeSet;

use decker_doc::{Block, BlockId, BlockKind, Document, Part};
use decker_science::Candidate;

/// Every label of the document as a candidate, with what tells it apart: the kind of
/// the block that has it and its first words.
pub(crate) fn labels(document: &Document) -> Vec<Candidate> {
    let mut found = Vec::new();
    for block in document.blocks() {
        let detail = describe_block(block);
        if let Some(label) = &block.attrs.label {
            found.push(Candidate { insert: label.clone(), label: label.clone(), detail: detail.clone() });
        }
        if let BlockKind::Figure(figure) = &block.kind {
            for picture in &figure.pictures {
                if let Some(label) = &picture.label {
                    let detail = format!("{detail} ({})", first_words(&picture.caption.to_plain()));
                    found.push(Candidate { insert: label.clone(), label: label.clone(), detail });
                }
            }
        }
    }
    found
}

/// A block in a few words, to name it for a person: "Figure: A wave tank seen from…".
pub fn describe_block(block: &Block) -> String {
    let kind = match &block.kind {
        BlockKind::Heading(_) => "Section",
        BlockKind::Figure(_) => "Figure",
        BlockKind::Table(_) => "Table",
        BlockKind::Equation(_) => "Equation",
        BlockKind::Code(_) => "Listing",
        BlockKind::Theorem(_) => "Theorem",
        BlockKind::Paragraph(_) => "Paragraph",
        BlockKind::ListItem(_) => "List item",
        BlockKind::Quote(_) => "Quotation",
        _ => "Block",
    };
    // An equation is told apart by its formula; anything else by its caption, or its
    // text when it has no caption.
    let words = match &block.kind {
        BlockKind::Equation(equation) => equation.source.clone(),
        kind => {
            let text = kind.text(&Part::Caption).or_else(|| kind.text(&Part::Body));
            text.map(decker_text::Text::to_plain).unwrap_or_default()
        }
    };
    if words.trim().is_empty() {
        kind.to_string()
    } else {
        format!("{kind}: {}", first_words(&words))
    }
}

/// The start of a text, cut at a few words, with "…" when something was cut.
fn first_words(text: &str) -> String {
    /// How many characters are shown at most.
    const MOST: usize = 48;
    // A formula or a citation is one odd character in the plain text: shown as "[…]".
    let text = text.trim().replace(decker_text::ATOM, "[…]");
    let text = text.as_str();
    if text.chars().count() <= MOST {
        return text.to_string();
    }
    let start: String = text.chars().take(MOST).collect();
    // Cut at the last space, so as not to end in the middle of a word.
    let cut = start.rfind(' ').unwrap_or(start.len());
    format!("{}…", start[..cut].trim_end())
}

/// What of the document prints a number and has no label, each with the label it would get.
///
/// The labels are the same each time they are asked for in the same document: the one that is
/// chosen says which block it is for.
pub(crate) fn unlabelled(document: &Document) -> Vec<(BlockId, Candidate)> {
    let mut taken: BTreeSet<String> = document.labels();
    let mut found = Vec::new();
    for block in document.blocks().iter().filter(|block| block.attrs.label.is_none()) {
        let Some((prefix, words)) = prefix_and_words(&block.kind) else { continue };
        let label = free_label(prefix, &slug(&words), &taken);
        taken.insert(label.clone());
        let detail = describe_block(block);
        found.push((block.id, Candidate { insert: label.clone(), label, detail }));
    }
    found
}

/// How the label of a block starts and the words it is made of; `None` for a block that prints
/// no number to refer to. A figure or a table prints one with its caption.
fn prefix_and_words(kind: &BlockKind) -> Option<(&'static str, String)> {
    let caption = || kind.text(&Part::Caption).map(decker_text::Text::to_plain).unwrap_or_default();
    match kind {
        BlockKind::Heading(heading) if heading.numbered => Some(("sec", heading.text.to_plain())),
        BlockKind::Figure(_) => Some(("fig", caption())),
        BlockKind::Table(_) => Some(("tab", caption())),
        BlockKind::Code(_) => Some(("lst", caption())),
        // A formula makes no good name: equations are counted.
        BlockKind::Equation(equation) if equation.numbered => Some(("eq", String::new())),
        BlockKind::Theorem(theorem) if theorem.kind != "proof" => Some(("thm", theorem.name.clone())),
        _ => None,
    }
}

/// The first words of a text as they are written in a label: `the-wave-tank`.
fn slug(text: &str) -> String {
    /// Words beyond these make a label long and tell nothing more.
    const WORDS: usize = 3;
    let words = text.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty());
    words.take(WORDS).collect::<Vec<_>>().join("-").to_lowercase()
}

/// A label that nothing has: `fig:tank`, else `fig:tank-2`; `eq:1`, `eq:2`… without words.
fn free_label(prefix: &str, words: &str, taken: &BTreeSet<String>) -> String {
    let plain = format!("{prefix}:{words}");
    if !words.is_empty() && !taken.contains(&plain) {
        return plain;
    }
    let (start, first) = if words.is_empty() { (plain, 1) } else { (format!("{plain}-"), 2) };
    (first..).map(|number| format!("{start}{number}")).find(|label| !taken.contains(label)).unwrap_or(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_cut_at_a_word() {
        let cut = first_words("The quick brown fox jumps over the lazy dog and runs far away");
        assert_eq!(cut, "The quick brown fox jumps over the lazy dog and…");
    }

    #[test]
    fn what_has_a_number_and_no_label_gets_one_of_its_own() {
        let text = "# The Wave Tank {#sec:the-wave-tank}\n\n# The wave tank\n\n## L'été à Brest\n\n$$ a $$\n\n$$ b $$ {#eq:1}\n\n\
                    ![A long tank seen from above.](t.png)\n\nWords.\n";
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let labels: Vec<String> = unlabelled(&document).into_iter().map(|(_, found)| found.insert).collect();
        assert_eq!(labels, ["sec:the-wave-tank-2", "sec:l-été-à", "eq:2", "fig:a-long-tank"]);
    }
}
