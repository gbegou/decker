//! The clipboard with other programs: HTML out when something is copied, HTML in when
//! something is pasted.
//!
//! The session knows the selection and the document; this file adds the HTML, which
//! needs `decker-convert` (the session does not use it). The window only carries
//! strings: what to put on the clipboard, and the HTML it found there.

use decker_convert::html;
use decker_convert::math::from_latex::to_typst;
use decker_session::{Copied, CopiedPart, Input, NotCopied, Request, SlideRequest};
use decker_slides::edit::Command as SlideCommand;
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
    /// What it says of the edition viewed.
    pub left: NotCopied,
}

/// A formula of LaTeX, read as Typst math.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct LatexFormula {
    /// The formula in Typst's math, without `$`.
    pub source: String,
    /// Whether it stands on a line of its own: two dollars, an environment.
    pub display: bool,
    /// Whether it is numbered (`equation`, `align`…).
    pub numbered: bool,
    /// Its label, when it has one.
    pub label: Option<String>,
}

/// Reads a formula of LaTeX. What has no equivalent is kept as text, which shows on the page.
fn latex_formula(latex: &str) -> LatexFormula {
    let read = to_typst(latex);
    LatexFormula {
        source: read.typst,
        display: read.display,
        numbered: read.numbered,
        label: read.labels.into_iter().next(),
    }
}

/// What the selection of a document is, as the two forms; `None` when nothing is selected.
fn copied(open: &decker_session::OpenDocument, viewed: Option<&str>) -> Option<RichCopy> {
    let CopiedPart { what, source, left } = open.copied(viewed)?;
    // Formulas and acronyms are printed with the document's notations, in the language of
    // their place.
    // The numbers of the edition seen, with its points added up.
    let printed = open.for_file(viewed.into(), None).ok();
    let context = html::Context {
        notations: open.companions().notations.as_ref(),
        values: Some(printed.as_ref().map_or(&open.companions().values, |printed| printed.values())),
        by_exercise: printed.as_ref().map(|printed| &**printed.by_exercise()),
        language: &open.document().meta.language,
    };
    let html = match what {
        Copied::Words { text, block, language } => {
            html::write_words(&text, Some((block, language.as_deref())), &context)
        }
        Copied::Blocks(blocks) => html::write_document_blocks(&blocks, &context),
    };
    Some(RichCopy { source, html, left })
}

impl Host {
    /// Answers the calls of the clipboard. Any other call is given back (`Err`), for the
    /// rest of the host to answer.
    pub(crate) fn clipboard_call(&self, call: Call) -> Result<Reply, Call> {
        let reply = match call {
            Call::CopyRich { session, edition } => {
                self.question(session, Box::new(move |open| Reply::CopiedRich(copied(open, edition.as_deref()))))
            }
            Call::ReadLatexFormula { latex } => Reply::Formula(latex_formula(&latex)),
            Call::PasteHtml { session, html } => {
                let blocks = html::read_blocks(&html);
                // HTML with no text in it (a picture, a hidden element) pastes nothing.
                if blocks.is_empty() {
                    return Ok(Reply::Done);
                }
                if self.presentations().contains_key(&session) {
                    return Ok(self.send_slides(session, SlideRequest::Run(SlideCommand::PasteBlocks(blocks))));
                }
                self.send(session, Request::Input(Input::PasteBlocks { blocks }))
            }
            other => return Err(other),
        };
        Ok(reply)
    }
}
