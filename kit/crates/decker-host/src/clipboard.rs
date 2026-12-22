//! The clipboard with other programs: HTML out when something is copied, HTML in when
//! something is pasted.
//!
//! The session knows the selection and the document; this file adds the HTML, which
//! needs `decker-convert` (the session does not use it). The window only carries
//! strings: what to put on the clipboard, and the HTML it found there.

use decker_convert::html;
use decker_session::{Copied, Input, Request};
use serde::Serialize;
use ts_rs::TS;

use crate::host::Host;
use crate::messages::{Call, Reply};

/// A selection ready for the clipboard in the two forms decker puts there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct RichCopy {
    /// The selection as decker source (Markdown): the text of the clipboard. Pasted
    /// into decker it brings back the formulas, citations and styles as they were.
    pub source: String,
    /// The selection as an HTML fragment, for Word, mail programs and browsers.
    pub html: String,
}

/// What the selection of a document is, as the two forms; `None` when nothing is selected.
fn copied(open: &decker_session::OpenDocument) -> Option<RichCopy> {
    let source = open.copied()?;
    // Formulas and acronyms are printed with the document's notations, in the language of
    // their place.
    let context =
        html::Context { notations: open.companions().notations.as_ref(), language: &open.document().meta.language };
    let html = match open.copied_parts()? {
        Copied::Words { text, language } => html::write_words(&text, language.as_deref(), &context),
        Copied::Blocks(blocks) => html::write_document_blocks(&blocks, &context),
    };
    Some(RichCopy { source, html })
}

impl Host {
    /// Answers the calls of the clipboard. Any other call is given back (`Err`), for the
    /// rest of the host to answer.
    pub(crate) fn clipboard_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::CopyRich { session } => self.question(session, Box::new(|open| Reply::CopiedRich(copied(open)))),
            Call::PasteHtml { session, html } => {
                let blocks = html::read_blocks(&html);
                // HTML with no text in it (a picture, a hidden element) pastes nothing.
                if blocks.is_empty() {
                    return Ok(Reply::Done);
                }
                self.send(session, Request::Input(Input::PasteBlocks { blocks }))
            }
            other => return Err(other),
        };
        Ok(reply)
    }
}
