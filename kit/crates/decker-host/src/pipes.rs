//! A host reached by another program through a pipe: how decker Talk presents what decker
//! Stage edits.
//!
//! Stage and Talk are two programs, each with its own [`Host`]. To present a presentation
//! with its unsaved changes, Talk must work on the very session Stage holds. So Stage starts
//! Talk with its standard input and output joined to Stage ([`serve_child`]), and Talk's
//! windows make their calls through that pipe ([`Remote`]) instead of to a host of their own.
//! The frames are those of `frame.rs`, one JSON text a line, as `decker serve` and
//! `decker host` use them:
//!
//! ```text
//! decker Talk (Remote)                              decker Stage (serve_child)
//!   {"id": 4, "call": {"type": "Follow", …}}  ──▶   Host::call
//!   ◀── {"id": 4, "reply": {"type": "Followed", …}}
//!   ◀── {"push": {"session": 3, "event": …}}         the pushes of the sessions Talk follows
//! ```
//!
//! `decker mcp` reaches the apps with [`Remote`] too, through a socket (`decker-mcp/src/link`),
//! with calls of its own.
//!
//! The pipe belongs to the two programs: nothing else on the computer can reach it, unlike a
//! port. Talk follows Stage's session (`Follow`) and never closes it; when it ends it tells
//! Stage where it stopped (`Tell` with [`decker_session::WindowRequest::Presented`]).

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

use crate::frame::{answer, line, Heard, Told};
use crate::host::Host;
use crate::messages::Push;

/// Locks, whatever a thread that panicked while holding the lock left: the values here stay
/// sound between two lines.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is written to the program at the other end of the pipe, in order.
pub enum Outgoing {
    /// The answer to one of its calls, as a line of JSON.
    Answer(String),
    /// A push of the host, written if the program hears that session.
    Push(Arc<Push>),
    /// The program has gone: nothing more is written.
    End,
}

/// Where a host's pushes are passed on to the programs it serves through pipes. The app gives
/// [`Relay::send`] every push, beside showing it in its own windows.
#[derive(Clone, Default)]
pub struct Relay {
    /// The channels of the programs served now.
    served: Arc<Mutex<Vec<Sender<Outgoing>>>>,
}

impl Relay {
    /// Passes a push on to every program served. One that has gone is forgotten.
    pub fn send(&self, push: &Push) {
        let push = Arc::new(push.clone());
        locked(&self.served).retain(|program| program.send(Outgoing::Push(Arc::clone(&push))).is_ok());
    }

    /// A new channel of pushes, for a program served.
    fn listen(&self) -> (Sender<Outgoing>, Receiver<Outgoing>) {
        let (sender, receiver) = channel();
        locked(&self.served).push(sender.clone());
        (sender, receiver)
    }
}

/// Serves another program through its standard input and output: its calls come from
/// `from` (what it writes), the answers and the pushes of the sessions it follows go to `to`
/// (what it reads). Returns at once; two threads do the work until the program closes its
/// end, then the sessions it opened are closed. `relay` is the app's, which every push goes to.
pub fn serve_child(
    host: Host,
    relay: &Relay,
    from: impl BufRead + Send + 'static,
    to: impl Write + Send + 'static,
) -> thread::JoinHandle<()> {
    log::info!("serving another program through a pipe");
    let (sender, outgoing) = relay.listen();
    let heard = Arc::new(Mutex::new(Heard::default()));
    let writing = Arc::clone(&heard);
    let writer = thread::spawn(move || write_out(to, &outgoing, &writing));
    thread::spawn(move || {
        for text in from.lines().map_while(Result::ok) {
            let reply = answer(&host, &text, &mut locked(&heard));
            let Ok(text) = line(&reply) else { continue };
            if sender.send(Outgoing::Answer(text)).is_err() {
                break;
            }
        }
        log::info!("the program served through a pipe has gone");
        // Before the last answers are written: the program may have gone without reading them.
        let gone = std::mem::take(&mut *locked(&heard));
        gone.close_all(&host);
        let _ = sender.send(Outgoing::End);
        let _ = writer.join();
    })
}

/// Writes what goes to the program, in order, until it has gone.
fn write_out(mut to: impl Write, outgoing: &Receiver<Outgoing>, heard: &Mutex<Heard>) {
    for message in outgoing {
        let text = match message {
            Outgoing::Answer(text) => text,
            Outgoing::Push(push) if locked(heard).hears(push.session) => match line(&Told { push: &push }) {
                Ok(text) => text,
                Err(_) => continue,
            },
            Outgoing::Push(_) => continue,
            Outgoing::End => return,
        };
        if writeln!(to, "{text}").and_then(|()| to.flush()).is_err() {
            return;
        }
    }
}

/// The calls waiting for their answers, by number.
type Waiting = Arc<Mutex<HashMap<u64, Sender<Value>>>>;

/// A host in another program, reached through a pipe: the calls are written to `to`, the
/// answers and pushes read from `from` (see the module's text). Calls and answers travel as
/// JSON, untouched: the app passes on what its windows send.
pub struct Remote {
    /// Where the calls are written, one line each.
    to: Mutex<Box<dyn Write + Send>>,
    /// The calls waiting for their answers.
    waiting: Waiting,
    /// The number of the next call.
    next: AtomicU64,
    /// Whether the other program has gone.
    over: Arc<AtomicBool>,
}

/// How often a caller that may give up looks whether it still wants its answer.
const LOOK: Duration = Duration::from_millis(50);

impl Remote {
    /// Starts talking to the host at the other end. `pusher` is given each push read, as
    /// JSON; `ended` is called once when the other program has gone.
    pub fn start(
        from: impl BufRead + Send + 'static,
        to: impl Write + Send + 'static,
        pusher: impl Fn(Value) + Send + 'static,
        ended: impl FnOnce() + Send + 'static,
    ) -> Arc<Remote> {
        let remote = Arc::new(Remote {
            to: Mutex::new(Box::new(to)),
            waiting: Arc::default(),
            next: AtomicU64::new(1),
            over: Arc::default(),
        });
        let (waiting, over) = (Arc::clone(&remote.waiting), Arc::clone(&remote.over));
        thread::spawn(move || {
            for text in from.lines().map_while(Result::ok) {
                let Ok(mut frame) = serde_json::from_str::<Value>(&text) else { continue };
                if let Some(push) = frame.get_mut("push") {
                    pusher(push.take());
                } else if let Some(id) = frame.get("id").and_then(Value::as_u64) {
                    if let Some(waiter) = locked(&waiting).remove(&id) {
                        let _ = waiter.send(frame.get_mut("reply").map(Value::take).unwrap_or(Value::Null));
                    }
                }
            }
            // The other program has gone: the calls waiting are answered with that.
            // Said first: a call made from now on finds it, or is answered by the clearing.
            over.store(true, Ordering::SeqCst);
            log::info!("the program at the other end of the pipe has gone");
            locked(&waiting).clear();
            ended();
        });
        remote
    }

    /// Whether the other program has gone.
    pub fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }

    /// Makes a call (JSON, as a window sends it) and waits for its answer (JSON).
    pub fn call(&self, call: Value) -> Value {
        // A window always wants its answer.
        self.call_while(call, || true).unwrap_or(Value::Null)
    }

    /// Makes a call and waits for its answer for as long as it is `wanted`. When it no longer
    /// is, the other program is told (`{"drop": 4}`), and there is no answer.
    pub fn call_while(&self, call: Value, wanted: impl Fn() -> bool) -> Option<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = channel();
        locked(&self.waiting).insert(id, sender);
        let call = json!({ "id": id, "call": call });
        log::trace!("call {id} through the pipe");
        if self.write(&call).is_err() || self.is_over() {
            locked(&self.waiting).remove(&id);
        }
        loop {
            match receiver.recv_timeout(LOOK) {
                Ok(answer) => return Some(answer),
                Err(RecvTimeoutError::Timeout) if wanted() => {}
                Err(RecvTimeoutError::Timeout) => {
                    locked(&self.waiting).remove(&id);
                    let _ = self.write(&json!({ "drop": id }));
                    return None;
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let said = "The program that holds the document was closed.";
                    return Some(json!({ "type": "Failed", "value": said }));
                }
            }
        }
    }

    /// Writes a frame.
    fn write(&self, frame: &Value) -> std::io::Result<()> {
        let mut to = locked(&self.to);
        writeln!(to, "{frame}").and_then(|()| to.flush())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    #[test]
    fn a_program_calls_a_host_through_a_pipe_and_hears_the_sessions_it_follows() {
        let relay = Relay::default();
        let pushing = relay.clone();
        let place = tempfile::tempdir().unwrap();
        let area = decker_container::Area::at(&place.path().join("open"));
        let host = Host::new(move |push| pushing.send(&push)).with_area(area);
        let path = place.path().join("talk");
        let made = serde_json::from_value(
            json!({"type": "CreatePresentation", "value": {"path": path, "title": "T", "theme": "C"}}),
        )
        .unwrap();
        host.call(made);
        let opened =
            host.call(serde_json::from_value(json!({"type": "Open", "value": {"path": path, "author": "A"}})).unwrap());
        let crate::Reply::Opened { session, .. } = opened else { panic!("opened: {opened:?}") };

        // Two pipes: what the program writes is read by the host, and the other way.
        let (calls_out, calls_in) = std::io::pipe().unwrap();
        let (answers_out, answers_in) = std::io::pipe().unwrap();
        let served = serve_child(host.clone(), &relay, BufReader::new(calls_out), answers_in);
        let (pushes, heard) = channel();
        let (gone, ended) = channel();
        let remote = Remote::start(
            BufReader::new(answers_out),
            calls_in,
            move |push| {
                let _ = pushes.send(push);
            },
            move || {
                let _ = gone.send(());
            },
        );

        let followed = remote.call(json!({"type": "Follow", "value": {"session": session}}));
        assert_eq!(followed["type"], "Followed");
        let shown = json!({"showing": {"type": "Page", "value": {"page": 0, "part": "Whole"}}, "cover": "Black"});
        // A presentation is shown by slide; a page is refused for want of a PDF, but the host
        // answers through the pipe all the same.
        let refused = remote.call(json!({"type": "TalkShow", "value": {"session": 999, "presenting": shown}}));
        assert_eq!(refused["type"], "Failed");
        // A push of the session followed reaches the program.
        let told = remote.call(json!({"type": "Tell", "value": {"session": session, "request": {"type": "Presented", "value": {"slide": null}}}}));
        assert_eq!(told["type"], "Done");
        let window = loop {
            let push = heard.recv_timeout(Duration::from_secs(30)).unwrap();
            if push["event"]["type"] == "Window" {
                break push;
            }
        };
        assert_eq!(window["session"], json!(session.0));

        // The program goes: the host stops serving it.
        drop(remote);
        let _ = ended.recv_timeout(Duration::from_millis(10));
        drop(served);
    }
}
