//! A picture of a document or a presentation that someone replaces on the disk while it is open: the pages
//! show the new one at once. And the pictures of the pages made for the size a window shows them at.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use decker_doc::{BlockKind, Figure, Picture};
use decker_session::{
    create_drawing, create_presentation, drawing_folder, Event, Folder, Input, OpenDocument, OpenPresentation, Outside,
    Request, Session, SlideRequest, SlideSession, DOCUMENT_FILE,
};
use decker_slides::edit::{Command, NewElement};
use decker_typeset::Engine;
use image::{Rgb, RgbImage};

/// Writes a picture of one color, as a program that draws a plot again does.
fn paint(file: &Path, color: [u8; 3]) {
    let side = |file: &Path| RgbImage::from_pixel(600, 400, Rgb(color)).save(file).expect("the picture is written");
    let before = std::fs::metadata(file).and_then(|data| data.modified()).ok();
    side(file);
    // A disk whose clock has wide ticks could give both the same date.
    while before.is_some() && std::fs::metadata(file).and_then(|data| data.modified()).ok() == before {
        std::thread::sleep(Duration::from_millis(5));
        side(file);
    }
}

/// Waits for what an event gives, among those a session sends by itself.
fn until<T>(received: &Receiver<Event>, wanted: impl Fn(Event) -> Option<T>) -> T {
    loop {
        if let Some(found) = wanted(received.recv_timeout(Duration::from_secs(60)).expect("the session goes on")) {
            return found;
        }
    }
}

/// The drawing of the first page an event brings with a picture in it.
fn page_with_picture(event: Event) -> Option<String> {
    let pages: Vec<String> = match event {
        Event::Delta(delta) => delta.pages.into_iter().map(|page| page.svg).collect(),
        Event::Pages(pages) => pages.into_iter().map(|page| page.svg).collect(),
        Event::SlideDelta(delta) => delta.pages.into_iter().map(|page| page.page.svg).collect(),
        _ => Vec::new(),
    };
    pages.into_iter().find(|svg| svg.contains("<image"))
}

/// A document that shows `plot.png`, in a session, and what it sends.
fn document(place: &Path) -> (Session, Receiver<Event>) {
    paint(&place.join("plot.png"), [200, 30, 30]);
    std::fs::write(place.join(DOCUMENT_FILE), "Before.\n\n![A plot](plot.png){width=80%}\n").expect("written");
    let (events, received) = channel();
    let tell = move |event| drop(events.send(event));
    let (session, _) = Session::open(place, "Ana", Arc::new(Engine::new()), tell).expect("it opens");
    (session, received)
}

#[test]
fn a_picture_replaced_on_the_disk_shows_on_the_pages_at_once() {
    let place = tempfile::tempdir().expect("a folder");
    let (_session, received) = document(place.path());
    let before = until(&received, page_with_picture);
    paint(&place.path().join("plot.png"), [30, 30, 200]);
    // Nothing is asked of the session: it looks by itself.
    let after = until(&received, page_with_picture);
    assert!(before != after);
}

#[test]
fn a_picture_replaced_on_the_disk_shows_on_the_slides_at_once() {
    let place = tempfile::tempdir().expect("a folder");
    create_presentation(place.path(), "Tides", "Ocean").expect("made");
    paint(&place.path().join("plot.png"), [200, 30, 30]);
    let (events, received) = channel();
    let tell = move |event| drop(events.send(event));
    let (session, _) = SlideSession::open(place.path(), "Ana", Arc::new(Engine::new()), tell).expect("it opens");
    let what = NewElement::Picture { source: "plot.png".into(), size: None };
    session.send(SlideRequest::Run(Command::InsertElement { what, rect: None }));
    let before = until(&received, page_with_picture);
    paint(&place.path().join("plot.png"), [30, 30, 200]);
    let after = until(&received, page_with_picture);
    assert!(before != after);
}

#[test]
fn a_look_tells_a_replaced_picture_once_and_one_that_comes() {
    let place = tempfile::tempdir().expect("a folder");
    let file = place.path().join("plot.png");
    std::fs::write(place.path().join(DOCUMENT_FILE), "![A plot](plot.png)\n").expect("written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("it opens");
    let engine = Engine::new();
    open.refresh(&engine);
    assert_eq!(open.look_outside(), Outside::Nothing);
    paint(&file, [200, 30, 30]);
    assert_eq!(open.look_outside(), Outside::Companions, "it was not there, and is");
    assert_eq!(open.look_outside(), Outside::Nothing);
    open.refresh(&engine);
    paint(&file, [30, 30, 200]);
    assert_eq!(open.look_outside(), Outside::Companions);
    assert_eq!(open.look_outside(), Outside::Nothing);
}

#[test]
fn a_picture_replaced_in_a_drawing_shows_on_the_pages_of_the_document() {
    let home = tempfile::tempdir().expect("a folder");
    let folder = Folder::create(&home.path().join("paper"), "On pumps").expect("made");
    let (mut open, _) = OpenDocument::open(folder.path(), "Ana").expect("it opens");
    let source = create_drawing(&folder).expect("made");
    let path = drawing_folder(&folder, &source).expect("the drawing is found");
    paint(&path.join("photo.png"), [200, 30, 30]);
    let (mut drawing, _) = OpenPresentation::open(&path, "Ana").expect("the drawing opens");
    let what = NewElement::Picture { source: "photo.png".into(), size: None };
    drawing.run(Command::InsertElement { what, rect: None }).expect("put");
    drawing.save().expect("saved");
    let picture = Picture { source, ..Picture::default() };
    let figure = BlockKind::Figure(Figure { pictures: vec![picture], ..Figure::default() });
    open.input(Input::PutBlock(Box::new(figure))).expect("put");

    let engine = Engine::new();
    let before = open.refresh(&engine).pages;
    assert_eq!(open.look_outside(), Outside::Nothing);
    paint(&path.join("photo.png"), [30, 30, 200]);
    assert_eq!(open.look_outside(), Outside::Companions);
    let after = open.refresh(&engine).pages;
    assert!(!after.is_empty() && after[0].svg != before[0].svg, "the drawing is drawn again");
}

#[test]
fn the_pictures_of_the_pages_are_made_for_the_size_they_are_shown_at() {
    let place = tempfile::tempdir().expect("a folder");
    let (session, received) = document(place.path());
    // How many pixels wide the picture of a page is.
    let pixels = |svg: &str| {
        let start = svg.find("base64,").expect("a picture") + "base64,".len();
        let end = svg[start..].find('"').expect("its end");
        let bytes = base64::Engine::decode(&base64::prelude::BASE64_STANDARD, &svg[start..start + end]).expect("read");
        image::load_from_memory(&bytes).expect("a picture").width()
    };
    assert_eq!(pixels(&until(&received, page_with_picture)), 600, "whole, as no window said how large it is");
    session.send(Request::Look { first: 0, last: 0, scale: Some(0.5) });
    let small = pixels(&until(&received, page_with_picture));
    assert!((120..300).contains(&small), "{small} pixels");
    // A sharper view asks it again, and one that is larger than the picture has it whole.
    session.send(Request::Look { first: 0, last: 0, scale: Some(1.0) });
    assert!(pixels(&until(&received, page_with_picture)).abs_diff(2 * small) <= 2);
    session.send(Request::Look { first: 0, last: 0, scale: Some(4.0) });
    assert_eq!(pixels(&until(&received, page_with_picture)), 600);
}
