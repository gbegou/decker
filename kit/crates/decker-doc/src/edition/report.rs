//! What to say of the parts an edition leaves out: how many there are, and what refers to one of them, whose readers
//! would see `?` there.

use std::collections::BTreeMap;

use decker_text::InlineKind;

use crate::atoms::atoms;
use crate::block::{Block, BlockId, BlockKind};
use crate::diagnostic::{Diagnostic, Place};
use crate::document::Document;

use super::{hidden_from, Edition, Why};

/// The references of a document to what an edition leaves out, from what it prints. `blocks` are those of the whole
/// document, of which this may be a chapter.
pub fn references_left_out(document: &Document, blocks: &[&Block], edition: &Edition) -> Vec<Diagnostic> {
    let hidden = hidden_from(blocks.iter().copied(), &edition.shows);
    let labels = labels_of(blocks, &hidden);
    if labels.is_empty() {
        return Vec::new();
    }
    // An answer booklet has not the questions either.
    let absent = document.not_printed(edition);
    let atoms = atoms(document).into_iter().filter(|atom| !absent.contains(&atom.block));
    let wrong = atoms.filter_map(|atom| match atom.kind {
        InlineKind::Reference(reference) => {
            let (label, why) = reference.labels().find_map(|label| Some((label, labels.get(label.as_str())?)))?;
            let what = match why {
                Why::Solution => "is in a solution, which",
                Why::Tags => "is in a part that",
            };
            let who = match edition.title() {
                "" => String::from("exported files leave out"),
                title => format!("the edition {title} leaves out"),
            };
            let message = format!("\"{label}\" {what} {who}.");
            let hint = "Give both the same tags, or remove the cross-reference.";
            Some(Diagnostic::error("reference.edition", atom.place(), message).with_hint(hint))
        }
        _ => None,
    });
    wrong.collect()
}

/// The labels of the blocks left out, each with why it is.
fn labels_of<'a>(blocks: &[&'a Block], hidden: &BTreeMap<BlockId, Why>) -> BTreeMap<&'a str, Why> {
    let mut labels = BTreeMap::new();
    for block in blocks {
        let Some(why) = hidden.get(&block.id) else { continue };
        labels.extend(block.attrs.label.as_deref().map(|label| (label, *why)));
        if let BlockKind::Figure(figure) = &block.kind {
            let panels = figure.pictures.iter().filter_map(|picture| picture.label.as_deref());
            labels.extend(panels.map(|label| (label, *why)));
        }
    }
    labels
}

/// What the edition used by itself leaves out of a document; nothing when it shows all there is. `blocks` are as in
/// [`references_left_out`].
pub(super) fn parts_left_out(document: &Document, blocks: &[&Block]) -> Vec<Diagnostic> {
    let hidden = hidden_from(document.blocks(), document.shown_tags());
    // Of the blocks inside others, the outer one is the part.
    let mut open: Option<u8> = None;
    let parts = document.blocks().iter().filter(|block| {
        let is_out = hidden.contains_key(&block.id);
        let starts = is_out && open.is_none_or(|open| block.attrs.depth() <= open);
        if starts || !is_out {
            open = is_out.then_some(block.attrs.depth());
        }
        starts
    });
    let (mut count, mut solutions) = (0, 0);
    parts.for_each(|block| {
        (count, solutions) = (count + 1, solutions + usize::from(hidden.get(&block.id) == Some(&Why::Solution)))
    });
    let word = if solutions == count { "solution" } else { "part" };
    let message = match count {
        0 => return Vec::new(),
        1 => format!("One {word} was left out."),
        _ => format!("{count} {word}s were left out."),
    };
    let edition = document.meta.editions.first().cloned().unwrap_or_default();
    let mut said = vec![Diagnostic::note("edition.left-out", Place::Document, message)];
    said.extend(references_left_out(document, blocks, &edition));
    said
}

#[cfg(test)]
mod tests {
    use crate::{format::read, Asked, Printed};

    #[test]
    fn a_file_says_what_its_edition_leaves_out_and_what_refers_to_it() {
        let text = "By @eq:v.\n\n::: {.solution}\nSo:\n\n$$ v = 1 $$ {#eq:v}\n:::\n";
        let document = read(text, &Default::default()).expect("a document");
        let codes = |edition| {
            let printed = Printed::new(&document, Asked { edition, ..Asked::default() }).expect("an edition");
            printed.left_out().iter().map(|one| one.code).collect::<Vec<_>>()
        };
        assert_eq!(codes(None), ["edition.left-out", "reference.edition"]);
        assert!(codes(Some("all")).is_empty());
    }
}
