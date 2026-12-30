//! What must stay fast as a document grows: a key in a paper of a hundred pages, opening it,
//! a thesis of more than two hundred, one of three hundred in chapter files, and a talk of two
//! hundred slides.
//!
//! Two times are held for a key: until it is **shown** (the first event that brings it, which must
//! not depend on the length), and until the pages have **settled** (typeset whole).
//!
//! The budgets are several times what is measured (the numbers are in `docs/dev/speed.md`): they
//! catch what makes each key cost the whole document again, not a slow machine. A build for tests
//! is many times slower: there the paper, the thesis and the talk are shorter, and the budgets wide; the real ones are held in the CI, by a release
//! build. To see the times:
//! `cargo test --release -p decker-host --test budgets -- --nocapture`.

use std::fmt::Write;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use decker_corpus::long::{Filling, Long};
use decker_doc::edit::Command;
use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

mod place;

/// One test at a time: two that measure together would measure each other.
static ALONE: Mutex<()> = Mutex::new(());

/// Waits for the other tests of this file to end.
fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A budget: `release` milliseconds in a release build, `tests` in a build for tests.
fn budget(release: u64, tests: u64) -> Duration {
    Duration::from_millis(if cfg!(debug_assertions) { tests } else { release })
}

/// How much there is of something: `release` in a release build, `tests` in a build for tests.
fn size(release: usize, tests: usize) -> usize {
    if cfg!(debug_assertions) {
        tests
    } else {
        release
    }
}

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, kind: &str, value: Value) -> Value {
    let call: Call = serde_json::from_value(json!({"type": kind, "value": value})).expect("a call the host knows");
    let reply = serde_json::to_value(host.call(call)).expect("a reply is JSON");
    assert_ne!(reply["type"], "Failed", "{kind}: {reply}");
    reply
}

/// A host whose pushes are read from a channel, as JSON.
fn host() -> (Host, Receiver<Value>) {
    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
    })
    .with_area(place::away());
    (host, received)
}

/// Waits for an event of one of these kinds at a revision and gives what it holds.
fn wait(received: &Receiver<Value>, kinds: &[&str], revision: u64) -> Value {
    loop {
        let push = received.recv_timeout(Duration::from_secs(300)).expect("the session pushes");
        let event = &push["event"];
        if event["type"].as_str().is_some_and(|kind| kinds.contains(&kind)) && event["value"]["revision"] == revision {
            return event["value"].clone();
        }
    }
}

/// Waits for what first shows a revision in the window: a page typeset, or a part of one.
fn shown(received: &Receiver<Value>, revision: u64) -> Value {
    wait(received, &["Echo", "Delta", "SlideDelta"], revision)
}

/// Waits for the pages of a revision, typeset whole.
fn settled(received: &Receiver<Value>, revision: u64) -> Value {
    wait(received, &["Delta"], revision)
}

/// A paper of about a hundred pages (fewer in a build for tests): sections, formulas, a table in each, references.
fn long_paper() -> String {
    let mut text = String::from("+++\ntitle = \"Long\"\n+++\n\n");
    let words = "The waves of the tank are measured at each step and compared with the theory of long waves. ";
    for section in 1..=size(70, 14) {
        let _ = write!(text, "# Section {section} {{#sec:s{section}}}\n\n");
        for part in 1..=5 {
            let _ = write!(text, "{}See @eq:e{section}-{part} and @sec:s{section}.\n\n", words.repeat(9));
            let _ = write!(
                text,
                "$$ c_{part} = sqrt(g h_{part}) + integral_0^1 f(x) dif x $$ {{#eq:e{section}-{part}}}\n\n"
            );
        }
        let _ = write!(text, "| Run | Depth |\n|---|---|\n| 1 | 0.1 |\n| 2 | 0.2 |\n\n: Runs. {{#tab:t{section}}}\n\n");
    }
    text
}

#[test]
fn a_key_in_a_paper_of_a_hundred_pages_shows_within_the_budget() {
    let _alone = alone();
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("document.md"), long_paper()).expect("written");
    let (host, received) = host();
    let started = Instant::now();
    call(&host, "Open", json!({"path": place.path(), "author": "Ana"}));
    shown(&received, 0);
    let first = started.elapsed();
    let whole = settled(&received, 0);
    let opening = started.elapsed();
    let count = whole["page_count"].as_u64().unwrap_or_default();
    assert!(count >= size(90, 18) as u64, "{count} pages");

    // In the middle of the paper, a word: each letter waits for its page, as slow typing does.
    let outline = call(&host, "Outline", json!({"session": 1}));
    let block = outline["value"][size(35, 7)]["block"].as_u64().expect("a section") + 1;
    let caret = json!({"block": block, "part": {"type": "Body"}, "offset": 10});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    call(&host, "Input", json!({"session": 1, "input": select}));
    let mut times = Vec::new();
    for (rank, letter) in "observation".chars().enumerate() {
        let started = Instant::now();
        call(&host, "Input", json!({"session": 1, "input": {"type": "Type", "value": letter}}));
        let echo = shown(&received, rank as u64 + 1);
        times.push(started.elapsed());
        // Only what changed travels to the window, not the hundred pages.
        let sent = ["pages", "patches"].iter().filter_map(|part| echo[*part].as_array()).map(Vec::len).sum::<usize>();
        assert!((1..=3).contains(&sent), "one letter sent {sent} pages");
    }
    let started = Instant::now();
    settled(&received, times.len() as u64);
    let settling = started.elapsed();
    times.sort();
    let typical = times[times.len() / 2];
    println!(
        "{count} pages: first shown in {first:?}, all in {opening:?}; a key shows in {typical:?} (longest {:?}), \
         settles in {settling:?}",
        times[times.len() - 1]
    );
    assert!(first < budget(2_000, 20_000), "the first pages took {first:?}");
    assert!(opening < budget(15_000, 90_000), "opening took {opening:?}");
    assert!(typical < budget(150, 1_500), "a key took {typical:?} to show");
    assert!(settling < budget(3_000, 15_000), "the pages took {settling:?} to settle");
}

/// Types a letter and gives the time until the pages have settled.
fn letter(host: &Host, received: &Receiver<Value>, revision: u64) -> Duration {
    let started = Instant::now();
    call(host, "Input", json!({"session": 1, "input": {"type": "Type", "value": "a"}}));
    settled(received, revision);
    started.elapsed()
}

/// The revision a document is at once it was timed.
const LAST: u64 = 8;

/// What was timed in a long document.
struct Timed {
    /// Its pages.
    count: usize,
    /// Until all of them are there.
    opening: Duration,
    /// Until a letter in the middle has settled, for five letters, the shortest time first.
    letters: Vec<Duration>,
    /// Until a formula there has, the shortest time of three.
    formula: Duration,
}

/// The memory the system counts for this program, in megabytes; `None` when it does not say. It is only
/// printed: what it is depends on how the system gives memory, and on the tests that ran before.
fn memory() -> Option<u64> {
    let id = std::process::id().to_string();
    let filter = format!("PID eq {id}");
    let (program, arguments) = if cfg!(windows) {
        ("tasklist", vec!["/FI", &filter, "/FO", "CSV", "/NH"])
    } else {
        ("ps", vec!["-o", "rss=", "-p", &id])
    };
    let said = std::process::Command::new(program).args(arguments).output().ok()?;
    let said = String::from_utf8_lossy(&said.stdout).into_owned();
    // Windows: "budgets.exe","4242","Console","1","1,234,567 K". The others: 1234567.
    let last = said.trim().rsplit("\",\"").next()?;
    let digits: String = last.chars().filter(char::is_ascii_digit).collect();
    Some(digits.parse::<u64>().ok()? / 1024)
}

/// Prints the memory held at some moment.
fn print_memory(when: &str) {
    match memory() {
        Some(held) => println!("memory held {when}: {held} MB"),
        None => println!("memory held {when}: not known"),
    }
}

/// Opens a document as a window does, types in the middle, and adds a formula there: every one after
/// it has another number.
fn timed(host: &Host, received: &Receiver<Value>, path: &std::path::Path) -> Timed {
    let started = Instant::now();
    call(host, "Open", json!({"path": path, "author": "Ana"}));
    // As a window does: the pictures of the other pages are made when they are looked at.
    call(host, "Look", json!({"session": 1, "first": 0, "last": 2}));
    let whole = settled(received, 0);
    let opening = started.elapsed();
    let count = usize::try_from(whole["page_count"].as_u64().unwrap_or_default()).expect("a number");

    // A letter in a chapter of the middle: no number changes.
    let outline = call(host, "Outline", json!({"session": 1}));
    let titles = outline["value"].as_array().expect("a list");
    let block = titles[titles.len() / 2]["block"].as_u64().expect("a section") + 1;
    let caret = json!({"block": block, "part": {"type": "Body"}, "offset": 4});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    call(host, "Input", json!({"session": 1, "input": select}));
    call(host, "Look", json!({"session": 1, "first": count / 2 - 1, "last": count / 2 + 1}));
    let mut letters: Vec<Duration> = (1..=5).map(|revision| letter(host, received, revision)).collect();
    letters.sort();

    let equation =
        decker_doc::Equation { source: String::from("z = 1"), numbered: true, ..decker_doc::Equation::default() };
    let kind = Box::new(decker_doc::BlockKind::Equation(equation));
    let command =
        Command::InsertBlock { after: Some(decker_doc::BlockId(block)), kind, continues: false, deeper: None };
    let formula = |revision| {
        let started = Instant::now();
        call(host, "Run", json!({"session": 1, "command": command, "before": null}));
        settled(received, revision);
        started.elapsed()
    };
    let formula = formula(6).min(formula(7)).min(formula(LAST));
    Timed { count, opening, letters, formula }
}

/// Holds a long document to the budgets of all.
fn hold(timed: &Timed) {
    let Timed { count, opening, letters, formula } = timed;
    println!(
        "{count} pages: all in {opening:?}; a letter settles in {:?} (longest {:?}), a formula in {formula:?}",
        letters[2], letters[4]
    );
    assert!(*opening < budget(20_000, 90_000), "opening took {opening:?}");
    // The pause that waits for the next key is counted (`typesetting.rs`): a quarter of a second.
    assert!(letters[2] < budget(1_500, 15_000), "a letter took {:?} to settle", letters[2]);
    assert!(*formula < budget(4_000, 30_000), "a formula took {formula:?} to settle");
}

#[test]
fn a_thesis_of_two_hundred_pages_settles_within_the_budget_and_is_exported() {
    let _alone = alone();
    let place = tempfile::tempdir().expect("a folder");
    let long = Long { filling: Filling::Chapters, pages: size(270, 12) };
    long.write_to(place.path()).expect("written");
    let (host, received) = host();
    let timed = timed(&host, &received, place.path());
    assert!(timed.count >= size(200, 12), "{} pages", timed.count);
    hold(&timed);

    // The PDF is made of the pages of the window: nothing is typeset again.
    let started = Instant::now();
    let pdf = place.path().join("thesis.pdf");
    call(&host, "ExportPdf", json!({"session": 1, "path": pdf}));
    let export = started.elapsed();
    assert!(std::fs::read(&pdf).expect("the PDF").starts_with(b"%PDF"));
    println!("the PDF is written in {export:?}");
    assert!(export < budget(5_000, 90_000), "the PDF took {export:?}");
}

#[test]
fn a_thesis_in_ten_chapter_files_settles_and_is_saved_within_the_budget_and_a_chapter_opens_alone() {
    let _alone = alone();
    let place = tempfile::tempdir().expect("a folder");
    let long = Long { filling: Filling::BookInFiles, pages: size(300, 20) };
    long.write_to(place.path()).expect("written");
    let (first, received) = host();
    print_memory("before");
    let whole = timed(&first, &received, place.path());
    print_memory("after a thesis is opened and edited");
    assert!(whole.count >= size(280, 20), "{} pages", whole.count);
    hold(&whole);

    let started = Instant::now();
    call(&first, "Save", json!({"session": 1}));
    let saved = |push: Value| push["event"]["type"] == "Saved";
    while !saved(received.recv_timeout(Duration::from_secs(60)).expect("the session pushes")) {}
    let saving = started.elapsed();
    settled(&received, LAST);
    assert!(place.path().join("chapters/.places").exists(), "where the chapters start is kept");

    let (second, received) = host();
    let alone = timed(&second, &received, &place.path().join("chapters/chapter-3.md"));
    println!("saved in {saving:?}; a chapter alone, {} pages, is open in {:?}", alone.count, alone.opening);
    assert!((1..whole.count / 4).contains(&alone.count), "{} pages alone", alone.count);
    assert!(saving < budget(500, 5_000), "saving took {saving:?}");
    assert!(alone.opening < budget(5_000, 45_000), "the chapter took {:?} to open", alone.opening);
    // Its length does not count that of the others.
    assert!(alone.letters[2] < budget(1_000, 10_000), "a letter alone took {:?}", alone.letters[2]);
    assert!(alone.formula < budget(2_000, 20_000), "a formula alone took {:?}", alone.formula);

    call(&first, "Close", json!({"session": 1}));
    call(&second, "Close", json!({"session": 1}));
    // What they leave is given back on another thread.
    std::thread::sleep(Duration::from_secs(3));
    print_memory("once both are closed");
}

#[test]
fn a_place_gone_to_while_a_thesis_opens_is_shown_within_the_budget() {
    let _alone = alone();
    let place = tempfile::tempdir().expect("a folder");
    Long { filling: Filling::Book, pages: size(300, 20) }.write_to(place.path()).expect("written");
    let (host, received) = host();
    let started = Instant::now();
    call(&host, "Open", json!({"path": place.path(), "author": "Ana"}));
    call(&host, "Look", json!({"session": 1, "first": 0, "last": 2}));
    shown(&received, 0);

    // A click in the outline, three quarters of the way.
    let outline = call(&host, "Outline", json!({"session": 1}));
    let titles = outline["value"].as_array().expect("a list");
    let caret = json!({"block": titles[titles.len() * 3 / 4]["block"], "part": {"type": "Body"}, "offset": 0});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    let gone = Instant::now();
    call(&host, "Input", json!({"session": 1, "input": select}));
    let is_there = |push: &Value| push["event"]["type"] == "Shown" && !push["event"]["value"]["caret"].is_null();
    while !is_there(&received.recv_timeout(Duration::from_secs(300)).expect("the session pushes")) {}
    let there = gone.elapsed();
    settled(&received, 0);
    println!("a place gone to while a thesis opens shows in {there:?}, all in {:?}", started.elapsed());
    assert!(there < budget(2_000, 20_000), "the place took {there:?} to show");
}

#[test]
fn a_talk_of_two_hundred_slides_opens_types_and_turns_within_the_budget() {
    let _alone = alone();
    let place = tempfile::tempdir().expect("a folder");
    let folder = place.path().join("talk");
    let count = size(200, 40);
    let (host, received) = host();
    call(&host, "CreatePresentation", json!({"path": folder, "title": "Long", "theme": "Ocean"}));
    let file = folder.join("presentation.toml");
    let mut text = std::fs::read_to_string(&file).expect("made");
    for slide in 2..=count {
        let _ = write!(
            text,
            "\n[[slides]]\nlayout = \"Title and content\"\n\n[[slides.elements]]\ntype = \"text\"\n\
             rect = [57.6, 27.0, 844.8, 81.0]\nplaceholder = \"title\"\n\n[[slides.elements.paragraphs]]\n\
             text = \"Slide {slide}\"\n\n[[slides.elements]]\ntype = \"text\"\nrect = [57.6, 130.0, 844.8, 300.0]\n\
             placeholder = \"body\"\n\n[[slides.elements.paragraphs]]\ntext = \"The speed $c = sqrt(g h)$ of run {slide}\"\n"
        );
    }
    std::fs::write(&file, text).expect("written");
    let started = Instant::now();
    call(&host, "Open", json!({"path": folder, "author": "Ana"}));
    let first = shown(&received, 0);
    let opening = started.elapsed();
    let slides: Vec<u64> = first["slides"].as_array().expect("slides").iter().filter_map(Value::as_u64).collect();
    assert_eq!(slides.len(), count);

    let model = call(&host, "SlidesModel", json!({"session": 1}));
    let title = model["value"]["slides"][count / 2]["elements"][0]["id"].clone();
    let place = json!({"element": title, "part": {"type": "Paragraph", "value": 0}, "offset": 0});
    let caret = json!({"type": "Text", "value": {"from": place, "to": place}});
    call(&host, "SlidesSelect", json!({"session": 1, "selection": caret}));
    let mut times = Vec::new();
    for rank in 0..7_u64 {
        let started = Instant::now();
        let command = json!({"type": "Insert", "value": decker_text::Text::plain("a")});
        call(&host, "SlidesRun", json!({"session": 1, "command": command}));
        shown(&received, rank + 1);
        times.push(started.elapsed());
    }
    times.sort();
    let typical = times[times.len() / 2];

    // The slides as decker Talk asks for them, one after the other.
    let started = Instant::now();
    for slide in &slides {
        call(&host, "SlidesPresent", json!({"session": 1, "slide": slide, "click": 0}));
    }
    let turning = started.elapsed() / count as u32;
    println!("{count} slides: first shown in {opening:?}, a key shows in {typical:?}, a slide comes in {turning:?}");
    assert!(opening < budget(1_000, 10_000), "opening took {opening:?}");
    assert!(typical < budget(100, 1_000), "a key took {typical:?} to show");
    assert!(turning < budget(50, 500), "a slide took {turning:?} to come");
}
