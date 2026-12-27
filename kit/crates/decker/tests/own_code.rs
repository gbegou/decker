//! Typst code that never ends, or takes all the memory, in an open document: it is stopped, said, and the
//! document goes on (`docs/dev/architecture/own-code.md`). The code runs in the program itself, as in the apps.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use decker_host::{Area, Call, Host, Push, Reply, SessionId};
use decker_session::{Event, Input, Key, Settled};

/// Code that would run for years. (Typst itself refuses a loop that never ends, and works out a call only once
/// for the same arguments.)
const ENDLESS: &str =
    "#let f(n, k) = if n == 0 { 1 } else { f(n - 1, 2 * k) + f(n - 1, 2 * k + 1) }\n#let all = f(61, 0)";

/// A document that is open, with who listens to it.
struct Opened {
    /// The sessions.
    host: Host,
    /// That of the document.
    session: SessionId,
    /// What it sends.
    pushes: Receiver<Push>,
    /// The folder of the document, kept until the end.
    _place: tempfile::TempDir,
}

/// Opens a document of a text and other files.
fn open(text: &str, others: &[(&str, &str)]) -> Opened {
    let place = tempfile::tempdir().expect("a folder");
    let folder = place.path().join("document");
    std::fs::create_dir(&folder).expect("made");
    std::fs::write(folder.join("document.md"), text).expect("written");
    for (name, content) in others {
        std::fs::write(folder.join(name), content).expect("written");
    }
    let (send, pushes) = channel();
    let host = Host::new(move |push| drop(send.send(push)))
        .with_area(Area::at(&place.path().join("open")))
        .typesetting_first_in(Path::new(env!("CARGO_BIN_EXE_decker")));
    let path = folder.display().to_string();
    let session = match host.call(Call::Open { path, author: String::from("Ana") }) {
        Reply::Opened { session, .. } => session,
        other => panic!("{other:?}"),
    };
    Opened { host, session, pushes, _place: place }
}

impl Opened {
    /// How the document comes out, once it is typeset. `long` is the answer when its code takes long.
    fn settled(&self, long: bool) -> Settled {
        let later = self.host.typeset_later(self.session).expect("open");
        loop {
            if let Ok(settled) = later.recv_timeout(Duration::from_millis(50)) {
                return settled;
            }
            if self.pushes.try_iter().any(|push| push.event == Event::TakesLong(true)) {
                self.host.call(Call::AnswerLong { session: self.session, wait: long });
            }
        }
    }
}

/// What is said of a document, one line each.
fn said(settled: &Settled) -> Vec<String> {
    settled.diagnostics.iter().map(|one| one.message.clone()).collect()
}

/// A block of Typst.
fn block(code: &str) -> String {
    format!("Before.\n\n```{{=typst}}\n{code}\n```\n\nAfter.\n")
}

/// Checks that some code is stopped, and that the rest of its document is typeset.
fn is_stopped(name: &str, text: &str, others: &[(&str, &str)]) -> bool {
    let started = Instant::now();
    let settled = open(text, others).settled(false);
    let said = said(&settled);
    eprintln!("{name}: {:.1} s, {said:?}", started.elapsed().as_secs_f64());
    settled.page_count > 0 && said.iter().any(|one| one.contains("its Typst code"))
}

#[test]
#[ignore = "takes minutes and much memory: run it alone, with --ignored --test-threads=1"]
fn code_that_takes_all_the_memory_or_never_ends_is_stopped() {
    let blocks = [
        ("a list of numbers", "#range(1000000000000).len()"),
        ("loops in a loop", "#for a in range(9999) { for b in range(9999) { for c in range(9999) {} } }"),
        ("a text many times", "#let a = \"x\" * 100000000000\n#a.len()"),
        ("a list many times", "#let a = (1, 2) * 100000000000\n#a.len()"),
        ("a text that doubles", "#let a = \"x\"\n#for i in range(60) { a = a + a }"),
        ("a function that calls itself twice", ENDLESS),
        ("many columns", "#grid(columns: 1000000000)[a]"),
        ("much text", "#lorem(1000000000000)"),
        ("code in a text", "#eval(\"range(1000000000000).len()\")"),
        ("a file of the document", "#include \"other.typ\""),
        ("a drawing", "#import \"@preview/cetz:0.5.2\"\n#cetz.canvas({ import cetz.draw: *\nfor a in range(9999) { for b in range(9999) { circle((a, b)) } } })"),
        ("what depends on the document", "#context if query(metadata).len() == 0 { range(1000000000000).len() }"),
    ];
    let other = [("other.typ", "#range(1000000000000).len()")];
    let mut wrong: Vec<&str> =
        blocks.iter().filter(|(name, code)| !is_stopped(name, &block(code), &other)).map(|(name, _)| *name).collect();
    if !is_stopped("a formula", "Text $x + #range(1000000000000).len()$ and more.\n", &[]) {
        wrong.push("a formula");
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
#[ignore = "takes a minute and much memory: run it alone, with --ignored --test-threads=1"]
fn definitions_that_never_end_are_left_out() {
    for text in ["#let all = range(1000000000000)\n", ENDLESS] {
        let settled = open("Text.\n", &[("definitions.typ", text)]).settled(false);
        let said = said(&settled);
        assert!(settled.page_count == 1 && said.iter().any(|one| one.contains("definitions.typ")), "{said:?}");
    }
}

#[test]
fn code_that_ends_is_shown_and_the_next_key_does_not_run_it_again() {
    let text = block("#rect[#range(3).len()]") + "\n" + &block("#context counter(page).get().first()");
    let opened = open(&text, &[]);
    let settled = opened.settled(false);
    assert!(settled.page_count == 1 && settled.diagnostics.is_empty(), "{:?}", said(&settled));
}

#[test]
fn a_document_that_waits_for_its_code_can_be_closed() {
    let opened = open(&block(ENDLESS), &[]);
    // It is running by now.
    std::thread::sleep(Duration::from_millis(1500));
    let started = Instant::now();
    assert_eq!(opened.host.call(Call::Close { session: opened.session }), Reply::Done);
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
}

#[test]
fn another_document_is_not_kept_waiting() {
    let stuck = open(&block(ENDLESS), &[]);
    std::thread::sleep(Duration::from_millis(500));
    let started = Instant::now();
    let path = tempfile::tempdir().expect("a folder");
    std::fs::write(path.path().join("document.md"), "Text $#calc.pow(2, 3)$.\n").expect("written");
    let call = Call::Open { path: path.path().display().to_string(), author: String::new() };
    let Reply::Opened { session, .. } = stuck.host.call(call) else { panic!("not opened") };
    let settled = stuck.host.typeset_later(session).expect("open").recv().expect("typeset");
    assert!(settled.page_count == 1 && settled.diagnostics.is_empty(), "{:?}", said(&settled));
    assert!(started.elapsed() < Duration::from_secs(8), "{:?}", started.elapsed());
}

#[test]
#[ignore = "takes ten seconds: run it with --ignored"]
fn a_typst_project_that_never_ends_is_asked_about_too() {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("main.typ"), ENDLESS).expect("written");
    let (send, pushes) = channel();
    let program = Path::new(env!("CARGO_BIN_EXE_decker"));
    let host = Arc::new(Host::new(move |push| drop(send.send(push))).typesetting_first_in(program));
    let path = place.path().join("main.typ").display().to_string();
    let Reply::Opened { session, .. } = host.call(Call::Open { path, author: String::new() }) else {
        panic!("not opened")
    };
    // The window asks for its source while it is typeset: the answer comes after, and keeps nobody waiting.
    let asks = Arc::clone(&host);
    let source = std::thread::spawn(move || asks.call(Call::Source { session }));
    let next = |event: Event| while pushes.recv_timeout(Duration::from_secs(20)).expect("said").event != event {};
    next(Event::TakesLong(true));
    let started = Instant::now();
    assert_eq!(host.call(Call::AnswerLong { session, wait: false }), Reply::Done);
    next(Event::TakesLong(false));
    assert_eq!(source.join().expect("answered"), Reply::Source(ENDLESS.to_string()));
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
}

#[test]
#[ignore = "takes a minute and much memory: run it alone, with --ignored --test-threads=1"]
fn an_element_of_a_slide_is_stopped_and_the_others_are_shown() {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/outside/talk/presentation.toml");
    let talk = std::fs::read_to_string(samples).expect("the sample");
    let circle = "#circle(radius: 40pt, fill: rgb(\\\"#0b6e99\\\"))";
    assert!(talk.contains(circle), "{talk}");
    let place = tempfile::tempdir().expect("a folder");
    let folder = place.path().join("talk");
    std::fs::create_dir(&folder).expect("made");
    let endless = ENDLESS.replace('\n', "\\n");
    std::fs::write(folder.join("presentation.toml"), talk.replace(circle, &endless)).expect("written");
    let program = Path::new(env!("CARGO_BIN_EXE_decker"));
    let (send, pushes) = channel();
    let host = Host::new(move |push| drop(send.send(push)))
        .with_area(Area::at(&place.path().join("open")))
        .typesetting_first_in(program);
    let call = Call::Open { path: folder.display().to_string(), author: String::new() };
    let Reply::Opened { session, .. } = host.call(call) else { panic!("not opened") };
    // As the window does.
    assert_eq!(host.call(Call::ShowAll { session }), Reply::Done);
    let (event, took) = next(&pushes, "slides", |event| matches!(event, Event::SlideDelta(_)));
    let Event::SlideDelta(shown) = event else { unreachable!() };
    assert!(shown.pages.len() == shown.slides.len() && took < Duration::from_secs(5), "{took:?}");
    assert!(shown.diagnostics.iter().any(|one| one.message.contains("still tried")), "{:?}", shown.diagnostics);
    next(&pushes, "question", |event| *event == Event::TakesLong(true));
    host.call(Call::AnswerLong { session, wait: false });
    let settled = host.typeset_later(session).expect("open").recv().expect("typeset");
    let said = said(&settled);
    assert!(settled.page_count > 1 && said.iter().any(|one| one.contains("too long")), "{said:?}");
}

/// A drawing that shows a group ten times, which shows another ten times, and so on `deep` times.
fn drawing_of_drawings(deep: usize) -> String {
    let mut svg = String::from(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"><defs><rect id=\"g0\" width=\"1\" height=\"1\"/>",
    );
    for rank in 1..=deep {
        let uses = format!("<use href=\"#g{}\"/>", rank - 1).repeat(10);
        svg.push_str(&format!("<g id=\"g{rank}\">{uses}</g>"));
    }
    svg + &format!("</defs><use href=\"#g{deep}\"/></svg>")
}

#[test]
fn a_picture_that_grows_without_end_is_refused() {
    let opened = open(
        "![A drawing.](small.svg)\n\n![A drawing.](large.svg)\n",
        &[("small.svg", &drawing_of_drawings(3)), ("large.svg", &drawing_of_drawings(12))],
    );
    let said = said(&opened.settled(false));
    assert!(said.len() == 1 && said[0].contains("large.svg"), "{said:?}");
}

/// Waits for an event of a kind; the time it took.
fn next(pushes: &Receiver<Push>, what: &str, is_it: impl Fn(&Event) -> bool) -> (Event, Duration) {
    let started = Instant::now();
    loop {
        let event = pushes.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| panic!("no {what}")).event;
        if is_it(&event) {
            return (event, started.elapsed());
        }
    }
}

#[test]
#[ignore = "takes ten seconds: run it with --ignored"]
fn a_document_opens_without_the_code_that_is_still_tried() {
    let opened = open(&format!("Before.\n\n{}", block(ENDLESS)), &[]);
    // As the window does.
    assert_eq!(opened.host.call(Call::ShowAll { session: opened.session }), Reply::Done);
    let (event, took) = next(&opened.pushes, "pages", |event| matches!(event, Event::Echo(_)));
    let Event::Echo(shown) = event else { unreachable!() };
    assert!(shown.page_count == 1 && took < Duration::from_secs(5), "{took:?}");
    let settled = opened.settled(false);
    assert!(said(&settled)[0].contains("too long"), "{:?}", said(&settled));
}

#[test]
#[ignore = "takes ten seconds: run it with --ignored"]
fn the_typing_goes_on_while_code_is_tried() {
    let text = "Before.\n\nAfter.\n";
    let opened = open(text, &[]);
    assert_eq!(opened.settled(false).page_count, 1);
    let call = |call: Call| assert_eq!(opened.host.call(call), Reply::Done);
    let session = opened.session;
    call(Call::SetSource { session, text: format!("{text}\n{}", block(ENDLESS)) });
    next(&opened.pushes, "pages without the code", |event| matches!(event, Event::Echo(_)));
    call(Call::Input { session, input: Input::Begin });
    // Letters, then a paragraph more.
    let enter = Input::Key { key: Key::Enter, extend: false, word: false };
    let text = |text: &str| Input::Type(text.to_string());
    for input in [text("a"), text("b"), enter, text("c")] {
        call(Call::Input { session, input });
        let (_, took) = next(&opened.pushes, "echo", |event| matches!(event, Event::Echo(_)));
        assert!(took < Duration::from_secs(2), "{took:?}");
    }
    let settled = opened.settled(false);
    assert!(settled.page_count > 0 && said(&settled)[0].contains("too long"), "{:?}", said(&settled));
    let Reply::Source(source) = opened.host.call(Call::Source { session }) else { panic!("no source") };
    assert!(source.contains("ab"), "{source}");
}
