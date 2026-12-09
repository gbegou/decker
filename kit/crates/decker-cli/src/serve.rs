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

use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use decker_host::{Call, Host, Push, Reply};
use serde::{Deserialize, Serialize};
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::{Message, WebSocket};

/// How long a connection waits for a call before it looks whether its sessions have
/// something to push. Short, so that a page reaches the browser soon after it is ready.
const WAIT: Duration = Duration::from_millis(5);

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

/// What the command sends. `untagged` means the JSON holds the fields alone, without
/// the name of the variant: the browser tells the two apart by the fields they have.
#[derive(Serialize)]
#[serde(untagged)]
enum Sent {
    /// The answer to a call.
    Answer {
        /// The number of the question.
        id: u64,
        /// The answer.
        reply: Reply,
    },
    /// What a session says on its own.
    Told {
        /// What it says. In a `Box` (behind a pointer) because a push, which can hold
        /// pages, is much larger than an answer, and an enum is as big as its biggest
        /// variant.
        push: Box<Push>,
    },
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
/// thread and its own sessions: closing a browser tab closes its documents.
fn serve(listener: &TcpListener) {
    for stream in listener.incoming().flatten() {
        thread::spawn(move || {
            if let Err(message) = connection(stream) {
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
fn connection(stream: TcpStream) -> Result<(), String> {
    let mut socket = tungstenite::accept_hdr(stream, from_this_computer).map_err(|error| error.to_string())?;
    // The socket is read with a time limit: one thread both answers calls and passes
    // pushes on, so it must not wait for ever on a browser that says nothing.
    socket.get_ref().set_read_timeout(Some(WAIT)).map_err(|error| error.to_string())?;
    // A channel carries the pushes from the threads of the sessions to this one.
    let (pushes_in, pushes_out) = mpsc::channel();
    let host = Host::new(move |push| {
        // Fails only once the connection is gone: there is no one to tell.
        let _ = pushes_in.send(push);
    });
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => send(&mut socket, &answer(&host, text.as_str()))?,
            Ok(Message::Close(_)) => return Ok(()),
            // Pings and the like: the library answers them itself.
            Ok(_) => {}
            // Nothing came within the time limit.
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => return Ok(()),
            Err(error) => return Err(error.to_string()),
        }
        // `try_iter` gives the pushes that are waiting, without waiting for more.
        for push in pushes_out.try_iter() {
            send(&mut socket, &Sent::Told { push: Box::new(push) })?;
        }
    }
}

/// Answers one text from the browser.
fn answer(host: &Host, text: &str) -> Sent {
    match serde_json::from_str::<Asked>(text) {
        Ok(asked) => Sent::Answer { id: asked.id, reply: host.call(asked.call) },
        // A text that is not a call has no number to answer to; 0 is never given by the
        // front end, which starts at 1.
        Err(error) => Sent::Answer { id: 0, reply: Reply::Failed(format!("not a call: {error}")) },
    }
}

/// Sends a message as JSON.
fn send(socket: &mut WebSocket<TcpStream>, message: &Sent) -> Result<(), String> {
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
    fn a_text_that_is_not_a_call_is_answered_with_why() {
        let (mut socket, _) = tungstenite::connect(served()).unwrap();
        socket.send(Message::text("hello")).unwrap();
        let reply = read_until(&mut socket, |value| value["id"] == 0);
        assert_eq!(reply["reply"]["type"], "Failed");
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
