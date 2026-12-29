//! Numbers that wait: a document whose numbers of sections, formulas and figures are brought up to
//! date when somebody asks, or when it is written in another format.

use std::sync::Arc;

use decker_doc::edit::Command;
use decker_doc::{BlockKind, Heading};
use decker_session::{OpenDocument, PdfChoices, Request, Session, DOCUMENT_FILE};
use decker_text::Text;
use decker_typeset::Engine;

/// Two sections, with a reference to the second.
const PAPER: &str = "+++\nnumbers_on_demand = true\n+++\n\n# One\n\nSee @sec:two.\n\n# Two {#sec:two}\n\nDeep.\n";

/// The same with chapters: long enough to be typeset by parts.
fn thesis() -> String {
    let words = "The water is deep and the tide is slow. ".repeat(400);
    let chapter = |name: &str, more: &str| format!("# {name} {{#sec:{name}}}\n\n{more}\n\n{words}\n\n");
    let chapters = [chapter("One", "Start."), chapter("Two", "Then @sec:Two."), chapter("Three", "End of @sec:Three.")];
    let header = "+++\nnumbers_on_demand = true\n\n[layout.headings]\nchapters = true\n+++\n\n";
    format!("{header}{}", chapters.concat())
}

/// An open document, its thread, and its folder.
struct Desk {
    session: Session,
    engine: Arc<Engine>,
    _place: tempfile::TempDir,
}

impl Desk {
    fn open(text: &str) -> Desk {
        let place = tempfile::tempdir().expect("a folder");
        std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("written");
        let engine = Arc::new(Engine::new());
        let (session, _) = Session::open(place.path(), "Ana", Arc::clone(&engine), |_| {}).expect("opens");
        Desk { session, engine, _place: place }
    }

    /// Runs a command.
    fn run(&self, command: Command) {
        self.session.send(Request::Run { command, before: None });
    }

    /// Puts a section before all the others.
    fn begin_with(&self, title: &str) {
        let heading = Heading { level: 1, text: Text::plain(title), ..Heading::default() };
        let kind = Box::new(BlockKind::Heading(heading));
        self.run(Command::InsertBlock { after: None, kind, continues: false, deeper: None });
    }

    /// The words of the pages, and whether they say that their numbers are old.
    fn pages(&self) -> (String, bool) {
        let settled = self.session.settle().expect("open");
        let words = self.session.ask(|open: &OpenDocument| {
            let compiled = open.view().compiled()?;
            Some((0..compiled.page_count()).filter_map(|page| compiled.page_text(page)).collect::<Vec<_>>().join("\n"))
        });
        (words.flatten().expect("pages"), settled.old_numbers)
    }
}

#[test]
fn an_edit_leaves_the_numbers_and_the_update_brings_them_up_to_date() {
    let desk = Desk::open(PAPER);
    let (words, old) = desk.pages();
    assert!(words.contains("See Section 2.") && !old, "{words}");

    desk.begin_with("Zero");
    let (words, old) = desk.pages();
    assert!(words.contains("• Zero") && words.contains("1 One") && words.contains("See Section 2.") && old, "{words}");

    desk.session.send(Request::UpdateNumbers);
    let (words, old) = desk.pages();
    assert!(words.contains("1 Zero") && words.contains("2 One") && words.contains("See Section 3.") && !old, "{words}");

    // Undone, the numbers are those of the update again: nobody asked for others.
    desk.session.send(Request::Undo(None));
    let (words, old) = desk.pages();
    assert!(words.contains("2 One") && words.contains("See Section 3.") && old, "{words}");
}

#[test]
fn a_document_that_stops_waiting_has_right_numbers_at_once() {
    let desk = Desk::open(PAPER);
    assert!(!desk.pages().1);
    desk.begin_with("Zero");
    assert!(desk.pages().1);
    desk.run(Command::SetNumbersOnDemand(false));
    let (words, old) = desk.pages();
    assert!(words.contains("1 Zero") && words.contains("See Section 3.") && !old, "{words}");
    // An update of a document whose numbers follow does nothing.
    desk.session.send(Request::UpdateNumbers);
    assert!(!desk.pages().1);
    // Waiting starts from the numbers there are.
    desk.run(Command::SetNumbersOnDemand(true));
    let (words, old) = desk.pages();
    assert!(words.contains("1 Zero") && !old, "{words}");
}

#[test]
fn with_chapters_the_one_in_hand_is_right_and_the_others_wait() {
    let desk = Desk::open(&thesis());
    let (words, old) = desk.pages();
    assert!(words.contains("Then Chapter 2.") && words.contains("End of Chapter 3.") && !old);

    desk.begin_with("Zero");
    let (words, old) = desk.pages();
    assert!(old && !words.contains('•'));
    assert!(words.contains("End of Chapter 3."), "a chapter nobody edited waits");

    desk.session.send(Request::UpdateNumbers);
    let (words, old) = desk.pages();
    assert!(words.contains("Then Chapter 3.") && words.contains("End of Chapter 4.") && !old);
}

#[test]
fn a_pdf_has_the_right_numbers_whatever_the_pages_say() {
    let desk = Desk::open(PAPER);
    assert!(!desk.pages().1);
    desk.begin_with("Zero");
    assert!(desk.pages().1);
    let engine = Arc::clone(&desk.engine);
    let made = desk.session.ask(move |open| open.pdf(&engine, &PdfChoices::default())).flatten();
    let made = decker_papers::pdf::Paper::read(made.expect("pages").expect("a PDF")).expect("read back");
    let words = made.text(0..made.pages()).join("\n");
    assert!(words.contains("1 Zero") && words.contains("See Section 3.") && !words.contains('•'), "{words}");
    // The pages of the window are left as they were.
    assert!(desk.pages().1);
}
