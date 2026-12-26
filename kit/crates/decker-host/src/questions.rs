//! The calls that are questions about an open document: what it holds, what it shows, what it gives
//! outside of itself. None of them changes it.
//!
//! Each arm says which session is asked, and the function that reads the document there: it runs on the
//! thread of the session ([`Host::question`]), after what the session was sent before.

use std::path::Path;
use std::sync::Arc;

use decker_session::Request;

use crate::exchange::{export, export_pdf, outline, pdf_check, picture_from, source_view};
use crate::host::{Host, Question};
use crate::messages::{Call, Now, Reply, SessionId};
use crate::versions;

impl Host {
    /// Answers the calls that are questions about a document.
    pub(crate) fn ask(&self, call: Call) -> Reply {
        let (id, question): (SessionId, Question) = match call {
            Call::Outline { session } => (session, Box::new(outline)),
            Call::Now { session } => (session, Box::new(now)),
            Call::Block { session, block } => {
                (session, Box::new(move |open| Reply::Block(open.document().block(block).cloned().map(Box::new))))
            }
            Call::LabelHints { session, block } => {
                (session, Box::new(move |open| Reply::LabelHints(open.label_hints(block))))
            }
            Call::LabelMarks { session, first, last } => {
                (session, Box::new(move |open| Reply::LabelMarks(open.label_marks(first, last))))
            }
            Call::Whole { session } => (
                session,
                Box::new(|open| Reply::Whole {
                    meta: Box::new(open.document().meta.clone()),
                    layout: Box::new(open.document().layout.clone()),
                }),
            ),
            Call::Source { session } => (
                session,
                Box::new(|open| match open.source() {
                    Ok(text) => Reply::Source(text),
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            ),
            Call::SourceView { session, form } => {
                let engine = Arc::clone(&self.engine);
                (session, Box::new(move |open| source_view(open, &engine, form)))
            }
            Call::Find { session, query } => {
                (session, Box::new(move |open| Reply::Found(open.document().find(&query))))
            }
            Call::FoundBoxes { session, query, first, last } => {
                (session, Box::new(move |open| Reply::FoundBoxes(open.found_boxes(&query, first, last))))
            }
            Call::Copy { session } => (session, Box::new(|open| Reply::Copied(open.copied()))),
            Call::Review { session } => {
                (session, Box::new(|open| Reply::Review(Box::new(decker_doc::review(open.document())))))
            }
            Call::NextChange { session, forward } => {
                (session, Box::new(move |open| Reply::NextChange(open.next_change(forward))))
            }
            Call::AddPicture { session, path } => (
                session,
                Box::new(move |open| match open.folder().take_in_picture(Path::new(&path)) {
                    Ok(inside) => Reply::Path(inside),
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            ),
            Call::AddPictureData { session, name, data } => {
                (session, Box::new(move |open| picture_from(open.folder(), &name, &data)))
            }
            Call::SayFormula { session, formula } => {
                let engine = Arc::clone(&self.engine);
                (session, Box::new(move |open| Reply::FormulaSaid(open.say_formula(&engine, &formula))))
            }
            other => return self.ask_for_files(other),
        };
        self.question(id, question)
    }

    /// Answers the questions about what a document gives outside of itself (exports, versions), and
    /// about its pages with another layout. The second part of [`Host::ask`].
    fn ask_for_files(&self, call: Call) -> Reply {
        let (id, question): (SessionId, Question) = match call {
            Call::PdfCheck { session, choices } => {
                (session, self.about_whole(session, false, move |open| pdf_check(open, &choices)))
            }
            Call::ExportPdf { session, path, choices } => {
                // The pages shown may be an echo, or have old numbers: what is exported is right.
                self.send(session, Request::UpdateNumbers);
                self.settle_for(session);
                let engine = Arc::clone(&self.engine);
                (session, self.about_whole(session, true, move |open| export_pdf(open, &engine, &choices, &path)))
            }
            Call::LayoutProposed { session, proposal } => {
                let engine = Arc::clone(&self.engine);
                let page = move |open: &decker_session::OpenDocument| open.proposed_layout_page(&engine, proposal);
                let reply = |page: Option<_>| Reply::LayoutPage(page.map(Box::new));
                (session, Box::new(move |open| page(open).map_or_else(Reply::Failed, reply)))
            }
            Call::Versions { session } => (session, Box::new(|open| versions::listed(open.folder()))),
            Call::Export { session, format, path } => {
                // The file has the right numbers: so have the pages, or they would not agree.
                self.send(session, Request::UpdateNumbers);
                let engine = Arc::clone(&self.engine);
                let chapter = self.chapter_of(session);
                let written = move |open: &_| export(open, &engine, format, &path, chapter.as_deref());
                (session, self.about_whole(session, false, written))
            }
            // The other calls are answered in `host.rs`.
            _ => return Reply::Failed("This call is not a question.".to_string()),
        };
        self.question(id, question)
    }
}

/// What a document shows now, for a window that opens on it.
fn now(open: &decker_session::OpenDocument) -> Reply {
    Reply::Now(Box::new(Now {
        shown: Some(open.shown()),
        slides: None,
        modified: open.is_modified(),
        undo: open.undo_name().map(str::to_string),
        redo: open.redo_name().map(str::to_string),
    }))
}
