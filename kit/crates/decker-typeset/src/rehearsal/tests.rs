use std::sync::Arc;

use super::*;
use crate::{typeset, Options};

/// Another process that is none: code with the word `long` in it does not end there, code with `much` takes too
/// much. It keeps what it was given.
#[derive(Clone, Default)]
struct Pretended(Arc<Mutex<Vec<(bool, String)>>>);

impl Elsewhere for Pretended {
    fn rehearse(&self, rehearsal: &Rehearsal<'_>, goes_on: &dyn Fn(Duration) -> bool) -> Rehearsed {
        let mut asked = self.0.lock().expect("nobody else has it");
        asked.push((rehearsal.is_document, rehearsal.source.to_string()));
        if rehearsal.source.contains("much") {
            Rehearsed::TooMuch
        } else if rehearsal.source.contains("long") {
            let ends = (0..).map(Duration::from_secs).find(|took| !goes_on(*took));
            assert_eq!(ends, Some(NOBODY));
            Rehearsed::TooLong
        } else {
            Rehearsed::Done
        }
    }
}

impl Pretended {
    /// What it was given since the last time: whether it was the document, and how much of it.
    fn given(&self) -> Vec<(bool, String)> {
        std::mem::take(&mut self.0.lock().expect("nobody else has it"))
    }
}

/// An engine, and the process it tries things in.
fn engine() -> (Engine, Pretended) {
    let elsewhere = Pretended::default();
    (Engine::new().rehearsed_by(Box::new(elsewhere.clone())), elsewhere)
}

/// Reads a document.
fn read(text: &str) -> decker_doc::Document {
    decker_doc::format::read(text, &std::collections::BTreeSet::new()).expect("a document")
}

/// A block of Typst.
fn block(code: &str) -> String {
    format!("```{{=typst}}\n{code}\n```\n\n")
}

#[test]
fn only_what_a_person_wrote_is_rehearsed_and_once() {
    let (engine, elsewhere) = engine();
    let (files, options) = (Files::none(), Options::default());
    let run = |text: &str| typeset(&engine, &read(text), &files, &options).expect("typeset");
    run("# One\n\nText $a + b$.\n\n- a\n- b\n");
    assert!(elsewhere.given().is_empty(), "nothing of its own");

    let own = block("#rect[#range(3).len()]");
    run(&format!("One.\n\n{own}"));
    let given = elsewhere.given();
    assert_eq!(given.len(), 1);
    assert!(!given[0].0 && given[0].1.contains("range(3)") && !given[0].1.contains("One."), "{given:?}");
    // The text changed, the code did not.
    run(&format!("One more.\n\n{own}"));
    assert!(elsewhere.given().is_empty());
    // One of two changed.
    run(&format!("One more.\n\n{own}{}", block("#rect[#range(4).len()]")));
    let given = elsewhere.given();
    assert!(given.len() == 1 && given[0].1.contains("range(4)") && !given[0].1.contains("range(3)"), "{given:?}");
}

#[test]
fn what_decker_writes_is_never_rehearsed() {
    let mut found = std::collections::BTreeMap::new();
    for (name, document) in crate::geometry::tests::all_documents() {
        let source = crate::write(&document, &Options::default()).source;
        for piece in crate::own_code::pieces(&typst::syntax::Source::detached(source.as_str()), &[]) {
            let crate::own_code::Place::Here(range) = piece.place else { continue };
            // A block of Typst always is.
            if !source[..range.start].ends_with("/*own*/") {
                found.insert(source[range].to_string(), name.clone());
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");

    let samples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // The first two have definitions and an element in Typst.
    for (talk, own) in [
        ("crates/decker-typeset/tests/samples/talk", 2),
        ("tests/outside/talk", 2),
        ("apps/manual/samples/pendulum-talk", 0),
    ] {
        let folder = samples.join(talk);
        let text = std::fs::read_to_string(folder.join("presentation.toml")).expect("a sample");
        let read = decker_slides::format::read(&text, &std::collections::BTreeSet::new());
        let (engine, elsewhere) = engine();
        let options = crate::slides::Options::default();
        crate::slides::typeset(&engine, &read.expect("a talk"), &Files::folder(&folder), &options).expect("typeset");
        let given = elsewhere.given();
        assert_eq!(given.len(), own, "{talk}: {given:?}");
    }
}

#[test]
fn notations_with_a_prefix_are_not_rehearsed() {
    let set = decker_science::NotationSet::from_toml(
        "[styles.blq.vect]\ntemplate = 'bold(#1)'\n[notations.blq.re]\nsymbol = 'R_(#1)'\narguments = 1\n\
         [notations.Blq.speed]\nstyle = 'blq.vect'\nsymbol = 'u'\n[notations.ratio]\nsymbol = '@{Blq.speed} / 2'\n",
    );
    let options = Options::default().with_notations(&set.expect("notations"), "en");
    let (engine, elsewhere) = engine();
    let document = read("Text $blq.re(x) + Blq.speed$ and $ratio$.\n");
    let done = typeset(&engine, &document, &Files::none(), &options).expect("typeset");
    assert!(done.written.texts.iter().all(|text| text.wrong.is_empty()));
    let given = elsewhere.given();
    assert!(given.is_empty(), "{given:?}");
}

#[test]
fn code_that_reads_the_document_is_rehearsed_with_it_each_time() {
    let (engine, elsewhere) = engine();
    let own = block("#context query(heading).len()");
    for words in ["One.", "Two."] {
        typeset(&engine, &read(&format!("{words}\n\n{own}")), &Files::none(), &Options::default()).expect("typeset");
        let given = elsewhere.given();
        let (is_document, source) = given.last().expect("rehearsed");
        assert!(is_document & source.contains(words), "{given:?}");
    }
}

#[test]
fn what_does_not_end_is_set_aside_alone_and_not_tried_again() {
    let (engine, elsewhere) = engine();
    let text = format!(
        "One $x + #calc.pow(1, 2)$.\n\n{}Two $#(\"much\" * 3)$.\n\n{}",
        block("#let long = 1"),
        block("#rect[a]")
    );
    let document = read(&text);
    let done = typeset(&engine, &document, &Files::none(), &Options::default()).expect("the rest is typeset");
    let failed: Vec<&str> = done.failed.values().map(String::as_str).collect();
    assert_eq!(failed, ["its Typst code was stopped, as it takes too long"]);
    let wrong: Vec<&str> =
        done.written.texts.iter().flat_map(|text| &text.wrong).map(|wrong| wrong.message.as_str()).collect();
    assert_eq!(wrong, ["its Typst code was stopped, as it takes too much memory"]);
    elsewhere.given();
    typeset(&engine, &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(elsewhere.given().is_empty());
}

#[test]
fn definitions_that_do_not_end_are_left_out() {
    let (engine, _) = engine();
    let options = Options { definitions: Some(String::from("#let long = range(9)\n")), ..Options::default() };
    let done = typeset(&engine, &read("One.\n"), &Files::none(), &options);
    // What is in the module is not in the source: the pretended process sees the import only.
    assert!(done.is_ok());
}

#[test]
fn who_is_in_a_hurry_is_told_to_wait() {
    let (engine, elsewhere) = engine();
    let document = read(&block("#range(3).len()"));
    let options = Options { notations: Some(String::from("#let a = $b$\n")), ..Options::default() };
    let error = typeset(&engine, &document, &Files::none().in_a_hurry(), &options).expect_err("it waits");
    assert!(error.is_to_wait() && elsewhere.given().is_empty());
    typeset(&engine, &document, &Files::none(), &options).expect("typeset");
    typeset(&engine, &document, &Files::none().in_a_hurry(), &options).expect("known by now");
}

#[test]
fn a_document_is_typeset_without_the_code_that_is_tried_for_long() {
    let (engine, _) = engine();
    let patience = Arc::new(Patience::new(|_| ()));
    let files = Files::none().waited_for_by(Arc::clone(&patience));
    // The pretended process asks until it is told to stop: that is after the pages without the code.
    let document = read(&format!("One.\n\n{}", block("#let long = 1")));
    let (send, seen) = std::sync::mpsc::channel();
    let hurried = files.again_in_a_hurry();
    let show = || {
        let done = typeset(&engine, &document, &hurried, &Options::default()).expect("typeset");
        let failed: Vec<String> = done.failed.into_values().collect();
        send.send((failed, hurried.has_stand_ins(), hurried.had_to_wait())).expect("somebody listens");
    };
    struct Slow(Mutex<std::sync::mpsc::Receiver<(Vec<String>, bool, bool)>>);
    impl Elsewhere for Slow {
        fn rehearse(&self, _: &Rehearsal<'_>, goes_on: &dyn Fn(Duration) -> bool) -> Rehearsed {
            assert!(goes_on(Duration::from_millis(900)));
            let seen = self.0.lock().expect("nobody else has it");
            assert!(seen.recv_timeout(Duration::from_millis(100)).is_err(), "not yet");
            assert!(goes_on(SLOW));
            let (failed, stands_in, had_to_wait) = seen.recv().expect("shown");
            assert_eq!(failed, ["its Typst code is still tried, as it takes long"]);
            assert!(stands_in && !had_to_wait);
            Rehearsed::Done
        }
    }
    let slow = Engine::new().rehearsed_by(Box::new(Slow(Mutex::new(seen))));
    let done = patience.meanwhile(|| typeset(&slow, &document, &files, &Options::default()), show).expect("typeset");
    assert!(done.failed.is_empty() && !files.has_stand_ins());
    assert!(!patience.is_slow(), "nothing is tried any more");
}

#[test]
fn the_person_is_asked_once_and_their_answer_counts() {
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&told);
    let patience = Patience::new(move |asks| kept.lock().expect("nobody else has it").push(asks));
    let told = || std::mem::take(&mut *told.lock().expect("nobody else has it"));
    let seconds = Duration::from_secs;

    assert!(patience.goes_on(seconds(9)) && told().is_empty());
    assert!(patience.goes_on(seconds(10)) && patience.goes_on(seconds(11)));
    assert_eq!(told(), [true]);
    assert!(!patience.goes_on(seconds(60)), "nobody answers");
    patience.over();
    assert_eq!(told(), [false]);

    patience.starts();
    assert!(patience.goes_on(seconds(20)));
    patience.stop();
    assert_eq!(told(), [true, false]);
    assert!(!patience.goes_on(seconds(20)));

    patience.starts();
    patience.wait();
    assert!(patience.goes_on(seconds(4000)) && told().is_empty());
    patience.stop();
    assert!(!patience.goes_on(seconds(1)), "it can still be stopped");
    patience.starts();
    patience.close();
    assert!(!patience.goes_on(seconds(1)));
}
