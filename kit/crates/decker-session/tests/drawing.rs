//! A drawing of a document, from the outside: made, put in a figure, edited in its own
//! session, and shown again on the document's pages.

use decker_doc::{BlockKind, Figure, Picture};
use decker_session::{create_drawing, drawing_folder, Folder, Input, OpenDocument, OpenPresentation};
use decker_slides::edit::{Command, NewElement};
use decker_slides::{ElementKind, ShapeKind};
use decker_typeset::Engine;

/// A figure showing a picture.
fn figure(source: &str) -> BlockKind {
    let picture = Picture { source: source.into(), ..Picture::default() };
    BlockKind::Figure(Figure { pictures: vec![picture], ..Figure::default() })
}

/// The SVG of the first page of a document as last typeset.
fn first_page(open: &mut OpenDocument, engine: &Engine) -> Option<String> {
    let delta = open.refresh(engine);
    assert!(delta.diagnostics.iter().all(|said| said.code != "typeset.block"), "{:?}", delta.diagnostics);
    delta.pages.into_iter().find(|page| page.index == 0).map(|page| page.svg)
}

#[test]
fn a_drawing_is_edited_in_its_own_session_and_the_pages_show_it_after_it_is_saved() {
    let home = tempfile::tempdir().expect("a folder");
    let folder = Folder::create(&home.path().join("paper"), "On pumps").expect("made");
    let engine = Engine::new();
    let (mut document, _) = OpenDocument::open(folder.path(), "Ana").expect("opened");
    let source = create_drawing(&folder).expect("made");
    document.input(Input::PutBlock(Box::new(figure(&source)))).expect("put");
    let before = first_page(&mut document, &engine).expect("the first page is drawn");
    assert!(before.contains("<image"), "the drawing is a picture of the page");

    // Its own session: a rectangle is added, then the drawing is saved.
    let path = drawing_folder(&folder, &source).expect("the drawing is found");
    let (mut drawing, _) = OpenPresentation::open(&path, "Ana").expect("the drawing opens");
    let rectangle = Command::InsertElement { what: NewElement::Shape(ShapeKind::Rectangle), rect: None };
    drawing.run(rectangle).expect("a rectangle is added");
    drawing.save().expect("saved");

    // The document did not change, but its pages do: the drawing is drawn again.
    assert_eq!(document.revision(), 1);
    let after = first_page(&mut document, &engine).expect("the first page is drawn again");
    assert_ne!(before, after);

    // Undo in the drawing is the drawing's; undo in the document removes the figure and
    // leaves the drawing's file.
    assert!(drawing.undo().expect("undone"));
    assert!(document.undo(None).expect("undone").is_some());
    assert!(!document.document().blocks().iter().any(|block| matches!(block.kind, BlockKind::Figure(_))));
    assert!(drawing_folder(&folder, &source).is_some());
    let kinds: Vec<bool> = drawing.presentation().slides()[0]
        .elements
        .iter()
        .map(|element| matches!(element.kind, ElementKind::Shape(_)))
        .collect();
    assert!(kinds.is_empty(), "the rectangle is undone in the drawing: {kinds:?}");
}
