//! References written before the thing they point to.
//!
//! `@tank` in the text is read as a citation while nothing has the label `tank`. The day a block gets this label,
//! the citation turns into the cross-reference it was meant to be, in the same step of undo. (`@fig:tank` needs none
//! of this: the letters before the colon say that it's a reference.)

use std::collections::BTreeSet;

use decker_text::{Citation, CitationForm, InlineKind, Reference, ReferenceForm, Text};

use crate::block::{Block, BlockId, BlockKind, Part};
use crate::document::Document;
use crate::operation::Operation;

/// The labels that operations give to blocks and to the pictures of figures.
pub(super) fn labels_given(operations: &[Operation]) -> BTreeSet<String> {
    let of_kind = |kind: &BlockKind| match kind {
        BlockKind::Figure(figure) => figure.pictures.iter().filter_map(|one| one.label.clone()).collect(),
        _ => Vec::new(),
    };
    let of_block = |block: &Block| {
        let mut labels = of_kind(&block.kind);
        labels.extend(block.attrs.label.clone());
        labels
    };
    let mut given = BTreeSet::new();
    for operation in operations {
        match operation {
            Operation::InsertBlock { block, .. } => given.extend(of_block(block)),
            Operation::SetKind { kind, .. } => given.extend(of_kind(kind)),
            Operation::SetAttrs { attrs, .. } => given.extend(attrs.label.clone()),
            _ => {}
        }
    }
    given
}

/// What turns the citations of these labels into cross-references.
pub(super) fn references_to(document: &Document, labels: &BTreeSet<String>) -> Vec<Operation> {
    let mut found = Vec::new();
    if labels.is_empty() {
        return found;
    }
    for block in document.blocks() {
        for part in block.kind.parts() {
            if let Some(text) = block.kind.text(&part) {
                in_text(block.id, &part, text, labels, &mut found);
            }
        }
    }
    found
}

/// The same for one text, and for the notes whose marks stand in it.
fn in_text(block: BlockId, part: &Part, text: &Text, labels: &BTreeSet<String>, found: &mut Vec<Operation>) {
    let mut offset = 0;
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Citation(citation) => {
                if let Some(reference) = as_reference(citation, labels) {
                    let mut inline = inline.clone();
                    inline.kind = InlineKind::Reference(reference);
                    let with = Text::from_inlines(vec![inline]);
                    let part = part.clone();
                    found.push(Operation::ReplaceText { block, part, start: offset, end: offset + 1, with });
                }
            }
            InlineKind::Note(note) => {
                let inner = Part::Note { of: Box::new(part.clone()), at: offset };
                in_text(block, &inner, &note.content, labels, found);
            }
            _ => {}
        }
        offset += inline.len();
    }
}

/// The cross-reference a citation stands for: that of a single name, which is a label now, with nothing around it.
fn as_reference(citation: &Citation, labels: &BTreeSet<String>) -> Option<Reference> {
    let [item] = citation.items.as_slice() else { return None };
    if !labels.contains(&item.key) || !item.prefix.is_empty() || !item.locator.is_empty() {
        return None;
    }
    let form = if citation.form == CitationForm::YearOnly { ReferenceForm::Number } else { ReferenceForm::Full };
    Some(Reference { label: item.key.clone(), form })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::edit::{Editor, Stamp};
    use crate::format::{read, write_block};

    #[test]
    fn a_name_cited_before_its_label_becomes_a_reference_and_back() {
        let source = "See @tank, [-@tank], [@tank, p. 3] and @fig:pump.^[Or @tank.]\n\n![A tank.](tank.png)\n";
        let mut document = read(source, &BTreeSet::new()).unwrap();
        let before = document.clone();
        let figure = document.blocks()[1].id;
        let references = |document: &crate::Document| document.references_found().len();
        assert_eq!(references(&document), 1, "`fig:` says that it is a figure");
        let change = Editor::new(&mut document, Stamp::default()).set_label(figure, None, Some("tank")).unwrap();
        assert_eq!(references(&document), 4);
        // The number of a reference is written without the brackets a year has.
        let written = source.lines().next().unwrap().replace("[-@tank]", "-@tank");
        assert_eq!(write_block(&document.blocks()[0]), written);
        document.apply_all(change.undo).unwrap();
        assert_eq!(document, before);
    }
}
