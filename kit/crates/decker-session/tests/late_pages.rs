//! Keys that go by lines (up, down, Home, End) pressed right after letters, before the pages show them: they
//! go where they would have gone on pages with those letters, and what is typed next goes there too.

use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use decker_corpus::long::{Filling, Long};
use decker_doc::{BlockId, BlockKind, Part, Position};
use decker_session::{Event, Input, Key, Request, Selection, Session, SlideInput, SlideRequest, SlideSession};
use decker_slides::edit::{Position as Place, Selection as Chosen};
use decker_typeset::Engine;

/// What a person does.
#[derive(Clone, Copy)]
enum Does {
    /// Types these letters.
    Types(&'static str),
    /// Presses a key.
    Press(Key),
    /// Presses a key with Shift.
    Shift(Key),
    /// Clicks in a slide, at this place of it.
    Click(f64, f64),
}

use Does::{Click, Press, Shift, Types};

/// More words than a line has room for.
const WORDS: &str = " and then many more words than there is room for on one line of a page, whatever its width is, \
                     so that the text goes on over the next lines and the caret is far from where it was before";

/// What is done with the caret at the end of a short text: every key after letters that move the ends of the lines.
const KEYS: [&[Does]; 6] = [
    &[Types(WORDS), Press(Key::LineStart), Types("[")],
    &[Types("s tried"), Press(Key::LineStart), Types("["), Press(Key::LineEnd), Types("]")],
    &[Types(WORDS), Press(Key::Up), Types("^"), Press(Key::LineEnd), Types("]")],
    &[Types(WORDS), Press(Key::Down), Types("^"), Press(Key::Up), Press(Key::LineEnd), Types("]")],
    &[Types(WORDS), Shift(Key::LineStart), Types("[")],
    &[Types("s"), Shift(Key::Up), Types("[")],
];

/// A document or a presentation, open on its thread.
trait Desk {
    /// Asks for what a person does.
    fn does(&self, what: Does);
    /// Waits until the pages are those of the text.
    fn rests(&self);
    /// Keeps the thread busy until what is given back is dropped, so that all that is asked meanwhile is there at once.
    fn holds(&self) -> std::sync::mpsc::Sender<()>;
    /// The text.
    fn text(&self) -> String;
}

/// An open document, its folder, and what it says.
#[expect(dead_code, reason = "the folder and the answers last as long as the session")]
struct Doc(Session, tempfile::TempDir, Receiver<Event>);

/// An open presentation, its folder, and what it says.
#[expect(dead_code, reason = "the folder and the answers last as long as the session")]
struct Talk(SlideSession, tempfile::TempDir, Receiver<Event>);

/// A key, as a document is asked for it.
fn key(key: Key, extend: bool) -> Input {
    Input::Key { key, extend, word: false }
}

impl Desk for Doc {
    fn does(&self, what: Does) {
        let letters = |letters: &str| letters.chars().map(|one| Input::Type(one.to_string())).collect();
        let inputs = match what {
            Types(words) => letters(words),
            Press(one) => vec![key(one, false)],
            Shift(one) => vec![key(one, true)],
            Click(x, y) => vec![Input::Click { page: 0, x, y, extend: false, count: 1 }],
        };
        inputs.into_iter().for_each(|input| self.0.send(Request::Input(input)));
    }

    fn rests(&self) {
        self.0.settle().expect("open");
    }

    fn holds(&self) -> std::sync::mpsc::Sender<()> {
        let (release, released) = channel::<()>();
        self.0.send(Request::Ask(Box::new(move |_| {
            let _ = released.recv();
        })));
        release
    }

    fn text(&self) -> String {
        self.0.ask(|open| open.source().expect("written")).expect("open")
    }
}

impl Desk for Talk {
    fn does(&self, what: Does) {
        let press = |key, extend| vec![SlideInput::Key { key, extend, word: false }];
        let inputs = match what {
            Types(words) => words.chars().map(|one| SlideInput::Type(one.to_string())).collect(),
            Press(one) => press(one, false),
            Shift(one) => press(one, true),
            Click(x, y) => vec![SlideInput::Click { x, y, extend: false, count: 1 }],
        };
        inputs.into_iter().for_each(|input| self.0.send(SlideRequest::Input(input)));
    }

    fn rests(&self) {
        self.0.settle().expect("open");
    }

    fn holds(&self) -> std::sync::mpsc::Sender<()> {
        let (release, released) = channel::<()>();
        self.0.send(SlideRequest::Ask(Box::new(move |_| {
            let _ = released.recv();
        })));
        release
    }

    fn text(&self) -> String {
        self.0.ask(|open| open.source().expect("written")).expect("open")
    }
}

/// Opens the document of a folder, with the caret at a place.
fn document(folder: tempfile::TempDir, at: impl Fn(&[decker_doc::Block]) -> Position) -> Doc {
    let (told, events) = channel();
    let listener = move |event| drop(told.send(event));
    let (session, _) = Session::open(folder.path(), "Ana", Arc::new(Engine::new()), listener).expect("opens");
    let blocks = session.ask(|open| open.document().blocks().to_vec()).expect("open");
    session.send(Request::Input(Input::Select(Selection::caret(at(&blocks)))));
    Doc(session, folder, events)
}

/// Opens the talk of a folder, with the caret at the end of a paragraph of the slide of this rank.
fn talk(folder: tempfile::TempDir, rank: usize, element: usize) -> Talk {
    let (told, events) = channel();
    let listener = move |event| drop(told.send(event));
    let (session, _) = SlideSession::open(folder.path(), "Ana", Arc::new(Engine::new()), listener).expect("opens");
    let at = move |open: &mut decker_session::OpenPresentation| {
        let element = &open.presentation().slides()[rank].elements[element];
        let length = element.kind.text(&decker_slides::Part::Paragraph(0)).expect("a text").len();
        Place::paragraph(element.id, 0, length)
    };
    let at = session.ask(at).expect("open");
    session.send(SlideRequest::Select(Chosen::caret(at)));
    Talk(session, folder, events)
}

/// Does the same with all the time the pages need, then all at once: the text must be the same.
fn is_the_same_at_once<D: Desk>(all: &[&[Does]], open: impl Fn() -> D) {
    for (rank, keys) in all.iter().enumerate() {
        let slow = open();
        for one in *keys {
            slow.rests();
            slow.does(*one);
        }
        let fast = open();
        fast.rests();
        let release = fast.holds();
        keys.iter().for_each(|one| fast.does(*one));
        drop(release);
        assert_eq!(fast.text(), slow.text(), "keys {rank}");
    }
}

/// The folder of a document with this text.
fn written(text: &str) -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("document.md"), text).expect("written");
    folder
}

#[test]
fn keys_by_lines_wait_for_the_letters_typed_before_them() {
    let text = "Load.\n\nThe next paragraph, of a line.\n";
    is_the_same_at_once(&KEYS, || document(written(text), |blocks| Position::body(blocks[0].id, 4)));
}

#[test]
fn the_caption_of_a_table_is_left_and_come_back_to_at_once() {
    let text = "Before.\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n: Load\n\nAfter.\n";
    let at = |blocks: &[decker_doc::Block]| Position { block: blocks[1].id, part: Part::Caption, offset: 4 };
    let desk = document(written(text), at);
    desk.rests();
    let release = desk.holds();
    for one in [Types("s"), Press(Key::Down), Press(Key::Up), Press(Key::LineEnd), Types(" tried.")] {
        desk.does(one);
    }
    drop(release);
    assert!(desk.text().contains(": Loads tried."), "{}", desk.text());
}

/// The folder of a long document.
fn long() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a folder");
    Long { filling: Filling::Thesis, pages: 9 }.write_to(folder.path()).expect("written");
    folder
}

/// The last paragraph of a document, and how long it is.
fn last(blocks: &[decker_doc::Block]) -> (BlockId, usize) {
    let is_paragraph = |block: &&decker_doc::Block| matches!(block.kind, BlockKind::Paragraph(_));
    let block = blocks.iter().rfind(is_paragraph).expect("one");
    (block.id, block.kind.text(&Part::Body).expect("its words").len())
}

#[test]
fn keys_by_lines_wait_for_the_letters_in_a_long_document() {
    is_the_same_at_once(&KEYS[1..4], || {
        document(long(), |blocks| {
            let (id, length) = last(blocks);
            Position::body(id, length)
        })
    });
}

#[test]
fn keys_by_lines_wait_for_the_whole_when_nothing_else_shows_the_letters() {
    // A note is not shown before the whole is typeset.
    is_the_same_at_once(&KEYS[1..3], || {
        let folder = long();
        let file = folder.path().join("document.md");
        let text = std::fs::read_to_string(&file).expect("read") + "\n\nThe end^[A note.] of it.\n";
        std::fs::write(file, text).expect("written");
        document(folder, |blocks| Position {
            block: last(blocks).0,
            part: Part::Note { of: Box::new(Part::Body), at: 7 },
            offset: 7,
        })
    });
}

#[test]
fn a_key_by_lines_pressed_while_a_long_document_opens_waits_for_its_pages() {
    let open = || {
        document(long(), |blocks| {
            let (id, length) = last(blocks);
            Position::body(id, length / 2)
        })
    };
    let slow = open();
    slow.rests();
    let fast = open();
    for desk in [&slow, &fast] {
        [Press(Key::LineEnd), Types("]"), Press(Key::Up), Types("^")].into_iter().for_each(|one| desk.does(one));
    }
    assert_eq!(fast.text(), slow.text());
}

#[test]
fn keys_by_lines_wait_for_the_letters_on_a_slide() {
    is_the_same_at_once(&KEYS, || {
        let folder = tempfile::tempdir().expect("a folder");
        decker_session::create_presentation(folder.path(), "Tides", "Ocean").expect("made");
        talk(folder, 0, 0)
    });
}

#[test]
fn a_click_in_the_letters_just_typed_waits_for_them_on_a_slide() {
    let place = || {
        let folder = tempfile::tempdir().expect("a folder");
        decker_session::create_presentation(folder.path(), "Tides", "Ocean").expect("made");
        talk(folder, 0, 0)
    };
    // Where the letters are once they are typed.
    let desk = place();
    desk.does(Types(" of the west and the east"));
    desk.rests();
    let caret = desk.0.ask(|open| open.shown().text.and_then(|text| text.caret)).expect("open").expect("a caret");
    let middle = f64::midpoint(caret.top, caret.bottom);
    let click = Click(caret.x - 60.0, middle);
    let after = Click(caret.x + 60.0, middle);
    let all: [&[Does]; 2] = [
        &[Types(" of the west and the east"), click, Types("^")],
        &[Types(" of the west"), Types(" and the east"), after, Types("]")],
    ];
    is_the_same_at_once(&all, place);
}

#[test]
fn keys_by_lines_wait_for_the_letters_in_a_long_talk() {
    is_the_same_at_once(&KEYS[1..4], || {
        let folder = tempfile::tempdir().expect("a folder");
        decker_corpus::talk::write_to(40, folder.path()).expect("written");
        talk(folder, 20, 1)
    });
}

#[test]
fn without_pages_of_the_text_the_keys_go_by_its_ends_and_to_the_texts_beside_it() {
    // Typed in and not typeset again, as when Typst refuses the document: nothing says where the lines end.
    let folder = written("One.\n\nTwo.\n\nThree.\n");
    let (mut open, _) = decker_session::OpenDocument::open(folder.path(), "Ana").expect("opens");
    open.refresh(&Engine::new());
    let two = open.document().blocks()[1].id;
    open.input(Input::Select(Selection::caret(Position::body(two, 3)))).expect("selected");
    for input in [
        Input::Type(" words".into()),
        key(Key::LineEnd, false),
        Input::Type("]".into()),
        key(Key::Down, false),
        Input::Type("^".into()),
        key(Key::Up, false),
        Input::Type("v".into()),
    ] {
        open.input(input).expect("done");
    }
    assert_eq!(open.source().expect("written"), "One.\n\nTwo words.\\]v\n\n\\^Three.\n");
}
