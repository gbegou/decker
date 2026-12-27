//! The connection between `decker mcp` and the apps that are running.
//!
//! An assistant that works on a document the person has open works in their window: they see
//! each edit arrive and can undo it. So an app opens a **door** ([`door`]), and `decker mcp`
//! knocks at the doors it finds ([`reach`]) before it opens a file itself.
//!
//! ```text
//! the assistant's program ◀─ MCP ─▶ decker mcp ◀─ this link ─▶ an app: the tools run here,
//!                                                               on the sessions of its windows
//! ```
//!
//! What travels is the call of a tool, not the calls of `decker-host`: the tools run in the app,
//! beside its sessions, with the same code as in `decker mcp` alone. A message is a line of
//! JSON in the frames of `decker-host/src/frame.rs`, and [`decker_host::pipes::Remote`] matches the
//! answers with the questions, as between decker Stage and decker Talk.
//!
//! Finding each other, and who may come in, is in [`place`].
//!
//! The apps use the same doors between them, for what one does for another ([`neighbors`]): an
//! entry of the library put in the document that decker Write has open, the one window of a
//! library brought to the front. How one starts another is in [`program`].

pub mod door;
pub mod neighbors;
pub mod place;
pub mod program;
pub mod reach;

use std::io::{self, Read, Write};
use std::sync::Arc;

use decker_host::{Errand, ErrandDone};
use interprocess::local_socket::Stream;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::consent::Caller;
use crate::outcome::Outcome;

/// One end of a connection, which one thread reads while another writes. It closes when the
/// last copy is dropped.
#[derive(Clone)]
struct End(Arc<Stream>);

impl End {
    /// The end that a connection is on this side.
    fn of(stream: Stream) -> End {
        End(Arc::new(stream))
    }
}

impl Read for End {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        // A shared stream can be read: `&Stream` has its own `Read`.
        (&*self.0).read(into)
    }
}

impl Write for End {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        (&*self.0).write(from)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

/// The first line `decker mcp` sends.
#[derive(Debug, Serialize, Deserialize)]
struct Greeting {
    /// The word the app wrote where only the person's programs can read it.
    token: String,
    /// What tells this assistant from another: a random word of its `decker mcp`.
    id: String,
}

/// What `decker mcp`, or another app, asks of an app.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
enum Asked {
    /// Whether it has the document at a full path open.
    Has(std::path::PathBuf),
    /// To run a tool.
    Run {
        /// Its name.
        tool: String,
        /// What the assistant gave, checked by the app as it would check its own.
        arguments: Value,
        /// Who asks, and what the person allowed when they started `decker mcp`.
        caller: Caller,
    },
    /// To do what one app does for another.
    Errand(Errand),
}

/// What an app answers.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
enum Given {
    /// To [`Asked::Has`].
    Has(bool),
    /// To [`Asked::Run`].
    Ran(Outcome),
    /// To [`Asked::Errand`].
    Errand(ErrandDone),
}

#[cfg(test)]
mod tests;
