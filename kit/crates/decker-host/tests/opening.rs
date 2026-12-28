//! How long the first word typed in a document just opened takes to show, in a program that has
//! opened nothing yet: the fonts, the template, the dictionaries, everything is cold.
//!
//! It is one test in a file of its own, because the tests of a file run in one program: another
//! one would have warmed it up. The same is measured in the real window by decker Write's smoke
//! test (`kit/apps/write/e2e/app.smoke.mjs`). When it takes too long, the test is run again, twice at the most, each time in a
//! program of its own, which is cold too: another program at work on the machine makes one turn long, not three.
//! To see the times:
//! `cargo test --release -p decker-host --test opening -- --nocapture`.

use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use decker_host::{Call, Host, Push};
use serde_json::{json, Value};

mod place;

/// The longest the first key may take to show. What a person notices is a tenth of a second,
/// and a release build is far under it. A build for tests is several times slower, on machines
/// that do other things at the same time: its budget only catches what is out of all proportion.
const BUDGET: Duration = Duration::from_millis(if cfg!(debug_assertions) { 1500 } else { 250 });

/// Says, to a turn made again, that it is one.
const AGAIN: &str = "DECKER_COLD_TURN";

/// Whether the test holds in a program of its own, started now.
fn holds_again() -> bool {
    let own = std::env::current_exe().expect("this program");
    let turn = std::process::Command::new(own).args(["--exact", NAME, "--nocapture"]).env(AGAIN, "1").status();
    turn.expect("it starts again").success()
}

/// The name of the test.
const NAME: &str = "the_first_key_after_a_cold_opening_shows_within_the_budget";

/// Makes a call given as JSON and gives the reply as JSON.
fn call(host: &Host, call: Value) -> Value {
    let call: Call = serde_json::from_value(call).expect("a call the host knows");
    serde_json::to_value(host.call(call)).expect("a reply is JSON")
}

/// Waits for the pages at a revision.
fn pages(received: &Receiver<Value>, revision: u64) {
    loop {
        let push = received.recv_timeout(Duration::from_secs(60)).expect("the session pushes");
        if push["event"]["type"] == "Delta" && push["event"]["value"]["revision"] == revision {
            return;
        }
    }
}

#[test]
fn the_first_key_after_a_cold_opening_shows_within_the_budget() {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("document.md"), "# Waves\n\nDeep water.\n").expect("written");
    let (pushes, received) = channel();
    let host = Host::new(move |push: Push| {
        let _ = pushes.send(serde_json::to_value(push).expect("a push is JSON"));
    })
    .with_area(place::away());

    let started = Instant::now();
    call(&host, json!({"type": "Open", "value": {"path": place.path(), "author": "Ana"}}));
    pages(&received, 0);
    let shown = started.elapsed();

    // What the window asks when it opens, in its order, then the first key.
    let started = Instant::now();
    call(&host, json!({"type": "MacroList", "value": {"session": 1}}));
    call(&host, json!({"type": "Review", "value": {"session": 1}}));
    let outline = call(&host, json!({"type": "Outline", "value": {"session": 1}}));
    let caret = json!({"block": outline["value"][0]["block"], "part": {"type": "Body"}, "offset": 0});
    let select = json!({"type": "Select", "value": {"type": "Text", "value": {"anchor": caret, "focus": caret}}});
    call(&host, json!({"type": "Input", "value": {"session": 1, "input": select}}));
    call(&host, json!({"type": "Input", "value": {"session": 1, "input": {"type": "Type", "value": "a"}}}));
    pages(&received, 1);
    let key = started.elapsed();
    println!("first page after {shown:?}, first key after {key:?} more");
    let is_a_turn_again = std::env::var_os(AGAIN).is_some();
    let held = key < BUDGET || !is_a_turn_again && (0..2).any(|_| holds_again());
    assert!(held, "the first key took {key:?} to show, more than {BUDGET:?}");
}
