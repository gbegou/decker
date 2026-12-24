//! Going from change to change, and marking every place where words are found.

use decker_doc::edit::{Query, Scope};
use decker_session::{Input, OpenDocument, Selection};

use super::{caret_at, open};

/// Selects the next change and says what it covers: its block's rank and its offsets, and whether
/// the search went round.
fn step(open: &mut OpenDocument, forward: bool) -> (usize, usize, usize, bool) {
    let found = open.next_change(forward).expect("a change");
    match found.scope {
        Scope::Span(span) => {
            let rank = open.document().index_of(span.block).expect("a block");
            let at = |offset| decker_doc::Position { block: span.block, part: span.part.clone(), offset };
            let selection = Selection::Text { anchor: at(span.start), focus: at(span.end) };
            open.input(Input::Select(selection)).expect("selected");
            (rank, span.start, span.end, found.wrapped)
        }
        other => panic!("not a stretch of text: {other:?}"),
    }
}

#[test]
fn next_change_goes_through_the_changes_in_order_and_round() {
    let ins = "{.insertion author=\"Ben\"}";
    let del = "{.deletion author=\"Ben\"}";
    let (_place, mut open) = open(&format!("Deep [cold]{del}[warm]{ins} water.\n\nIt [never]{ins} moves.\n"));
    // With nothing selected, the first of the document or the last.
    assert!(!open.next_change(true).expect("a change").wrapped);
    caret_at(&mut open, 0, 0);
    // The words deleted and those in their place touch: both are gone to.
    assert_eq!(step(&mut open, true), (0, 5, 9, false));
    assert_eq!(step(&mut open, true), (0, 9, 13, false));
    assert_eq!(step(&mut open, true), (1, 3, 8, false));
    assert_eq!(step(&mut open, true), (0, 5, 9, true));
    assert_eq!(step(&mut open, false), (1, 3, 8, true));
    // From a caret between two changes, each way.
    caret_at(&mut open, 1, 0);
    assert_eq!(step(&mut open, false), (0, 9, 13, false));
    caret_at(&mut open, 1, 0);
    assert_eq!(step(&mut open, true), (1, 3, 8, false));
}

#[test]
fn a_document_without_changes_has_no_next_one() {
    let (_place, open) = open("Deep water.\n");
    assert_eq!(open.next_change(true), None);
}

#[test]
fn every_find_has_its_boxes_on_the_pages_asked_for() {
    let (_place, open) = open("A tank, two tanks.\n\n# The tank\n");
    let query = Query { words: "tank".into(), ..Query::default() };
    let boxes = open.found_boxes(&query, 0, 0);
    assert_eq!(boxes.len(), 3);
    assert!(boxes.iter().all(|spot| spot.page == 0 && spot.right > spot.left));
    assert!(boxes[0].right < boxes[1].left && boxes[1].bottom < boxes[2].top);
    assert!(open.found_boxes(&query, 1, 4).is_empty());
}
