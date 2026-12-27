//! The side of an app: assistants come in here and work on what its windows have open.
//!
//! An assistant's program (`decker mcp`) or another app knocks at a socket of the system. The first
//! line it sends must hold a word that the app wrote in a file only the person can read: another
//! person's program on the same computer cannot come in. Each one that comes in has its own threads,
//! so that one that is slow, or waits for the person, does not hold up the others.

use std::collections::BTreeSet;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;

use decker_host::{Host, Neighbors};
use decker_session::PersonSaid;
use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{Listener, Stream};
use serde_json::{json, Value};

use super::neighbors::Apps;
use super::place::{self, Address, Note};
use super::{Asked, End, Given, Greeting};
use crate::access;
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{Outcome, Stop};
use crate::tools::{self, Tool};

/// The longest first line: a token and an id.
const GREETING: u64 = 1024;

/// An open door: assistants can come in for as long as it is kept.
pub struct Door {
    /// The file that says where the door is, removed with it.
    _note: Note,
    /// Its name, by which the app knows itself among the others.
    name: String,
}

impl Door {
    /// The other apps of the person, for the host of the app this door belongs to.
    #[must_use]
    pub fn neighbors(&self) -> Arc<dyn Neighbors> {
        Arc::new(Apps::besides(Some(self.name.clone())))
    }
}

/// Opens the door of an app over what its windows have open. An app keeps the [`Door`] until it
/// ends.
///
/// # Errors
///
/// What the system says when nobody could reach it. The app then works as before, without
/// assistants.
pub fn open(host: &Host) -> io::Result<Door> {
    open_in(host, &place::folder())
}

/// Does the work of [`open`] with the file in a given folder.
///
/// # Errors
///
/// As [`open`].
pub fn open_in(host: &Host, folder: &Path) -> io::Result<Door> {
    let (listener, note, address) = place::listen_in(folder)?;
    let name = address.name.clone();
    watch(host.clone(), listener, address);
    log::info!("the door for assistants and the other apps is open");
    Ok(Door { _note: note, name })
}

/// Lets in those who know the word, each on a thread of its own.
pub(super) fn watch(host: Host, listener: Listener, address: Address) {
    thread::spawn(move || {
        let tools = Arc::new(tools::all());
        for stream in listener.incoming().flatten() {
            let (host, address, tools) = (host.clone(), address.clone(), Arc::clone(&tools));
            thread::spawn(move || welcome(&host, stream, &address, &tools));
        }
    });
}

/// Serves one assistant until its program goes.
fn welcome(host: &Host, stream: Stream, address: &Address, tools: &[Tool]) {
    let mut to = End::of(stream);
    let from = to.clone();
    let mut from = BufReader::new(from);
    let mut first = String::new();
    if (&mut from).take(GREETING).read_line(&mut first).is_err() {
        return;
    }
    let Ok(greeting) = serde_json::from_str::<Greeting>(&first) else { return };
    if greeting.token != address.token {
        log::warn!("a program without the right token was sent away from the assistants' door");
        return;
    }
    log::debug!("an assistant's program or another app has come in");
    let guest = Guest { host, tools, id: greeting.id, granted: BTreeSet::new() };
    let (questions, waiting) = channel();
    let given_up = Arc::new(AtomicU64::new(0));
    let giving_up = Arc::clone(&given_up);
    // The reader goes on while a tool runs: it is how the end of the program is noticed, and
    // that a call is no longer wanted.
    thread::spawn(move || {
        for line in from.lines().map_while(Result::ok) {
            let Ok(mut frame) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(id) = frame["drop"].as_u64() {
                giving_up.store(id, Ordering::SeqCst);
            } else if let (Some(id), Some(call)) = (frame["id"].as_u64(), frame.get_mut("call")) {
                if questions.send((id, call.take())).is_err() {
                    return;
                }
            }
        }
        giving_up.store(u64::MAX, Ordering::SeqCst);
    });
    guest.serve(&waiting, &mut to, &given_up);
}

/// An assistant that came in.
struct Guest<'a> {
    /// The host of the app.
    host: &'a Host,
    /// What it can be asked to run: the same as in `decker mcp`.
    tools: &'a [Tool],
    /// What tells it from the others.
    id: String,
    /// What the person allowed it for as long as its program runs.
    granted: BTreeSet<String>,
}

impl Guest<'_> {
    /// Answers its questions one after the other, until there are no more.
    fn serve(mut self, waiting: &Receiver<(u64, Value)>, to: &mut impl Write, given_up: &Arc<AtomicU64>) {
        for (id, asked) in waiting {
            // The number of the last call given up, or the largest when the program is gone.
            let wanted = || given_up.load(Ordering::SeqCst) < id;
            let given = match serde_json::from_value::<Asked>(asked) {
                Ok(Asked::Has(path)) => Given::Has(Desk::of_windows(self.host.clone()).open_at(&path).is_some()),
                Ok(Asked::Errand(errand)) => Given::Errand(self.host.errand(errand)),
                Ok(Asked::Run { tool, arguments, caller }) if wanted() => {
                    let given_up = Arc::clone(given_up);
                    let mut desk = Desk::of_windows(self.host.clone());
                    desk.work_while(move || given_up.load(Ordering::SeqCst) < id);
                    Given::Ran(self.run(&desk, &tool, &arguments, caller, &wanted))
                }
                Ok(Asked::Run { .. }) => continue,
                Err(error) => Given::Ran(Outcome::refusal(format!("The app did not understand: {error}."))),
            };
            let written = writeln!(to, "{}", json!({"id": id, "reply": given})).and_then(|()| to.flush());
            if written.is_err() {
                break;
            }
        }
        log::debug!("an assistant's program or another app has gone");
        self.host.assistant_leaves(&self.id);
    }

    /// Runs a tool for the assistant, and lets the person see it.
    fn run(
        &mut self,
        desk: &Desk,
        name: &str,
        arguments: &Value,
        mut caller: Caller,
        wanted: &impl Fn() -> bool,
    ) -> Outcome {
        let Some(tool) = self.tools.iter().find(|tool| tool.name == name) else {
            return Outcome::refusal("The app that is open does not have this tool: it is another version of decker.");
        };
        caller.granted.extend(self.granted.iter().cloned());
        let session = arguments["document"].as_str().and_then(|document| {
            let path = access::resolve(&caller, document).ok()?;
            Some(desk.open_at(&path)?.session)
        });
        let Some(session) = session else {
            // The list of what is open is about no document in particular.
            return ended(tool.run(desk, &caller, arguments.clone()));
        };
        if !self.host.assistant_starts(&self.id, &caller.name, session) {
            return Outcome::refusal(
                "The person stopped you in decker. Do not try again: ask them in the conversation. They can let you \
                 back in from the window of the document.",
            );
        }
        let outcome = self.agreed(tool, desk, arguments, &mut caller, wanted);
        log::debug!("tool {name} on s{}: refused {}", session.0, outcome.refused);
        self.host.assistant_did(&self.id, session, &done(tool, arguments, &outcome));
        outcome
    }

    /// Runs a tool, asking the person in the window what has to be asked.
    fn agreed(
        &mut self,
        tool: &Tool,
        desk: &Desk,
        arguments: &Value,
        caller: &mut Caller,
        wanted: &impl Fn() -> bool,
    ) -> Outcome {
        loop {
            let question = match tool.run(desk, caller, arguments.clone()) {
                Err(Stop::Ask(question)) => question,
                answer => return ended(answer),
            };
            match self.host.assistant_asks(&self.id, &question.sentence, wanted) {
                PersonSaid::No => return Outcome::refusal(question.declined()),
                PersonSaid::Once => {}
                PersonSaid::WhileRunning => {
                    self.granted.insert(question.subject.clone());
                }
            }
            caller.granted.insert(question.subject);
        }
    }
}

/// The answer of a tool, a refusal among them. A question is one when there is nobody to ask.
fn ended(answer: crate::outcome::Answer) -> Outcome {
    match answer {
        Ok(outcome) => outcome,
        Err(Stop::Refused(why)) => Outcome::refusal(why),
        Err(Stop::Ask(question)) => Outcome::refusal(question.unanswerable()),
    }
}

/// What the window says the assistant did last: the words it gave for an edit, else what the
/// tool is for. Never `(None)`: the person sees the reading too.
fn done(tool: &Tool, arguments: &Value, outcome: &Outcome) -> String {
    let what = arguments["label"].as_str().map_or_else(|| tool.title.to_string(), tools::shortened);
    if outcome.refused {
        format!("{what} (not done)")
    } else {
        what
    }
}
