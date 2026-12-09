//! `decker serve`: the sessions behind a web socket, for working on the front end.
//!
//! In the apps, a window talks to its sessions through Tauri. While the front end is
//! being developed or tested, it runs in an ordinary browser instead, and talks to this
//! command: the same calls, the same replies, the same pushes ([`decker_host`]), carried
//! as JSON texts over a web socket.
//!
//! ```text
//! the browser sends      {"id": 7, "call": {"type": "Save", "value": {"session": 1}}}
//! the command answers    {"id": 7, "reply": {"type": "Done"}}
//! and sends on its own   {"push": {"session": 1, "event": {"type": "Saved"}}}
//! ```
//!
//! The `id` is chosen by the browser; it lets it match an answer to its question.
//!
//! This is a tool for development, not a way to share documents: it listens on this
//! computer only, and refuses pages that do not come from this computer.
//!
//! All the tabs share one [`Host`], so that a second tab can follow a presentation
//! the first one opened: the audience's page of decker Talk sends
//! [`Call::SlidesFollow`] with the number of the presenter's session, and from then on
//! receives that session's pushes too. A tab receives the pushes of the sessions it
//! opened or follows, no others; the sessions a tab opened are closed when it leaves.
//!
//! The same port answers a plain request for a file of an open presentation, so that
//! its videos play in a browser too (`GET /media/<session>/<path>`, see `media.rs`).

use std::collections::HashSet;
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use decker_host::{Call, Host, Push, Reply, SessionId};
use serde::{Deserialize, Serialize};
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};

/// How long a connection waits for a call before it looks whether its sessions have
/// something to push. Short, so that a page reaches the browser soon after it is ready.
const WAIT: Duration = Duration::from_millis(5);

/// The largest message a page may send, in bytes: a picture of about 48 MB in base64.
const LARGEST_MESSAGE: usize = 64 << 20;

/// The arguments of `decker serve`.
#[derive(clap::Args)]
pub struct Arguments {
    /// The port to listen on.
    #[arg(long, default_value_t = 4780)]
    port: u16,
}

/// A call as the browser sends it.
#[derive(Deserialize)]
struct Asked {
    /// The number the browser gave its question.
    id: u64,
    /// The question.
    call: Call,
}

/// The answer to a call, as the command sends it.
#[derive(Serialize)]
struct Answer {
    /// The number of the question.
    id: u64,
    /// The answer.
    reply: Reply,
}

/// What a session says on its own, as the command sends it. The browser tells it from
/// an [`Answer`] by its field. `'a` (a *lifetime*) says that it only borrows the push
/// for the time it is written: a push, which can hold pages, is not copied for each tab.
#[derive(Serialize)]
struct Told<'a> {
    /// What the session says.
    push: &'a Push,
}

/// The channels of the open tabs, into which every push is sent. A push is shared
/// between them through an `Arc` (a pointer several owners hold), not copied.
type Tabs = Arc<Mutex<Vec<Sender<Arc<Push>>>>>;

/// The sessions a tab hears of.
#[derive(Default)]
struct Heard {
    /// The sessions the tab opened: closed when it leaves.
    opened: HashSet<SessionId>,
    /// The sessions another tab opened and this one follows (see [`Call::SlidesFollow`]).
    followed: HashSet<SessionId>,
}

impl Heard {
    /// Notes what a call and its answer change: a session opened, followed or closed.
    fn note(&mut self, call: &Call, reply: &Reply) {
        match (call, reply) {
            (_, Reply::Opened { session, .. }) => {
                self.opened.insert(*session);
            }
            (Call::SlidesFollow { session }, Reply::Presenting(_)) => {
                self.followed.insert(*session);
            }
            (Call::Close { session }, _) => {
                self.opened.remove(session);
            }
            _ => {}
        }
    }

    /// Whether the tab is to hear of a session.
    fn hears(&self, session: SessionId) -> bool {
        self.opened.contains(&session) || self.followed.contains(&session)
    }
}

/// Runs the command: listens until the program is stopped.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    // `127.0.0.1` is this computer: nothing on the network can connect.
    let listener = TcpListener::bind(("127.0.0.1", arguments.port)).map_err(|error| error.to_string())?;
    println!("decker serve: listening on ws://127.0.0.1:{} (Ctrl+C stops it)", arguments.port);
    serve(&listener);
    Ok(())
}

/// Accepts connections for as long as the listener lives. Every connection gets its own
/// thread; they share one host, whose pushes go to every connection.
fn serve(listener: &TcpListener) {
    let tabs: Tabs = Arc::default();
    let pushed_to = Arc::clone(&tabs);
    let host = Arc::new(Host::new(move |push| {
        let push = Arc::new(push);
        let mut all = pushed_to.lock().unwrap_or_else(PoisonError::into_inner);
        // A tab that left has dropped its end of the channel: it is forgotten.
        all.retain(|tab| tab.send(Arc::clone(&push)).is_ok());
    }));
    for stream in listener.incoming().flatten() {
        let (pushes_in, pushes_out) = mpsc::channel();
        tabs.lock().unwrap_or_else(PoisonError::into_inner).push(pushes_in);
        let host = Arc::clone(&host);
        thread::spawn(move || {
            if crate::media::is_file_request(&stream) {
                if let Err(message) = crate::media::answer(stream, &host, is_local) {
                    eprintln!("decker serve: {message}");
                }
                return;
            }
            let mut heard = Heard::default();
            let ended = connection(stream, &host, &pushes_out, &mut heard);
            // Closing a browser tab closes the sessions it opened.
            for session in heard.opened {
                host.call(Call::Close { session });
            }
            if let Err(message) = ended {
                // A tab that was closed while something was being sent to it is the
                // ordinary end of a connection, not something to report.
                if !message.contains("Broken pipe") && !message.contains("Connection reset") {
                    eprintln!("decker serve: {message}");
                }
            }
        });
    }
}

/// Serves one browser tab until it leaves.
fn connection(stream: TcpStream, host: &Host, pushes: &Receiver<Arc<Push>>, heard: &mut Heard) -> Result<(), String> {
    // A picture dropped in the page travels as one message: the library's limit of
    // 16 MB a frame is raised to that of a message.
    let config =
        WebSocketConfig::default().max_frame_size(Some(LARGEST_MESSAGE)).max_message_size(Some(LARGEST_MESSAGE));
    let mut socket = tungstenite::accept_hdr_with_config(stream, from_this_computer, Some(config))
        .map_err(|error| error.to_string())?;
    // The socket is read with a time limit: one thread both answers calls and passes
    // pushes on, so it must not wait for ever on a browser that says nothing.
    socket.get_ref().set_read_timeout(Some(WAIT)).map_err(|error| error.to_string())?;
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                let answer = answer(host, text.as_str(), heard);
                send(&mut socket, &answer)?;
            }
            Ok(Message::Close(_)) => return Ok(()),
            // Pings and the like: the library answers them itself.
            Ok(_) => {}
            // Nothing came within the time limit.
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => return Ok(()),
            Err(error) => return Err(error.to_string()),
        }
        // `try_iter` gives the pushes that are waiting, without waiting for more. They
        // are read after the call is answered, so the pushes of a session this tab just
        // opened are heard.
        for push in pushes.try_iter() {
            if heard.hears(push.session) {
                send(&mut socket, &Told { push: &push })?;
            }
        }
    }
}

/// Answers one text from the browser, and notes the sessions it opened or follows.
fn answer(host: &Host, text: &str, heard: &mut Heard) -> Answer {
    match serde_json::from_str::<Asked>(text) {
        Ok(asked) => {
            let reply = host.call(asked.call.clone());
            heard.note(&asked.call, &reply);
            Answer { id: asked.id, reply }
        }
        // A text that is not a call has no number to answer to; 0 is never given by the
        // front end, which starts at 1.
        Err(error) => Answer { id: 0, reply: Reply::Failed(format!("not a call: {error}")) },
    }
}

/// Sends a message as JSON: an [`Answer`] or a [`Told`]. `impl Serialize` means any
/// type that can be written as JSON.
fn send(socket: &mut WebSocket<TcpStream>, message: &impl Serialize) -> Result<(), String> {
    let text = serde_json::to_string(message).map_err(|error| error.to_string())?;
    socket.send(Message::text(text)).map_err(|error| error.to_string())
}

/// Refuses a connection asked by a web page that was not served by this computer.
///
/// A browser says, in the `Origin` line of its request, which site the page comes from.
/// Without this check any site open in the browser could reach the documents of the
/// person through this port. Programs that are not browsers send no such line.
// The type of the refusal is set by the library, and it is large.
#[allow(clippy::result_large_err)]
fn from_this_computer(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    let origin = request.headers().get("origin").and_then(|value| value.to_str().ok());
    match origin {
        Some(origin) if !is_local(origin) => {
            let mut refusal = ErrorResponse::new(Some("only pages served by this computer".to_string()));
            *refusal.status_mut() = StatusCode::FORBIDDEN;
            Err(refusal)
        }
        _ => Ok(response),
    }
}

/// Whether an origin, such as `http://localhost:5173`, names this computer.
fn is_local(origin: &str) -> bool {
    let host = origin.split("://").nth(1).unwrap_or(origin);
    // The port, if any, follows the last colon; `[::1]` has colons of its own.
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    };
    matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use tungstenite::client::IntoClientRequest;

    /// Starts the command on a free port and gives its address.
    fn served() -> String {
        // Port 0 asks the system for any free port.
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = format!("ws://{}", listener.local_addr().unwrap());
        thread::spawn(move || serve(&listener));
        address
    }

    /// Reads texts until one satisfies `wanted`, and gives it.
    fn read_until(
        socket: &mut WebSocket<impl std::io::Read + std::io::Write>,
        wanted: impl Fn(&Value) -> bool,
    ) -> Value {
        loop {
            if let Message::Text(text) = socket.read().unwrap() {
                let value: Value = serde_json::from_str(text.as_str()).unwrap();
                if wanted(&value) {
                    return value;
                }
            }
        }
    }

    #[test]
    fn a_document_is_opened_and_its_pages_arrive() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("document.md"), "# Title\n\nSome words.\n").unwrap();
        let (mut socket, _) = tungstenite::connect(served()).unwrap();

        let call = json!({"id": 1, "call": {"type": "Open", "value": {"path": folder.path(), "author": "A"}}});
        socket.send(Message::text(call.to_string())).unwrap();
        let reply = read_until(&mut socket, |value| value["id"] == 1);
        assert_eq!(reply["reply"]["type"], "Opened");

        let delta = read_until(&mut socket, |value| value["push"]["event"]["type"] == "Delta");
        assert_eq!(delta["push"]["event"]["value"]["page_count"], 1);
    }

    #[test]
    fn a_presentation_is_opened_and_its_slides_arrive() {
        let folder = tempfile::tempdir().unwrap();
        decker_session::create_presentation(folder.path(), "Tides", "Ocean").unwrap();
        let (mut socket, _) = tungstenite::connect(served()).unwrap();

        let call = json!({"id": 1, "call": {"type": "Open", "value": {"path": folder.path(), "author": "A"}}});
        socket.send(Message::text(call.to_string())).unwrap();
        let reply = read_until(&mut socket, |value| value["id"] == 1);
        assert_eq!(reply["reply"]["value"]["kind"], "Presentation");

        let delta = read_until(&mut socket, |value| value["push"]["event"]["type"] == "SlideDelta");
        assert_eq!(delta["push"]["event"]["value"]["pages"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn a_second_tab_follows_the_moments_of_a_presentation_the_first_opened() {
        let folder = tempfile::tempdir().unwrap();
        decker_session::create_presentation(folder.path(), "Tides", "Ocean").unwrap();
        let address = served();
        let (mut presenter, _) = tungstenite::connect(&address).unwrap();
        let (mut audience, _) = tungstenite::connect(&address).unwrap();

        let call = json!({"id": 1, "call": {"type": "Open", "value": {"path": folder.path(), "author": "A"}}});
        presenter.send(Message::text(call.to_string())).unwrap();
        let session = read_until(&mut presenter, |value| value["id"] == 1)["reply"]["value"]["session"].clone();
        let slide = read_until(&mut presenter, |value| value["push"]["event"]["type"] == "SlideDelta")["push"]["event"]
            ["value"]["slides"][0]
            .clone();

        let follow = json!({"id": 1, "call": {"type": "SlidesFollow", "value": {"session": session}}});
        audience.send(Message::text(follow.to_string())).unwrap();
        let reply = read_until(&mut audience, |value| value["id"] == 1);
        assert_eq!(reply["reply"], json!({"type": "Presenting", "value": null}));

        let moment = json!({"slide": slide, "click": 0, "black": true});
        let show =
            json!({"id": 2, "call": {"type": "SlidesShowMoment", "value": {"session": session, "moment": moment}}});
        presenter.send(Message::text(show.to_string())).unwrap();
        let heard = read_until(&mut audience, |value| value["push"]["event"]["type"] == "Presenting");
        assert_eq!(heard["push"]["event"]["value"], moment);
    }

    #[test]
    fn a_text_that_is_not_a_call_is_answered_with_why() {
        let (mut socket, _) = tungstenite::connect(served()).unwrap();
        socket.send(Message::text("hello")).unwrap();
        let reply = read_until(&mut socket, |value| value["id"] == 0);
        assert_eq!(reply["reply"]["type"], "Failed");
    }

    #[test]
    fn a_file_of_an_open_presentation_is_served_and_no_other() {
        use std::io::{Read, Write};
        let folder = tempfile::tempdir().unwrap();
        decker_session::create_presentation(folder.path(), "Tides", "Ocean").unwrap();
        std::fs::write(folder.path().join("tide clip.webm"), b"0123456789").unwrap();
        let address = served();
        let (mut socket, _) = tungstenite::connect(&address).unwrap();
        let call = json!({"id": 1, "call": {"type": "Open", "value": {"path": folder.path(), "author": "A"}}});
        socket.send(Message::text(call.to_string())).unwrap();
        let session = read_until(&mut socket, |value| value["id"] == 1)["reply"]["value"]["session"].clone();

        let get = |request: String| {
            let mut stream = TcpStream::connect(address.trim_start_matches("ws://")).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        };
        let whole = get(format!("GET /media/{session}/tide%20clip.webm HTTP/1.1\r\n\r\n"));
        assert!(whole.starts_with("HTTP/1.1 200") && whole.ends_with("0123456789"), "{whole}");
        assert!(whole.contains("Content-Type: video/webm"));
        let part = get(format!("GET /media/{session}/tide%20clip.webm HTTP/1.1\r\nRange: bytes=2-4\r\n\r\n"));
        assert!(part.starts_with("HTTP/1.1 206") && part.ends_with("\r\n\r\n234"), "{part}");
        let out = get(format!("GET /media/{session}/..%2F..%2Fetc%2Fpasswd HTTP/1.1\r\n\r\n"));
        assert!(out.starts_with("HTTP/1.1 404"), "{out}");
        let elsewhere =
            format!("GET /media/{session}/tide%20clip.webm HTTP/1.1\r\nReferer: https://example.com/\r\n\r\n");
        assert!(get(elsewhere).starts_with("HTTP/1.1 403"));
    }

    #[test]
    fn a_page_from_another_site_is_refused() {
        let mut request = served().into_client_request().unwrap();
        request.headers_mut().insert("origin", "https://example.com".parse().unwrap());
        assert!(tungstenite::connect(request).is_err());

        assert!(is_local("http://localhost:5173"));
        assert!(is_local("http://127.0.0.1"));
        assert!(is_local("http://[::1]:1420"));
        assert!(!is_local("http://localhost.example.com"));
    }
}
