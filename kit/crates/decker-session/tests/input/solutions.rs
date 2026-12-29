//! Solutions, which hold several blocks: what is typed, pasted and inserted there stays there, or a paper would
//! print it.

use decker_doc::Solutions;
use decker_session::PdfChoices;

use super::*;

/// How deep each block is.
fn depths(open: &OpenDocument) -> Vec<u8> {
    open.document().blocks().iter().map(|block| block.attrs.depth()).collect()
}

const PAPER: &str = "1.  Question.\n\n    ::: {.solution}\n    First.\n\n    Second.\n    :::\n\nEnd.\n";

#[test]
fn what_is_typed_and_pasted_in_a_solution_stays_in_it() {
    let (_place, mut open) = open(PAPER);
    assert_eq!(depths(&open), [0, 1, 2, 0]);
    caret_at(&mut open, 1, 3);
    press(&mut open, Key::Enter);
    assert_eq!(depths(&open), [0, 1, 2, 2, 0]);
    caret_at(&mut open, 3, 3);
    let text = "One.\n\n$$ x $$\n\nTwo.\n".to_string();
    assert!(open.input(Input::Paste { text, source: true }).expect("pasted"));
    let depths = depths(&open);
    assert_eq!((depths[0], depths[1], *depths.last().expect("a block")), (0, 1, 0));
    assert!(depths[2..depths.len() - 1].iter().all(|depth| *depth == 2), "{depths:?}");
    assert_eq!(open.document().as_printed().blocks().len(), 2);
}

#[test]
fn enter_in_the_empty_paragraph_that_ends_a_solution_leaves_it() {
    let (_place, mut open) = open(PAPER);
    caret_at(&mut open, 2, "Second.".len());
    press(&mut open, Key::Enter);
    assert_eq!(depths(&open), [0, 1, 2, 2, 0]);
    press(&mut open, Key::Enter);
    type_in(&mut open, "After");
    assert_eq!((depths(&open), bodies(&open)[3].as_str()), (vec![0, 1, 2, 1, 0], "After"));
}

#[test]
fn a_pdf_has_the_solutions_only_when_asked() {
    // More than a page of it.
    let solution = "So.\n\n".repeat(60);
    let (_place, mut open) = open(&format!("Question.\n\n::: {{.solution}}\n{solution}:::\n"));
    let engine = Engine::new();
    let pages = |open: &OpenDocument, solutions| {
        let choices = PdfChoices { solutions, ..PdfChoices::default() };
        open.pdf_and_pages(&engine, &choices).expect("there are pages").expect("a PDF").1
    };
    // The window has them; the file does not, unless it is asked.
    assert_eq!(open.view().page_count(), 2);
    assert_eq!((pages(&open, None), pages(&open, Some(Solutions::Show))), (1, 2));
    let mut meta = open.document().meta.clone();
    meta.solutions = Solutions::Show;
    open.run(decker_doc::edit::Command::SetMetadata(Box::new(meta)), None).expect("changed");
    open.refresh(&engine);
    assert_eq!((pages(&open, None), pages(&open, Some(Solutions::Hide))), (2, 1));
}
