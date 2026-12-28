//! Values a person can write in the file and decker cannot use: they are put right as the file is
//! read, and said, so that a page is never made of a width of nothing.
//!
//! The limits of the layout are in `decker-layout`; those here are of the blocks.

use decker_layout::Refused;

use crate::block::BlockKind;
use crate::diagnostic::{Diagnostic, Place};
use crate::document::Document;

use super::blocks::Swallowed;

/// The least share of the width of the text a figure or a column may take.
const LEAST_SHARE: f64 = 0.01;

/// What the layout could not use, for the person.
pub(super) fn layout(refused: Vec<Refused>) -> Vec<Diagnostic> {
    let said = |one: Refused| Diagnostic::warning("layout.limits", Place::Document, one.fault).with_hint(one.used);
    refused.into_iter().map(said).collect()
}

/// Takes away the widths of figures and of columns of tables that are no share of a width, and
/// says so.
pub(super) fn blocks(document: &mut Document) {
    let mut said = Vec::new();
    for block in document.blocks_mut() {
        let widths: Vec<(&mut Option<f64>, &str, &str)> = match &mut block.kind {
            BlockKind::Figure(figure) => vec![(&mut figure.width, "figure", "The usual width is used.")],
            BlockKind::Table(table) => {
                let columns = table.columns.iter_mut();
                columns.map(|column| (&mut column.width, "column", "Its width is as its text needs.")).collect()
            }
            _ => Vec::new(),
        };
        for (width, what, used) in widths {
            let Some(share) = width.filter(|share| !(LEAST_SHARE..=1.0).contains(share)) else { continue };
            *width = None;
            let percent = (share * 100.0).clamp(-1e6, 1e6).round();
            let message = format!("The {what} width is {percent}%: it must be from 1% to 100%.");
            said.push(Diagnostic::warning("block.width", Place::Block(block.id), message).with_hint(used));
        }
    }
    document.put_right.extend(said);
}

/// Says where a line of a paragraph looks like the next item of the list before it: pandoc reads it as text
/// too, and nothing on the page tells but a missing number.
pub(super) fn items(document: &mut Document, swallowed: Vec<Swallowed>) {
    let mut said = Vec::new();
    // In the order of the document, as they were noted.
    let mut blocks = document.blocks().iter();
    for Swallowed { text, number } in swallowed {
        let found = blocks.find(|block| matches!(&block.kind, BlockKind::Paragraph(one) if one.text == text));
        let Some(block) = found else { continue };
        let message = format!(
            "This paragraph has a line that starts with \"{number}.\", the number the list before it would have next."
        );
        let hint = "If it's an item of the list, leave an empty line before it, and indent the paragraph above by four spaces.";
        said.push(Diagnostic::warning("list.swallowed", Place::Block(block.id), message).with_hint(hint));
    }
    document.put_right.extend(said);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    #[test]
    fn a_line_with_the_number_a_list_waits_for_is_said() {
        let said = |text: &str| -> Vec<String> {
            let read = crate::format::read(text, &BTreeSet::new()).expect("a document");
            read.put_right.into_iter().map(|one| one.message).collect()
        };
        let one = said("1. Weigh it.\n\nThe scale is slow.\n2. Heat it.\n");
        assert!(matches!(one.as_slice(), [said] if said.contains("\"2.\"")), "{one:?}");
        let nested = said("::: theorem\n1. Weigh it.\n\nThe scale is slow.\n2. Heat it.\n:::\n");
        assert_eq!(nested.len(), 1, "also inside a block");
        for fine in [
            "1. Weigh it.\n\n    The scale is slow.\n2. Heat it.\n",
            "1. Weigh it.\n\nThe scale is slow.\n7. Heat it.\n",
            "The scale is slow.\n2. Heat it.\n",
            "- Weigh it.\n\nThe scale is slow.\n1. Heat it.\n",
        ] {
            assert_eq!(said(fine), [""; 0], "{fine}");
        }
    }

    #[test]
    fn sizes_that_cannot_be_used_are_put_right_and_said() {
        let text = "+++\n[layout.page]\nwidth = 0\nheight = \"-4mm\"\n[layout.text]\nsize = nan\n+++\n\n\
                    ![A tank.](tank.svg){width=0%}\n\n![A wave.](wave.svg){width=60%}\n";
        let read = crate::format::read(text, &BTreeSet::new()).unwrap();
        assert_eq!(read.layout, crate::Document::new().layout);
        let codes: Vec<&str> = read.put_right.iter().map(|one| one.code).collect();
        assert_eq!(codes, ["layout.limits", "layout.limits", "layout.limits", "block.width"]);
        assert_eq!(read.put_right[3].message, "The figure width is 0%: it must be from 1% to 100%.");

        let again = crate::format::read(&crate::format::write(&read).unwrap(), &BTreeSet::new()).unwrap();
        assert_eq!((again.put_right.len(), &again), (0, &read));
    }
}
