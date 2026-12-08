//! Tests of the operations: each does what it says, its inverse undoes it exactly, and an
//! operation that cannot be applied changes nothing.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::{Block, BlockAttrs, BlockId, BlockKind, Comment, CommentId, Document, Heading, Metadata};
use decker_doc::{Message, Operation, OperationError, Paragraph, Part, Table, Transaction};
use decker_text::Text;
use proptest::prelude::*;

/// A paragraph block kind.
fn paragraph(text: &str) -> BlockKind {
    BlockKind::Paragraph(Paragraph { text: Text::plain(text) })
}

/// A small document: a heading, two paragraphs, a table; and the ids of its blocks.
fn sample() -> (Document, Vec<BlockId>) {
    let mut document = Document::new();
    let ids = vec![
        document.push(BlockKind::Heading(Heading { text: Text::plain("Waves"), ..Heading::default() })),
        document.push(paragraph("Deep water")),
        document.push(paragraph("Shallow water")),
        document.push(BlockKind::Table(Table::new(2, 2))),
    ];
    (document, ids)
}

/// The texts of the bodies of the blocks, in order, for short assertions.
fn bodies(document: &Document) -> Vec<String> {
    document.blocks().iter().filter_map(|block| block.kind.text(&Part::Body)).map(Text::to_plain).collect()
}

/// A comment with some words.
fn comment(id: u64, text: &str) -> Comment {
    Comment {
        id: CommentId(id),
        note: Message { text: text.into(), ..Message::default() },
        replies: vec![],
        resolved: false,
    }
}

#[test]
fn text_is_replaced_in_any_part() {
    let (mut document, ids) = sample();
    let cell = Part::Cell { row: 1, column: 0 };
    let operation =
        Operation::ReplaceText { block: ids[3], part: cell.clone(), start: 0, end: 0, with: Text::plain("12") };
    let inverse = document.apply(operation).unwrap();
    assert_eq!(document.text(ids[3], &cell).unwrap().to_plain(), "12");
    assert_eq!(inverse, Operation::ReplaceText { block: ids[3], part: cell, start: 0, end: 2, with: Text::new() });
}

#[test]
fn blocks_are_inserted_removed_and_moved() {
    let (mut document, ids) = sample();
    let block = document.new_block(BlockAttrs::default(), paragraph("New"));
    let new = block.id;
    document.apply(Operation::InsertBlock { index: 1, block }).unwrap();
    assert_eq!(bodies(&document), ["Waves", "New", "Deep water", "Shallow water"]);
    let back = document.apply(Operation::MoveBlock { block: new, to: 3 }).unwrap();
    assert_eq!(bodies(&document), ["Waves", "Deep water", "Shallow water", "New"]);
    assert_eq!(back, Operation::MoveBlock { block: new, to: 1 });
    let restore = document.apply(Operation::RemoveBlock { block: ids[1] }).unwrap();
    assert_eq!(bodies(&document), ["Waves", "Shallow water", "New"]);
    document.apply(restore).unwrap();
    assert_eq!(document.index_of(ids[1]), Some(1));
}

#[test]
fn comments_stay_in_the_order_of_their_ids() {
    let (mut document, _) = sample();
    document.apply(Operation::PutComment { comment: comment(9, "later") }).unwrap();
    document.apply(Operation::PutComment { comment: comment(4, "earlier") }).unwrap();
    let replaced = document.apply(Operation::PutComment { comment: comment(9, "changed") }).unwrap();
    assert_eq!(document.comments.iter().map(|c| c.note.text.as_str()).collect::<Vec<_>>(), ["earlier", "changed"]);
    assert_eq!(replaced, Operation::PutComment { comment: comment(9, "later") });
    assert_eq!(
        document.apply(Operation::RemoveComment { id: CommentId(5) }),
        Err(OperationError::NoComment(CommentId(5)))
    );
}

#[test]
fn what_cannot_be_applied_says_why_and_changes_nothing() {
    let (mut document, ids) = sample();
    let before = document.clone();
    let nowhere = BlockId(999);
    let existing = Block { id: ids[0], attrs: BlockAttrs::default(), kind: BlockKind::PageBreak };
    let cases = [
        (Operation::RemoveBlock { block: nowhere }, "the document has no block BlockId(999)"),
        (Operation::MoveBlock { block: ids[0], to: 4 }, "the rank 4 is past the end of a document of 4 blocks"),
        (Operation::InsertBlock { index: 0, block: existing }, "the document already has a block BlockId(1)"),
        (
            Operation::ReplaceText { block: ids[1], part: Part::Caption, start: 0, end: 0, with: Text::new() },
            "block BlockId(2) has no text Caption",
        ),
        (
            Operation::ReplaceText { block: ids[1], part: Part::Body, start: 5, end: 50, with: Text::new() },
            "the range 5..50 is not inside a text of length 10",
        ),
    ];
    for (operation, message) in cases {
        assert_eq!(document.apply(operation).unwrap_err().to_string(), message);
        assert_eq!(document, before);
    }
}

#[test]
fn a_transaction_is_applied_whole_or_not_at_all() {
    let (mut document, ids) = sample();
    let before = document.clone();
    // Splitting "Deep water" after "Deep": cut the end off, put it in a new paragraph.
    let tail = document.new_block(BlockAttrs::default(), paragraph(" water"));
    let cut = Operation::ReplaceText { block: ids[1], part: Part::Body, start: 4, end: 10, with: Text::new() };
    let split = Transaction {
        name: "Split".into(),
        operations: vec![cut.clone(), Operation::InsertBlock { index: 2, block: tail }],
    };
    let undo = document.apply_all(split).unwrap();
    assert_eq!(bodies(&document), ["Waves", "Deep", " water", "Shallow water"]);
    assert_eq!(undo.name, "Split");
    document.apply_all(undo).unwrap();
    assert_eq!(bodies(&document), bodies(&before));

    // The second operation fails: the first is taken back.
    let before = document.clone();
    let broken =
        Transaction { name: "Broken".into(), operations: vec![cut, Operation::RemoveBlock { block: BlockId(999) }] };
    assert_eq!(document.apply_all(broken), Err(OperationError::NoBlock(BlockId(999))));
    assert_eq!(document, before);
}

/// A random operation on the sample document: often valid, sometimes not.
fn operation(ids: Vec<BlockId>) -> impl Strategy<Value = Operation> {
    let block = proptest::sample::select(ids).boxed();
    let part = prop_oneof![Just(Part::Body), Just(Part::Caption), Just(Part::Cell { row: 0, column: 1 })];
    let text = "[a-z ]{0,4}".prop_map(|text| Text::plain(&text));
    prop_oneof![
        (block.clone(), part, 0..12usize, 0..6usize, text).prop_map(|(block, part, start, length, with)| {
            Operation::ReplaceText { block, part, start, end: start + length, with }
        }),
        (0..6usize, 100..104u64, "[a-z]{0,3}").prop_map(|(index, id, text)| {
            let block = Block { id: BlockId(id), attrs: BlockAttrs::default(), kind: paragraph(&text) };
            Operation::InsertBlock { index, block }
        }),
        block.clone().prop_map(|block| Operation::RemoveBlock { block }),
        (block.clone(), 0..5usize).prop_map(|(block, to)| Operation::MoveBlock { block, to }),
        (block.clone(), "[a-z]{0,3}").prop_map(|(block, text)| Operation::SetKind { block, kind: paragraph(&text) }),
        (block, any::<bool>()).prop_map(|(block, landscape)| {
            Operation::SetAttrs { block, attrs: BlockAttrs { landscape, ..BlockAttrs::default() } }
        }),
        "[a-z]{0,3}".prop_map(|language| Operation::SetMetadata {
            meta: Box::new(Metadata { language, ..Metadata::default() })
        }),
        (1..4u8).prop_map(|columns| {
            let mut layout = decker_layout::Layout::default();
            layout.page.columns = columns;
            Operation::SetLayout { layout: Box::new(layout) }
        }),
        (1..4u64, "[a-z]{0,3}").prop_map(|(id, text)| Operation::PutComment { comment: comment(id, &text) }),
        (1..4u64).prop_map(|id| Operation::RemoveComment { id: CommentId(id) }),
    ]
}

proptest! {
    #[test]
    fn undoing_every_operation_gives_the_document_back(operations in proptest::collection::vec(operation(sample().1), 0..12)) {
        let (mut document, _) = sample();
        let original = document.clone();
        let mut inverses = Vec::new();
        for operation in operations {
            let before = document.clone();
            match document.apply(operation) {
                Ok(inverse) => inverses.push(inverse),
                // An operation that is refused leaves the document as it was.
                Err(_) => prop_assert_eq!(&document, &before),
            }
        }
        for inverse in inverses.into_iter().rev() {
            document.apply(inverse).unwrap();
        }
        // Ids already given are not given again, so the counter may have moved; the
        // content is what must come back.
        prop_assert_eq!(document.blocks(), original.blocks());
        prop_assert_eq!(&document.comments, &original.comments);
        prop_assert_eq!(&document.meta, &original.meta);
    }
}
