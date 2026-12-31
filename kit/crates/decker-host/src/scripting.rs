//! The calls a script makes that a window does not: the handshake, many calls in one
//! round trip, steps of undo, reading the whole document, waiting for the typesetter,
//! Markdown in, pictures out.
//!
//! The Python package (`kit/python`, `docs/dev/python.md`) is a client of the same messages
//! as the windows, through `decker host` (standard input and output). These calls are what
//! it adds to them. They are all about a session the host already has, so they are
//! answered here, as `slides.rs` answers the calls of presentations.
//!
//! What is different from a window's calls:
//!
//! - A window sends [`Call::Run`] and goes on: a command that does not apply comes back
//!   later as a push (`Refused`). A script must know at once. Inside a [`Call::Batch`] a
//!   `Run` is therefore done on the spot and answered with [`Reply::Failed`] and the reason
//!   when it does not apply.
//! - A script waits: [`Call::Settle`] answers when the pages are typeset, so that what it
//!   reads or exports next is the document as it is now.

use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

use crate::host::{unknown, Host};
use crate::messages::{Call, Reply, SessionId};

/// The version of the protocol a script speaks. It goes up when a call or a reply changes
/// in a way an older client cannot understand.
pub const PROTOCOL: u32 = 1;

/// The schema of the messages as committed for the Python package: the text its types
/// were generated from. The client sends the fingerprint of its own copy in
/// [`Call::Hello`]'s answer check, so that a package and a program that differ are told
/// apart (see `docs/dev/python.md`, section 5).
const SCHEMA: &str = include_str!("../../../python/decker_kit/_wire/schema.json");

/// What a script can ask of this host, by name: the answer to [`Call::Hello`] lists them,
/// so that a client can say "this program is too old for this" in its own words.
const CAPABILITIES: &[&str] = &[
    "batch",
    "steps",
    "blocks",
    "selection",
    "settle",
    "insert_markdown",
    "page_png",
    "slides_png",
    "measures",
    "slides_steps",
    "slides_selection",
    "slides_fields",
    "macros",
];

/// The sizes a figure has to fit in the document, in points: what the matplotlib helper
/// of the Python package reads to draw a picture that is not scaled when printed.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Measures {
    /// The width of the sheet.
    pub page_width: f64,
    /// The height of the sheet.
    pub page_height: f64,
    /// The width of the block of text, all columns together.
    pub text_width: f64,
    /// The width of one column.
    pub column_width: f64,
    /// The number of columns.
    pub columns: usize,
    /// The fonts of the running text to try, in order; empty for the font decker comes with.
    pub fonts: Vec<String>,
    /// The size of the running text.
    pub size: f64,
}

/// A fingerprint of a text that is the same on every system: FNV-1a over its bytes, 64
/// bits, as 16 hexadecimal digits. Line ends are read as `\n`. The Python package computes
/// the same number from its copy of the schema.
pub fn fingerprint(text: &str) -> String {
    fingerprint_of_bytes(text.replace("\r\n", "\n").as_bytes())
}

/// The same of any file, as it is.
pub(crate) fn fingerprint_of_bytes(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The fingerprint of the schema this host was built with.
pub fn schema_fingerprint() -> String {
    fingerprint(SCHEMA)
}

impl Host {
    /// Answers a call that is a script's. A call of another kind is given back (`Err`),
    /// for the rest of the host to answer.
    pub(crate) fn scripting_call(&self, call: Call) -> Result<Reply, Call> {
        // What names a presentation is answered in `scripting_slides.rs`.
        let call = match self.slides_script_call(call) {
            Ok(reply) => return Ok(reply),
            Err(call) => call,
        };
        let reply = match call {
            Call::Hello { protocol, client } => hello(protocol, &client),
            Call::Schema => Reply::Schema(SCHEMA.to_string()),
            Call::Batch { calls } => self.batch(calls),
            Call::BeginStep { session, name } => self.step_call(session, move |open| match open.begin_step(&name) {
                Ok(()) => (Reply::Done, None),
                Err(why) => (Reply::Failed(why), None),
            }),
            Call::EndStep { session, keep } => self.step_call(session, move |open| match open.end_step(keep) {
                Ok(done) => (Reply::Done, done),
                Err(why) => (Reply::Failed(why), None),
            }),
            Call::Blocks { session } => self.question(
                session,
                Box::new(|open| Reply::Blocks { revision: open.revision(), blocks: open.document().blocks().to_vec() }),
            ),
            Call::Selection { session } => {
                self.question(session, Box::new(|open| Reply::Selection(open.selection().clone())))
            }
            Call::Settle { session } => self.settle(session),
            Call::LookOutside { session } => self.look_outside(session),
            Call::FieldHolds { session, holds } => self.field_holds(session, holds),
            Call::InsertMarkdown { session, after, markdown } => {
                self.step_call(session, move |open| match open.insert_markdown(after, &markdown) {
                    Ok((done, blocks)) => (Reply::Inserted(blocks), Some(done)),
                    Err(error) => (Reply::Failed(error.to_string()), None),
                })
            }
            Call::InsertBlocks { session, after, blocks } => {
                self.step_call(session, move |open| match open.insert_blocks(after, blocks, "Insert") {
                    Ok((done, blocks)) => (Reply::Inserted(blocks), Some(done)),
                    Err(error) => (Reply::Failed(error.to_string()), None),
                })
            }
            Call::PagePng { session, page, pixels } => {
                self.question(session, Box::new(move |open| page_png(open, page, pixels)))
            }
            Call::SlidesPng { session, slide, click, pixels } => self.slides_png(session, slide, click, pixels),
            Call::PutPicture { session, name, data } => self.put_picture(session, name, &data),
            Call::Measures { session } => {
                self.question(session, Box::new(|open| Reply::Measures(measures(open.document()))))
            }
            other => return Err(other),
        };
        Ok(reply)
    }

    /// Makes the calls of a batch in order, and stops at the first that fails. The answers
    /// are those of the calls made, the failure last: a batch that did everything has as
    /// many answers as calls. What was done before the failure stays done.
    ///
    /// A [`Call::Run`] in a batch is done on the spot, so that a command that does not
    /// apply is a failure here, where a window would hear of it by a push.
    fn batch(&self, calls: Vec<Call>) -> Reply {
        let mut replies = Vec::with_capacity(calls.len());
        for call in calls {
            let reply = match call {
                Call::Run { session, command, before } => {
                    self.step_call(session, move |open| match open.run(*command, before) {
                        Ok(done) => (Reply::Done, Some(done)),
                        Err(error) => (Reply::Failed(error.to_string()), None),
                    })
                }
                Call::SlidesRun { session, command } => self.slides_run_checked(session, *command),
                other => self.dispatch(other),
            };
            let failed = matches!(reply, Reply::Failed(_));
            replies.push(reply);
            if failed {
                break;
            }
        }
        Reply::Batch(replies)
    }

    /// Runs a function that may change a document, on the document's thread, and gives its
    /// reply. A number that is not a document is answered as such.
    fn step_call(
        &self,
        session: SessionId,
        change: impl FnOnce(&mut decker_session::OpenDocument) -> (Reply, Option<decker_session::Done>) + Send + 'static,
    ) -> Reply {
        match self.change_for(session, change) {
            Some(reply) => reply,
            None => self.not_a_document(session),
        }
    }

    /// The answer to a call of documents that names a session that is not one: the number
    /// of a presentation, or of nothing.
    fn not_a_document(&self, session: SessionId) -> Reply {
        if self.presentations.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&session) {
            Reply::Failed("This call is for documents, not presentations.".to_string())
        } else {
            unknown(session)
        }
    }

    /// Writes a picture over the one of its name and typesets again.
    fn put_picture(&self, session: SessionId, name: String, data: &str) -> Reply {
        use base64::Engine as _;
        let bytes = match base64::engine::general_purpose::STANDARD.decode(data) {
            Ok(bytes) => bytes,
            Err(error) => return Reply::Failed(format!("Could not read the picture: {error}")),
        };
        let write = move |open: &decker_session::OpenDocument| match open.folder().put_in_bytes(&name, &bytes) {
            Ok(inside) => Reply::Path(inside),
            Err(error) => Reply::Failed(error.to_string()),
        };
        let reply = self.question(session, Box::new(write));
        if matches!(reply, Reply::Path(_)) {
            // A file the document shows changed: it is typeset again.
            self.send(session, decker_session::Request::Refresh);
        }
        reply
    }

    /// Has the files of a document or a presentation looked at, and waits until what someone else wrote
    /// is read ([`Call::LookOutside`]).
    pub fn look_outside(&self, session: SessionId) -> Reply {
        let document = self.look_at_document_later(session);
        let looked =
            document.or_else(|| self.presentations().get(&session).and_then(|opened| opened.session().look_later()));
        // The lists of what is open are free again before the wait.
        looked.and_then(|looked| looked.recv().ok()).map_or_else(|| unknown(session), |()| Reply::Done)
    }

    /// Notes whether a field of the window holds something that was not sent ([`Call::FieldHolds`]).
    fn field_holds(&self, session: SessionId, holds: bool) -> Reply {
        let document = self.change_for(session, move |open| (open.held_in_window(holds), None));
        // Of a presentation it is enough that the note goes before what is sent next.
        let noted =
            document.or_else(|| self.ask_slides_later(session, move |open| open.held_in_window(holds)).map(|_| ()));
        noted.map_or_else(|| unknown(session), |()| Reply::Done)
    }

    /// Waits until the typesetter has caught up with a document or a presentation.
    fn settle(&self, session: SessionId) -> Reply {
        self.typeset_now(session).map_or_else(|| unknown(session), Reply::Settled)
    }

    /// The page of a slide at a click as a PNG picture.
    fn slides_png(&self, session: SessionId, slide: decker_slides::SlideId, click: u32, pixels: f32) -> Reply {
        let engine = std::sync::Arc::clone(&self.engine);
        let question = move |open: &mut decker_session::OpenPresentation| match open
            .presented_png(&engine, slide, click, pixels)
        {
            Ok(Some(png)) => Reply::Png(encoded(&png)),
            Ok(None) => Reply::Failed("The presentation has no such slide.".to_string()),
            Err(why) => Reply::Failed(why),
        };
        self.ask_slides(session, Box::new(question))
    }
}

/// The answer to [`Call::Hello`]: the version of the protocol and of the program, the
/// fingerprint of the schema, and what the host can do. A client that speaks another
/// protocol is refused with a sentence that says so.
fn hello(protocol: u32, client: &str) -> Reply {
    if protocol != PROTOCOL {
        let sentence = format!(
            "{client} speaks version {protocol} of the protocol and this decker speaks version {PROTOCOL}: \
             install the same version of the Python package and of the program."
        );
        return Reply::Failed(sentence);
    }
    Reply::Hello {
        protocol: PROTOCOL,
        decker: env!("CARGO_PKG_VERSION").to_string(),
        schema: schema_fingerprint(),
        capabilities: CAPABILITIES.iter().map(|name| (*name).to_string()).collect(),
    }
}

/// A page of a document as a PNG picture, from the pages as last typeset.
fn page_png(open: &decker_session::OpenDocument, page: usize, pixels: f32) -> Reply {
    let Some(compiled) = open.view().compiled() else {
        return Reply::Failed("The document has no pages yet: ask to settle before asking for a picture.".to_string());
    };
    match compiled.png(page, pixels) {
        Some(png) => Reply::Png(encoded(&png)),
        None => Reply::Failed(format!("The document has no page {page} (its pages count from 0).")),
    }
}

/// Bytes as base64: JSON has no bytes.
fn encoded(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// The sizes of the page and the text of a document, as its layout resolves.
fn measures(document: &decker_doc::Document) -> Measures {
    let resolved = decker_layout::resolve(&document.layout, &document.meta.language);
    Measures {
        page_width: resolved.page.width,
        page_height: resolved.page.height,
        text_width: resolved.page.text_width,
        column_width: resolved.page.column_width,
        columns: resolved.page.columns,
        fonts: resolved.text.fonts,
        size: resolved.text.size,
    }
}
