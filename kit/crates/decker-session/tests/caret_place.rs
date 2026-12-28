//! Where the caret is drawn: at the end of a line that goes on, and before a citation with words of its own.

use decker_doc::Position;
use decker_session::{
    create_presentation, Input, Key, OpenDocument, OpenPresentation, Selection, Shown, SlideInput, DOCUMENT_FILE,
};
use decker_slides::edit::{Position as Place, Selection as Chosen};
use decker_typeset::{Caret, Engine};

/// Long words, which are cut at the ends of the lines, and short ones.
const LONG: &str = "The characteristic internationalization of thermodynamic representations is notwithstanding a \
                    considerable approximation of multidimensional concentrations, and it was not so in the old days: \
                    experimentalists systematically underestimated uncertainties, whose interpretation is \
                    extraordinarily disproportionate to the simplifications of phenomenological considerations.";

/// Opens a document with this text and these other files, typeset.
fn document(text: &str, others: &[(&str, &str)]) -> (tempfile::TempDir, OpenDocument) {
    let folder = tempfile::tempdir().expect("a folder");
    for (name, text) in others.iter().chain([&(DOCUMENT_FILE, text)]) {
        std::fs::write(folder.path().join(name), text).expect("written");
    }
    let (mut open, _) = OpenDocument::open(folder.path(), "Ana").expect("opens");
    open.refresh(&Engine::new());
    (folder, open)
}

/// The caret as it is drawn, and where it is in its text.
fn drawn(shown: &Shown) -> (Caret, usize) {
    (shown.caret.expect("a caret"), shown.selection.focus().expect("in a text").offset)
}

/// Whether two carets are on the same line.
fn beside(one: &Caret, other: &Caret) -> bool {
    one.page == other.page && (one.top - other.top).abs() < 1.0
}

#[test]
fn the_end_key_stays_on_its_line_and_down_goes_to_the_next() {
    let (_folder, mut open) = document(&format!("{LONG}\n\n{LONG}\n"), &[]);
    let block = open.document().blocks()[0].id;
    let key = |key| Input::Key { key, extend: false, word: false };
    let (mut cut, mut lines) = (0, Vec::new());
    for offset in 0..=LONG.len() {
        open.input(Input::Select(Selection::caret(Position::body(block, offset)))).expect("selected");
        let (from, _) = drawn(&open.shown());
        open.input(key(Key::LineEnd)).expect("pressed");
        let (end, at) = drawn(&open.shown());
        assert!(beside(&from, &end) && end.x >= from.x - 0.01, "from {offset} to {at}: {from:?}, {end:?}");
        // Pressed again, it stays; Home goes back to the start of this line, and down to the next one.
        open.input(key(Key::LineEnd)).expect("pressed");
        assert_eq!(drawn(&open.shown()), (end, at));
        open.input(key(Key::Down)).expect("pressed");
        let (below, _) = drawn(&open.shown());
        assert!(below.top > end.top + 5.0 && below.top < end.top + 45.0, "{end:?}, {below:?}");
        open.input(key(Key::Up)).expect("pressed");
        assert!(beside(&drawn(&open.shown()).0, &end));
        open.input(key(Key::LineEnd)).expect("pressed");
        open.input(key(Key::LineStart)).expect("pressed");
        assert!(beside(&drawn(&open.shown()).0, &end));
        if !lines.contains(&at) {
            lines.push(at);
            cut +=
                usize::from(LONG[..at].ends_with(char::is_alphabetic) && LONG[at..].starts_with(char::is_alphabetic));
            // A click right of the line stays on it.
            let (x, y) = (end.x + 40.0, f64::midpoint(end.top, end.bottom));
            open.input(Input::Click { page: end.page, x, y, extend: false, count: 1 }).expect("clicked");
            assert!(beside(&drawn(&open.shown()).0, &end), "a click after {at}");
        }
    }
    assert!(lines.len() > 3 && cut > 0, "{lines:?}, {cut} of them in a word");
}

#[test]
fn what_is_typed_after_the_end_key_goes_at_the_end_of_the_line() {
    let words = "word ".repeat(60);
    let (_folder, mut open) = document(&words, &[]);
    let block = open.document().blocks()[0].id;
    open.input(Input::Select(Selection::caret(Position::body(block, 2)))).expect("selected");
    open.input(Input::Key { key: Key::LineEnd, extend: false, word: false }).expect("pressed");
    let (end, at) = drawn(&open.shown());
    open.input(Input::Type("s".into())).expect("typed");
    open.refresh(&Engine::new());
    assert!(open.source().expect("written").contains("words word"));
    let (after, then) = drawn(&open.shown());
    assert!(then == at + 1 && beside(&end, &after), "{end:?}, {after:?}");
}

#[test]
fn the_caret_before_a_citation_is_before_its_words() {
    let bib = "@book{pett, author = {Pett, Ada}, title = {Beds}, year = {2001}, publisher = {P}}\n";
    let text =
        "+++\nbibliography = [\"works.bib\"]\n+++\n\nPacked less tightly [see also @pett, p. 41]. In our column.\n";
    let (_folder, mut open) = document(text, &[("works.bib", bib)]);
    let block = open.document().blocks()[0].id;
    let mut at = |offset| {
        open.input(Input::Select(Selection::caret(Position::body(block, offset)))).expect("selected");
        drawn(&open.shown()).0
    };
    let (before, citation, after) = (at(19), at(20), at(21));
    // Before the words: a space after "tightly", and not further. After the citation, past its bracket.
    assert!(citation.x - before.x < 6.0, "{before:?}, {citation:?}");
    assert!(after.x - citation.x > 60.0, "{citation:?}, {after:?}");
}

#[test]
fn the_end_key_stays_on_its_line_on_a_slide() {
    let folder = tempfile::tempdir().expect("a folder");
    create_presentation(folder.path(), "Tides", "Ocean").expect("made");
    let (mut open, _) = OpenPresentation::open(folder.path(), "Ana").expect("opens");
    let title = open.presentation().slides()[0].elements[0].id;
    open.select(&Chosen::caret(Place::paragraph(title, 0, 5)));
    open.input(SlideInput::Type(format!(" {LONG}"))).expect("typed");
    open.refresh(&Engine::new());
    let key = |key| SlideInput::Key { key, extend: false, word: false };
    let caret = |open: &mut OpenPresentation| open.shown().text.and_then(|text| text.caret).expect("a caret");
    for offset in 0..=LONG.len() {
        open.select(&Chosen::caret(Place::paragraph(title, 0, offset)));
        let from = caret(&mut open);
        for _ in 0..2 {
            open.input(key(Key::LineEnd)).expect("pressed");
            let end = caret(&mut open);
            assert!(beside(&from, &end) && end.x >= from.x - 0.01, "from {offset}: {from:?}, {end:?}");
        }
        open.input(key(Key::LineStart)).expect("pressed");
        assert!(beside(&from, &caret(&mut open)), "home from {offset}");
    }
}
